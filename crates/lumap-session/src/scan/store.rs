//! Scan persistence (`scan.toml` + PNG maps) and background `ScanStore` loader.

#[path = "room_model_io.rs"]
pub mod room_model_io;

use super::data::ScanData;
use super::times::{CameraTimes, How, Timing};
use lumap_core::camview::CameraView;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::{find, screen, Gray, Rgba};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Each found surface's stretch over the main wall's.
pub(super) fn stretches(
    map: &ProjectorMap,
    found: &[find::Suggestion],
    wall: Option<&screen::Wall>,
    corr: &Correspondence,
    lens: Option<&lumap_vision::lens::LensDistortion>,
) -> Vec<Option<f64>> {
    use lumap_vision::square;
    let middle =
        lumap_core::geom::Vec2::new(f64::from(corr.proj_w) / 2.0, f64::from(corr.proj_h) / 2.0);
    let Some(base) = wall.and_then(|w| square::stretch(&w.map, middle)) else {
        return vec![None; found.len()];
    };
    found
        .iter()
        .map(|s| {
            let (plane, _) = square::face_with_lens(map, &s.points, lens)?;
            let n = s.points.len().max(1) as f64;
            let centre = s
                .points
                .iter()
                .fold(lumap_core::geom::Vec2::default(), |a, p| a + *p)
                .scale(1.0 / n);
            square::stretch(&plane, centre).map(|v| ((v / base) * 100.0).round() / 100.0)
        })
        .collect()
}

