//! Persistence, versioning, edit replay, and photo-rebuild fallback for `room.toml`.

use super::super::data::{ScanData, ScanInfo};
use lumap_vision::room_model::{RoomEdit, RoomModel, REBUILT_NOTICE, ROOM_MODEL_VERSION};
use lumap_vision::{facets, Rgba};
use std::path::Path;
use std::sync::{Mutex, OnceLock, PoisonError};

/// Filename of the unified room model kept inside each projector scan folder.
pub const ROOM_FILE: &str = "room.toml";

/// Cached room model state and optional fallback notice on a [`ScanData`].
#[derive(Debug, Default)]
pub(in crate::scan) struct RoomState {
    pub model: RoomModel,
    pub notice: Option<String>,
}

/// Thread-safe lazy slot stored inside [`ScanData`].
pub(in crate::scan) type RoomSlot = OnceLock<Mutex<RoomState>>;

enum LoadOutcome {
    Loaded(RoomModel),
    Rebuild {
        edits: Vec<RoomEdit>,
        reason: &'static str,
    },
}

/// Canonical `scan_id` tying a `room.toml` to a specific projector scan take.
#[must_use]
pub fn scan_id(projector: &str, stats: &ScanInfo) -> String {
    format!(
        "{projector}:{}:{}x{}",
        stats.taken, stats.projector_size.0, stats.projector_size.1
    )
}

/// Validates and atomically writes `model` to `<folder>/room.toml`.
pub fn save_room_model(folder: &Path, model: &RoomModel) -> Result<(), String> {
    model.validate().map_err(|e| e.join("; "))?;
    let text = toml::to_string_pretty(model).map_err(|e| e.to_string())?;
    crate::settings::write_whole(&folder.join(ROOM_FILE), &text)
}

/// Loads and validates `<folder>/room.toml` when present, readable, and version `1`.
pub fn load_room_model(folder: &Path) -> Result<RoomModel, String> {
    let text = std::fs::read_to_string(folder.join(ROOM_FILE)).map_err(|e| e.to_string())?;
    let model: RoomModel = toml::from_str(&text).map_err(|e| e.to_string())?;
    if model.version == 0 || model.version > ROOM_MODEL_VERSION {
        return Err(format!(
            "unsupported room.toml version {} (supported: {ROOM_MODEL_VERSION})",
            model.version
        ));
    }
    model.validate().map_err(|e| e.join("; "))?;
    Ok(model)
}

fn try_load_for_scan(folder: &Path, expected_scan_id: &str) -> LoadOutcome {
    let Ok(text) = std::fs::read_to_string(folder.join(ROOM_FILE)) else {
        return LoadOutcome::Rebuild {
            edits: Vec::new(),
            reason: REBUILT_NOTICE,
        };
    };
    let Ok(model) = toml::from_str::<RoomModel>(&text) else {
        return LoadOutcome::Rebuild {
            edits: Vec::new(),
            reason: REBUILT_NOTICE,
        };
    };
    if model.version == 0 || model.version > ROOM_MODEL_VERSION {
        return LoadOutcome::Rebuild {
            edits: Vec::new(),
            reason: REBUILT_NOTICE,
        };
    }
    if model.scan_id != expected_scan_id || model.validate().is_err() {
        return LoadOutcome::Rebuild {
            edits: model.edit,
            reason: REBUILT_NOTICE,
        };
    }
    LoadOutcome::Loaded(model)
}

/// Recorded decoded camera-pixel share, falling back to `scan.corr`'s actual finite share when
/// synthetic or legacy scan stats left `valid_fraction == 0.0`.
#[must_use]
pub(crate) fn effective_valid_fraction(scan: &ScanData) -> f64 {
    let recorded = scan.stats.valid_fraction;
    if recorded.abs() > 0.0 || !recorded.is_finite() || scan.corr.proj.is_empty() {
        return recorded;
    }
    let valid = scan
        .corr
        .proj
        .iter()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .count();
    valid as f64 / scan.corr.proj.len() as f64
}

/// Builds a fresh validated [`RoomModel`] from `scan`'s photos, correspondence, wall, and edges.
/// Returns an empty model when pixel decode collapsed so no bogus faces are emitted from glare.
#[must_use]
pub fn build_from_scan(scan: &ScanData, camera_photo: Option<&Rgba>) -> RoomModel {
    let id = scan_id(&scan.projector, &scan.stats);
    if !effective_valid_fraction(scan)
        .partial_cmp(&lumap_vision::doubt::MIN_VALID_DECODE)
        .is_some_and(std::cmp::Ordering::is_ge)
    {
        return RoomModel::new(&id);
    }
    let loaded_cam;
    let cam: &Rgba = if let Some(img) = camera_photo {
        img
    } else if let Ok(img) = scan.camera_rgba() {
        loaded_cam = img;
        &loaded_cam
    } else {
        loaded_cam = (*scan.camera_photo()).clone();
        &loaded_cam
    };
    let lens = scan.lens();
    let planes = facets::Planes::find(&scan.corr, lens.as_ref(), scan.rule())
        .filter(|p| p.share >= crate::scan::planes_job::FALLBACK_SHARE);
    lumap_vision::room_model::from_scan_inputs_with_planes(
        &id,
        cam,
        &scan.photo,
        &scan.corr,
        scan.wall.as_ref(),
        &scan.found,
        &scan.features,
        "camera.png",
        planes.as_ref(),
    )
}

fn collapsed_notice(scan: &ScanData) -> Option<String> {
    lumap_vision::doubt::collapsed_decode_warning(
        effective_valid_fraction(scan),
        scan.stats.lens.is_some(),
    )
    .map(|w| w.text)
}

/// Makes `scan`'s room model from `camera_photo`, its colour photo, unless it has one.
pub(in crate::scan) fn make(scan: &ScanData, camera_photo: &Rgba) {
    let _ = scan.room.get_or_init(|| {
        Mutex::new(RoomState {
            model: build_from_scan(scan, Some(camera_photo)),
            notice: collapsed_notice(scan),
        })
    });
}

pub(in crate::scan) fn save_for_scan(
    scan: &ScanData,
    camera_photo: Option<&Rgba>,
) -> Result<(), String> {
    let model = {
        let lock = scan.room.get_or_init(|| {
            Mutex::new(RoomState {
                model: build_from_scan(scan, camera_photo),
                notice: collapsed_notice(scan),
            })
        });
        let guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        guard.model.clone()
    };
    save_room_model(&scan.folder, &scan.room_as_kept(model))
}

fn replay_valid_edits(model: &mut RoomModel, edits: &[RoomEdit]) -> usize {
    let base = model.clone();
    model.replay_edits(edits);
    if model.validate().is_ok() {
        return 0;
    }
    if base.validate().is_err() {
        *model = base;
        return edits.len();
    }
    let mut kept = base;
    let mut skipped = 0usize;
    for edit in edits {
        let mut trial = kept.clone();
        trial.replay_edits(std::slice::from_ref(edit));
        if trial.validate().is_ok() {
            kept = trial;
        } else {
            skipped += 1;
        }
    }
    *model = kept;
    skipped
}

pub(in crate::scan) fn load_into_scan(scan: &ScanData, camera_photo: Option<&Rgba>) {
    let expected = scan_id(&scan.projector, &scan.stats);
    let state = match try_load_for_scan(&scan.folder, &expected) {
        LoadOutcome::Loaded(model) => RoomState {
            model,
            notice: collapsed_notice(scan),
        },
        LoadOutcome::Rebuild { edits, reason } => {
            let mut model = build_from_scan(scan, camera_photo);
            let mut notice = collapsed_notice(scan).unwrap_or_else(|| reason.to_string());
            if !edits.is_empty() && collapsed_notice(scan).is_none() {
                let skipped = replay_valid_edits(&mut model, &edits);
                if skipped > 0 {
                    notice = format!(
                        "{notice} ({} skipped)",
                        lumap_core::words::count(skipped, "saved edit")
                    );
                }
            }
            RoomState {
                model,
                notice: Some(notice),
            }
        }
    };
    if let Some(lock) = scan.room.get() {
        let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        *guard = state;
    } else {
        let _ = scan.room.set(Mutex::new(state));
    }
}

impl ScanData {
    /// Returns a snapshot of this scan's unified [`RoomModel`], building it on first access.
    #[must_use]
    pub fn room_model(&self) -> RoomModel {
        let lock = self.room.get_or_init(|| {
            Mutex::new(RoomState {
                model: build_from_scan(self, None),
                notice: collapsed_notice(self),
            })
        });
        lock.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .model
            .clone()
    }

    /// Returns any calm fallback notice produced when loading `room.toml` (e.g. `"remade from the photos"`).
    #[must_use]
    pub fn room_notice(&self) -> Option<String> {
        let lock = self.room.get()?;
        lock.lock()
            .unwrap_or_else(PoisonError::into_inner)
            .notice
            .clone()
    }

    /// Applies and persists a manual correction (`[[edit]]`) onto this scan's [`RoomModel`].
    pub fn apply_room_edit(&self, edit: RoomEdit) -> Result<RoomModel, String> {
        let updated = self.edit_room(edit)?;
        if !self.folder.as_os_str().is_empty() && self.folder.exists() {
            save_room_model(&self.folder, &self.room_as_kept(updated.clone()))?;
        }
        Ok(updated)
    }