pub(super) fn save_rgba(path: &Path, img: &Rgba) -> Result<(), String> {
    let expected = (img.width as usize)
        .saturating_mul(img.height as usize)
        .saturating_mul(4);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn save_gray(path: &Path, img: &Gray) -> Result<(), String> {
    let expected = (img.width as usize).saturating_mul(img.height as usize);
    if img.data.len() != expected {
        return Err("image has the wrong size".to_string());
    }
    image::save_buffer(
        path,
        &img.data,
        img.width,
        img.height,
        image::ExtendedColorType::L8,
    )
    .map_err(|e| e.to_string())
}

pub(super) fn load_gray(path: &Path) -> Result<Gray, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_luma8();
    Ok(Gray {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

/// The largest projector side a scan may say it has, as a show's outputs may be.
const MOST_PIXELS: u32 = 16_384;

/// A saved projector size that can be true: a damaged or hand-edited `scan.toml` may say any.
pub(super) fn sane_projector((w, h): (u32, u32)) -> Result<(u32, u32), String> {
    let fits = |side: u32| (1..=MOST_PIXELS).contains(&side);
    if fits(w) && fits(h) {
        Ok((w, h))
    } else {
        Err(format!(
            "the scan says its projector is {w} by {h} pixels, which cannot be right: scan \
             this projector again"
        ))
    }
}

/// Ok when the picture `name` is `want` pixels, as its scan's map is.
pub(super) fn same_size(name: &str, got: (u32, u32), want: (u32, u32)) -> Result<(), String> {
    if got == want {
        return Ok(());
    }
    Err(format!(
        "{name} is {} by {} pixels but the scan's map is {} by {}, so the files are from \
         different scans: scan this projector again",
        got.0, got.1, want.0, want.1
    ))
}

pub(super) fn load_rgba(path: &Path) -> Result<Rgba, String> {
    let g = image::open(path).map_err(|e| e.to_string())?.into_rgba8();
    Ok(Rgba {
        width: g.width(),
        height: g.height(),
        data: g.into_raw(),
    })
}

/// A scan being loaded or ready.
enum Slot {
    Loading(PathBuf),
    Ready(Arc<ScanData>),
    Failed(String),
    /// Taken with the camera set upright another way: kept on disk, not used, until the camera
    /// is turned back or the projector scanned again.
    Turned(PathBuf, CameraView),
}

/// Why a scan taken with the camera turned another way is not used.
pub const TURNED: &str = "The camera has been turned since this projector was scanned: scan again.";

type ScanInboxMsg = (String, PathBuf, Result<ScanData, String>);

/// The scans of a show's projectors, loaded in the background from their folders.
#[derive(Default)]
pub struct ScanStore {
    slots: HashMap<String, Slot>,
    inbox: Option<(Sender<ScanInboxMsg>, Receiver<ScanInboxMsg>)>,
    /// How the show's camera is set upright now.
    view: CameraView,
    /// Names the user gave found surfaces this session, by projector and place in its list.
    names: HashMap<(String, usize), String>,
    /// The found surfaces a person switched on or off for mapping, for as long as their scan is
    /// the projector's (see `scan::map_room`).
    switched: HashMap<(String, usize), bool>,
    /// How far each camera runs behind the projectors.
    times: CameraTimes,
    /// What the extra cameras read of each projector in the last quick (coarse) check, by
    /// projector, with when it landed: Place by light judges a camera's new spot from it.
    coarse: HashMap<String, Coarse>,
    /// Every scan folder the show named, or was given, this session: in the file it was opened
    /// from, in any step of its undo history, or taken in. What is not among them, nor named by
    /// the show's file or its autosave, may be cleared (see `scan::takes`).
    named: std::collections::HashSet<PathBuf>,
    /// The scan folders this window made this session (scans taken in, spots applied): the
    /// only ones saving may remove (see `scan::takes`).
    created: std::collections::HashSet<PathBuf>,
}

/// One projector's extra-camera views from a quick check, and when it landed.
#[derive(Clone)]
pub struct Coarse {
    /// When it landed.
    pub at: std::time::Instant,
    /// What each extra camera read, by camera slot.
    pub views: Arc<HashMap<String, super::multicam::AuxScanView>>,
}

impl ScanStore {
    /// Makes the store match the show: starts loading scans it names and has not got, and
    /// forgets scans of projectors that are gone or point elsewhere.
    pub fn sync(&mut self, project: &lumap_core::Project, base: &Path) {
        let view = project.camera.view;
        let expected_slots = project.outputs.iter().filter(|o| o.scan.is_some()).count();
        if self.view == view && expected_slots == 0 && self.slots.is_empty() {
            return;
        }
        let wanted: HashMap<String, PathBuf> = project
            .outputs
            .iter()
            .filter_map(|o| {
                o.scan
                    .as_deref()
                    .map(|s| (o.id.clone(), lumap_sources::resolve(s, base)))
            })
            .collect();
        self.view = view;
        self.named.extend(wanted.values().cloned());
        self.slots.retain(|id, slot| match (wanted.get(id), slot) {
            (Some(path), Slot::Ready(d)) => &d.folder == path && d.stats.view == view,
            (Some(path), Slot::Turned(p, v)) => p == path && *v != view,
            (Some(path), Slot::Loading(p)) => p == path,
            (Some(_), Slot::Failed(_)) => true,
            (None, _) => false,
        });
        for (id, path) in wanted {
            if self.slots.contains_key(&id) {
                continue;
            }
            let (tx, _) = self.inbox.get_or_insert_with(channel);
            let tx = tx.clone();
            // Another scan: what was switched off in the one before says nothing about it.
            self.switched.retain(|(p, _), _| *p != id);
            self.slots.insert(id.clone(), Slot::Loading(path.clone()));
            std::thread::spawn(move || {
                let result = ScanData::load(&id, &path);
                // Finding the room's faces in an older scan takes a while: here, not in a frame.
                if let Ok(scan) = &result {
                    let _ = scan.room_model();
                }
                let _ = tx.send((id, path, result));
            });
        }
        self.sync_done_check();
    }

    /// Forgets the scans that did not load, so that the next [`ScanStore::sync`] tries them
    /// again: a folder that was missing is there now.
    pub fn look_again(&mut self) {
        self.slots
            .retain(|_, slot| !matches!(slot, Slot::Failed(_)));
    }

    fn sync_done_check(&mut self) {
        let _ = self.receive();
    }

    /// Takes in scans that finished loading. Returns `true` when at least one scan updated.
    pub fn receive(&mut self) -> bool {
        let Some((_, rx)) = &self.inbox else {
            return false;
        };
        let mut any = false;
        while let Ok((id, path, result)) = rx.try_recv() {
            let current = matches!(self.slots.get(&id), Some(Slot::Loading(p)) if *p == path);
            if current {
                any = true;
                let slot = match result {
                    Ok(d) if d.stats.view != self.view => {
                        log::warn!("{}: {TURNED}", path.display());
                        Slot::Turned(path, d.stats.view)
                    }
                    Ok(d) => {
                        for (idx, face) in d.room_model().face.iter().enumerate() {
                            if face.name_from == "user" && !face.name.trim().is_empty() {
                                self.names
                                    .entry((id.clone(), idx))
                                    .or_insert_with(|| face.name.clone());
                            }
                        }
                        Slot::Ready(Arc::new(d))
                    }
                    Err(e) => {
                        log::warn!("the scan in {} did not load: {e}", path.display());
                        Slot::Failed(e)
                    }
                };
                self.slots.insert(id, slot);
            }
        }
        any
    }

    /// Names the found surface at `index` of a projector's scan, for this session: the scan
    /// sheet and Map show it, and a surface made from the area takes it. An empty name gives
    /// the scan's own name back.
    pub fn rename_found(&mut self, projector: &str, index: usize, name: &str) {
        let key = (projector.to_string(), index);
        let name = name.trim();
        if name.is_empty() {
            self.names.remove(&key);
        } else {
            self.names.insert(key, name.to_string());
            if let Some(Slot::Ready(scan)) = self.slots.get(projector) {
                if let Some(face) = scan.room_model().face.get(index) {
                    let _ = scan.apply_room_edit(lumap_vision::room_model::RoomEdit {
                        kind: lumap_vision::room_model::EditKind::Renamed,
                        target: face.id.clone(),
                        detail: None,
                        coords: Vec::new(),
                        text: Some(name.to_string()),
                        value: None,
                    });
                }
            }
        }
    }

    /// The name the user gave the found surface at `index` of a projector's scan, if any.
    #[must_use]
    pub fn found_name(&self, projector: &str, index: usize) -> Option<&str> {
        self.names
            .get(&(projector.to_string(), index))
            .map(String::as_str)
    }

    /// Switches the found surface at `index` of a projector's scan on or off for mapping the
    /// room.
    pub fn switch_found(&mut self, projector: &str, index: usize, on: bool) {
        self.switched.insert((projector.to_string(), index), on);
    }

    /// Whether a person switched the found surface at `index` on or off; `None` when nobody did.
    #[must_use]
    pub fn found_switch(&self, projector: &str, index: usize) -> Option<bool> {
        self.switched.get(&(projector.to_string(), index)).copied()
    }

    /// Keeps the cameras' delays in `file` from now on, and takes up what it holds.
    pub fn keep_times(&mut self, file: &Path) {
        self.times = CameraTimes::open(file);
    }

    /// Remembers `camera`'s lag behind the projectors, and what measured it.
    pub fn note_lag(&mut self, camera: &str, lag: std::time::Duration, how: How) {
        let now = std::time::SystemTime::now();
        self.times.note(camera, Timing::new(lag, how, now));
    }

    /// `camera`'s lag behind the projectors as it was last measured.
    pub fn lag(&self, camera: &str) -> Option<std::time::Duration> {
        self.timing(camera).map(Timing::lag)
    }

    /// The same with when and how it was measured.
    pub fn timing(&self, camera: &str) -> Option<&Timing> {
        self.times.get(camera)
    }

    /// Keeps what the extra cameras read of `projector` in a quick check.
    pub fn put_coarse(
        &mut self,
        projector: &str,
        views: HashMap<String, super::multicam::AuxScanView>,
        at: std::time::Instant,
    ) {
        self.coarse.insert(
            projector.to_string(),
            Coarse {
                at,
                views: Arc::new(views),
            },
        );
    }

    /// What the extra cameras read of `projector` in the last quick check.
    pub fn coarse(&self, projector: &str) -> Option<Coarse> {
        self.coarse.get(projector).cloned()
    }

    /// The loaded scan of `projector` is kept in `folder` from now on: it need not load again.
    /// One that is in use this very moment does.
    pub fn relocate(&mut self, projector: &str, folder: &Path) {
        self.named.insert(folder.to_path_buf());
        if let Some(Slot::Ready(scan)) = self.slots.get_mut(projector) {
            if let Some(scan) = Arc::get_mut(scan) {
                scan.folder = folder.to_path_buf();
            }
        }
    }

    /// Adopts a scan just taken. Names given to the old scan's found surfaces go with it.
    pub fn put(&mut self, data: ScanData) {
        self.named.insert(data.folder.clone());
        self.names.retain(|(p, _), _| *p != data.projector);
        self.switched.retain(|(p, _), _| *p != data.projector);
        self.slots
            .insert(data.projector.clone(), Slot::Ready(Arc::new(data)));
    }

    /// Adopts a scan that is already shared: the one a repair replaced, back after an undo, or
    /// the repaired one again after a redo.
    pub fn put_shared(&mut self, data: Arc<ScanData>) {
        self.named.insert(data.folder.clone());
        self.names.retain(|(p, _), _| *p != data.projector);
        self.switched.retain(|(p, _), _| *p != data.projector);
        self.slots.insert(data.projector.clone(), Slot::Ready(data));
    }

    /// Shifts every ready scan by a camera move (see [`ScanData::shifted`]) on threads of
    /// their own; each is loading until it is done. Returns how many.
    pub fn shift_all(&mut self, dx: f64, dy: f64) -> usize {
        let ready: Vec<Arc<ScanData>> = self.ready();
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        for scan in &ready {
            let tx = tx.clone();
            let scan = Arc::clone(scan);
            self.slots
                .insert(scan.projector.clone(), Slot::Loading(scan.folder.clone()));
            std::thread::spawn(move || {
                let result = scan.shifted(dx, dy);
                if result.is_ok() {
                    super::tape::note_moved(&scan.folder, (dx, dy), scan.stats.view);
                }
                let _ = tx.send((scan.projector.clone(), scan.folder.clone(), result));
            });
        }
        ready.len()
    }

    /// Reorients ready scans in-place on worker threads when the camera view is rotated,
    /// mirrored or cropped differently, so scans stay in use across turns and trimmed
    /// letterboxes. Returns how many.
    pub fn reorient_all(&mut self, new_view: CameraView) -> usize {
        self.view = new_view;
        let targets: Vec<(String, PathBuf, Arc<ScanData>)> = self
            .slots
            .iter()
            .filter_map(|(id, slot)| match slot {
                Slot::Ready(scan)
                    if super::reorient::can_reorient(
                        scan.stats.view,
                        new_view,
                        (scan.corr.cam_w, scan.corr.cam_h),
                    ) =>
                {
                    Some((id.clone(), scan.folder.clone(), Arc::clone(scan)))
                }
                _ => None,
            })
            .collect();
        if targets.is_empty() {
            return 0;
        }
        let (tx, _) = self.inbox.get_or_insert_with(channel);
        let count = targets.len();
        for (id, folder, scan) in targets {
            let tx = tx.clone();
            self.slots.insert(id.clone(), Slot::Loading(folder.clone()));
            std::thread::spawn(move || {
                let result = super::reorient::reorient_scan(&scan, new_view);
                let _ = tx.send((id, folder, result));
            });
        }
        count
    }

    /// Every scan folder the show named, or was given, this session (see `scan::takes`).
    pub fn named(&self) -> impl Iterator<Item = &Path> {
        self.named.iter().map(PathBuf::as_path)
    }

    /// Notes that this window made the scan folder `folder` (see `scan::takes`).
    pub fn note_created(&mut self, folder: &Path) {
        self.created.insert(folder.to_path_buf());
    }

    /// Forgets that this window made the folders for which `written` is true: a file names
    /// them now, so they are never removed (see `scan::takes`).
    pub fn forget_created_where(&mut self, written: impl Fn(&Path) -> bool) {
        self.created.retain(|c| !written(c));
    }

    /// Forgets every folder this window made: what named them can no longer be read (the undo
    /// history was cleared), so they are all kept.
    pub fn forget_created(&mut self) {
        self.created.clear();
    }

    /// The scan folders this window made this session.
    pub fn created(&self) -> impl Iterator<Item = &Path> {
        self.created.iter().map(PathBuf::as_path)
    }

    /// True while any scan is loading (or being shifted).
    pub fn any_loading(&self) -> bool {
        self.slots.values().any(|s| matches!(s, Slot::Loading(_)))
    }

    /// A projector's scan, when ready.
    pub fn get(&self, projector: &str) -> Option<Arc<ScanData>> {
        match self.slots.get(projector) {
            Some(Slot::Ready(d)) => Some(Arc::clone(d)),
            _ => None,
        }
    }

    /// Why a projector's scan could not load.
    pub fn error(&self, projector: &str) -> Option<&str> {
        match self.slots.get(projector) {
            Some(Slot::Failed(e)) => Some(e),
            Some(Slot::Turned(..)) => Some(TURNED),
            _ => None,
        }
    }

    /// True while a scan is still loading.
    pub fn loading(&self, projector: &str) -> bool {
        matches!(self.slots.get(projector), Some(Slot::Loading(_)))
    }

    /// Every ready scan.
    pub fn ready(&self) -> Vec<Arc<ScanData>> {
        self.slots
            .values()
            .filter_map(|s| match s {
                Slot::Ready(d) => Some(Arc::clone(d)),
                _ => None,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_found_surface_keeps_the_name_it_is_given_until_it_is_cleared() {
        let mut store = ScanStore::default();
        assert_eq!(store.found_name("left", 0), None);
        store.rename_found("left", 0, "  Fireplace ");
        store.rename_found("left", 2, "Bookshelf");
        assert_eq!(store.found_name("left", 0), Some("Fireplace"));
        assert_eq!(store.found_name("left", 2), Some("Bookshelf"));
        assert_eq!(store.found_name("right", 0), None);
        // An empty name gives the scan's own back, and touches no other.
        store.rename_found("left", 0, "   ");
        assert_eq!(store.found_name("left", 0), None);
        assert_eq!(store.found_name("left", 2), Some("Bookshelf"));
    }
}