    /// Applies a manual correction without writing it: for a scan that is about to be saved.
    pub(in crate::scan) fn edit_room(&self, edit: RoomEdit) -> Result<RoomModel, String> {
        let lock = self.room.get_or_init(|| {
            Mutex::new(RoomState {
                model: build_from_scan(self, None),
                notice: collapsed_notice(self),
            })
        });
        let mut guard = lock.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = guard.model.clone();
        next.replay_edits(&[edit]);
        next.validate().map_err(|e| e.join("; "))?;
        guard.model = next.clone();
        Ok(next)
    }

    /// Writes the current [`RoomModel`] to `<folder>/room.toml`.
    pub fn save_room_model_file(&self) -> Result<(), String> {
        save_for_scan(self, None)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_vision::graycode::ScanStats;
    use lumap_vision::room_model::{build_model, CandidateFace, EdgeHint, EditKind, LineKind};

    fn synthetic_furnished_scan(dir: &Path) -> (ScanData, Rgba) {
        let base = crate::scan::leaning_scan("wall");
        let (cw, ch) = (base.corr.cam_w, base.corr.cam_h);
        let color = Rgba::from_fn(cw, ch, |x, y| {
            if (20..52).contains(&x) && (12..78).contains(&y) {
                if (26..46).contains(&x) && ((18..40).contains(&y) || (48..70).contains(&y)) {
                    [70, 52, 38, 255]
                } else {
                    [130, 100, 75, 255]
                }
            } else if (70..108).contains(&x) && (22..64).contains(&y) {
                [215, 195, 155, 255]
            } else if (118..146).contains(&x) && (20..48).contains(&y) {
                [55, 85, 130, 255]
            } else {
                [175, 175, 175, 255]
            }
        });
        let scan = ScanData::build(
            "wall",
            dir.to_path_buf(),
            "cam",
            base.corr,
            base.white,
            base.black,
            &color,
            &ScanStats::default(),
        );
        (scan, color)
    }

    fn max_face_corner_diff(a: &RoomModel, b: &RoomModel) -> f64 {
        assert_eq!(a.face.len(), b.face.len(), "face count changed");
        let mut worst = 0.0_f64;
        for (fa, fb) in a.face.iter().zip(&b.face) {
            assert_eq!(fa.id, fb.id);
            for (pa, pb) in fa.frame.iter().zip(&fb.frame) {
                let d = Vec2::new(pa[0], pa[1]).distance(Vec2::new(pb[0], pb[1]));
                worst = worst.max(d);
            }
        }
        worst
    }

    #[test]
    fn save_load_and_compare_produces_equal_room_model_round_trip() {
        let model = build_model(
            "wall:123:320x180",
            None,
            vec![
                CandidateFace {
                    id: Some("door".into()),
                    outline: vec![
                        Vec2::new(10.0, 10.0),
                        Vec2::new(120.0, 10.0),
                        Vec2::new(120.0, 170.0),
                        Vec2::new(10.0, 170.0),
                    ],
                    curve: None,
                    kind: "door".into(),
                    name: "Door".into(),
                    name_from: "user".into(),
                    size: Some([80.0, 200.0]),
                    sure: 0.98,
                    plane_fit: None,
                    edge_hints: vec![
                        EdgeHint {
                            kind: LineKind::Step,
                            seen: 0.9,
                            from: vec!["camera.png".into()],
                            behind: Some(false),
                        };
                        4
                    ],
                },
                CandidateFace {
                    id: Some("panel".into()),
                    outline: vec![
                        Vec2::new(25.0, 25.0),
                        Vec2::new(105.0, 25.0),
                        Vec2::new(105.0, 85.0),
                        Vec2::new(25.0, 85.0),
                    ],
                    curve: None,
                    kind: "panel".into(),
                    name: "Upper panel".into(),
                    name_from: "finder".into(),
                    size: None,
                    sure: 0.91,
                    plane_fit: None,
                    edge_hints: vec![EdgeHint::default(); 4],
                },
            ],
        );

        let dir = tempfile::tempdir().unwrap();
        save_room_model(dir.path(), &model).unwrap();
        let toml_text = std::fs::read_to_string(dir.path().join(ROOM_FILE)).unwrap();
        assert!(toml_text.contains("loop = ["), "{toml_text}");

        let loaded = load_room_model(dir.path()).unwrap();
        assert_eq!(loaded, model);
    }

    #[test]
    fn deleting_or_corrupting_room_toml_rebuilds_identical_faces_within_tenth_px() {
        let dir = tempfile::tempdir().unwrap();
        let (scan, color) = synthetic_furnished_scan(dir.path());
        scan.save(&color).unwrap();
        assert!(dir.path().join(ROOM_FILE).is_file());

        // Normal load reads room.toml with no fallback notice.
        let loaded = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(loaded.room_notice(), None);
        let original = loaded.room_model();
        assert!(!original.face.is_empty());

        // 1. Deleting room.toml rebuilds cleanly from photos with notice.
        std::fs::remove_file(dir.path().join(ROOM_FILE)).unwrap();
        let rebuilt_missing = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(
            rebuilt_missing.room_notice().as_deref(),
            Some(REBUILT_NOTICE)
        );
        let diff_missing = max_face_corner_diff(&original, &rebuilt_missing.room_model());
        assert!(diff_missing < 0.1, "diff_missing={diff_missing}");

        // 2. Corrupting room.toml rebuilds cleanly from photos with notice.
        std::fs::write(dir.path().join(ROOM_FILE), "[[face]\nbad = ===").unwrap();
        let rebuilt_corrupt = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(
            rebuilt_corrupt.room_notice().as_deref(),
            Some(REBUILT_NOTICE)
        );
        let diff_corrupt = max_face_corner_diff(&original, &rebuilt_corrupt.room_model());
        assert!(diff_corrupt < 0.1, "diff_corrupt={diff_corrupt}");

        // 3. Newer unknown version rebuilds cleanly with notice.
        std::fs::write(
            dir.path().join(ROOM_FILE),
            "version = 999\nscan_id = \"wall:0:320x180\"\n",
        )
        .unwrap();
        let rebuilt_newer = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(rebuilt_newer.room_notice().as_deref(), Some(REBUILT_NOTICE));
        let diff_newer = max_face_corner_diff(&original, &rebuilt_newer.room_model());
        assert!(diff_newer < 0.1, "diff_newer={diff_newer}");

        // 4. Mismatched scan_id with known version replays [[edit]] over the rebuilt model.
        let mut edited = original.clone();
        edited.scan_id = "older-scan".into();
        let first_id = edited.face[0].id.clone();
        edited.edit.push(RoomEdit {
            kind: EditKind::Renamed,
            target: first_id.clone(),
            detail: None,
            coords: Vec::new(),
            text: Some("Saved Door Name".into()),
            value: None,
        });
        save_room_model(dir.path(), &edited).unwrap();
        let rebuilt_replay = ScanData::load("wall", dir.path()).unwrap();
        assert_eq!(
            rebuilt_replay.room_notice().as_deref(),
            Some(REBUILT_NOTICE)
        );
        let renamed_face = rebuilt_replay.room_model();
        let target_face = renamed_face.face(&first_id).unwrap();
        assert_eq!(target_face.name, "Saved Door Name");
        assert_eq!(target_face.name_from, "user");

        // 5. An invalid replayed edit is skipped safely without losing valid edits or the base model.
        let mut with_bad_edit = edited;
        with_bad_edit.edit.push(RoomEdit {
            kind: EditKind::Split,
            target: first_id.clone(),
            detail: Some("missing-parent".into()),
            coords: Vec::new(),
            text: None,
            value: None,
        });
        save_room_model(dir.path(), &with_bad_edit).unwrap();
        let rebuilt_safe = ScanData::load("wall", dir.path()).unwrap();
        let safe_model = rebuilt_safe.room_model();
        assert_eq!(safe_model.validate(), Ok(()));
        assert_eq!(safe_model.face(&first_id).unwrap().name, "Saved Door Name");
        assert!(rebuilt_safe
            .room_notice()
            .is_some_and(|n| n.contains("skipped")));
    }

    #[test]
    fn collapsed_scan_builds_empty_room_model_with_no_bogus_faces() {
        let dir = tempfile::tempdir().unwrap();
        let (mut scan, color) = synthetic_furnished_scan(dir.path());
        scan.stats.valid_fraction = 0.036;
        scan.stats.lens = None;
        let model = build_from_scan(&scan, Some(&color));
        assert_eq!(model.validate(), Ok(()));
        assert!(model.face.is_empty(), "got bogus faces: {:?}", model.face);
        // Lazy room_model() also returns zero faces and records the notice.
        let fresh_dir = tempfile::tempdir().unwrap();
        let (mut lazy_scan, lazy_color) = synthetic_furnished_scan(fresh_dir.path());
        lazy_scan.stats.valid_fraction = 0.036;
        lazy_scan.stats.lens = None;
        lazy_scan.room = OnceLock::new();
        assert!(lazy_scan.room_model().face.is_empty());
        assert!(lazy_scan.room_notice().is_some_and(|n| n.contains("3.6 %")));
        // Zero-valid correspondence with valid_fraction == 0.0 also stays collapsed.
        let mut empty_corr = lazy_scan;
        empty_corr.stats.valid_fraction = 0.0;
        empty_corr.corr.proj.fill([f32::NAN, f32::NAN]);
        empty_corr.room = OnceLock::new();
        assert!(empty_corr.room_model().face.is_empty());
        assert!(empty_corr
            .room_notice()
            .is_some_and(|n| n.contains("0.0 %")));
        drop(lazy_color);
    }
}
