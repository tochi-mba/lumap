//! `POST /lab/proof` & Perform's *Show me how it looks*: steps through cues (or the current
//! wall look), waits out fades, waits up to 20 s if presence sees someone in the view, captures
//! settled camera photos via [`super::photo::Taker`], projects what was meant into camera pixels
//! using the room scan's correspondence map, and scores every surface worst-first using
//! `outline_check` (edges), `glare_check` + `lint` (light), and meant-vs-captured diff ("nothing
//! arrived").

use super::photo::Taker;
use super::progress::TaskProgress;
use super::proof_render::{encode_png, render_proof_sheet};
use super::proof_score::{score_scanned_scene, sort_marks_worst_first};
use crate::editor::assistant_loop::encode_base64;
use crate::editor::helpers::scene_for;
use crate::editor::scan::ScanData;
use crate::editor::LumapApp;
use lumap_control::lab::{Action, ProofCues};
use lumap_vision::Rgba;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Maximum time to wait for a person to clear the camera view before capturing anyway.
pub const PRESENCE_WAIT: Duration = Duration::from_secs(20);

/// Worst-first classification of a surface in a captured scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofMarkKind {
    /// Meant light was present, but the camera saw zero/near-zero light on this surface.
    NothingArrived,
    /// Surface footprint or boundary is cut off outside camera/projector bounds or occlusion gap.
    CutOff,
    /// Projected boundary missed its target edge by more than tolerance.
    OffEdge,
    /// Glare hotspot, pale overdrive, or lint bright cap.
    TooBright,
    /// Arrived visibly dimmer than intended or clipped dim text/clock band.
    TooDim,
    /// Within edge and brightness expectations.
    Ok,
}

impl ProofMarkKind {
    /// Stable snake_case identifier for JSON output.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NothingArrived => "nothing_arrived",
            Self::CutOff => "cut_off",
            Self::OffEdge => "off_edge",
            Self::TooBright => "too_bright",
            Self::TooDim => "too_dim",
            Self::Ok => "ok",
        }
    }

    /// Compact uppercase badge text rendered on the visual proof sheet.
    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::NothingArrived => "NOTHING ARRIVED",
            Self::CutOff => "CUT OFF",
            Self::OffEdge => "OFF EDGE",
            Self::TooBright => "TOO BRIGHT",
            Self::TooDim => "TOO DIM",
            Self::Ok => "OK",
        }
    }
}

/// Scored mark for one surface in one scene, paired with a directly sendable `fix` action.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceMark {
    /// Scene index in the proof sheet run.
    pub scene_index: usize,
    /// Cue id if stepping through stored cues.
    pub cue_id: Option<String>,
    /// Cue or scene label.
    pub cue_name: String,
    /// Surface id.
    pub surface: String,
    /// Projector output id.
    pub projector: String,
    /// Classification mark.
    pub mark: ProofMarkKind,
    /// Severity score used to sort worst surface first (`0.0` = OK).
    pub severity: f64,
    /// Concise plain-English explanation.
    pub summary: String,
    /// Measured edge offset in camera pixels (from `outline_check` logic), if applicable.
    pub edge_offset_px: Option<f64>,
    /// Mean intended luminance (`0..=1`) inside the surface footprint.
    pub meant_luma: f64,
    /// Mean captured camera luminance (`0..=1`) inside the surface footprint.
    pub captured_luma: f64,
    /// Peak glare lift (`0..=1`) on this surface, if glare analysis flagged it.
    pub glare_peak: Option<f32>,
    /// Any lint rule codes triggered for this surface.
    pub lint_codes: Vec<String>,
    /// Directly executable [`Action`] to resolve this mark (`None` when `Ok`).
    pub fix: Option<Action>,
    /// Surface polygon in camera pixel space for drawing overlays onto the proof sheet.
    pub camera_outline: Vec<[f64; 2]>,
}

impl SurfaceMark {
    /// Serialises this mark to JSON, including its actionable `fix` payload.
    #[must_use]
    pub fn to_json(&self) -> Value {
        json!({
            "scene": self.scene_index,
            "cue_id": self.cue_id,
            "cue_name": self.cue_name,
            "surface": self.surface,
            "projector": self.projector,
            "mark": self.mark.as_str(),
            "severity": (self.severity * 100.0).round() / 100.0,
            "summary": self.summary,
            "edge_offset_px": self.edge_offset_px.map(|v| (v * 10.0).round() / 10.0),
            "meant_luma": (self.meant_luma * 1000.0).round() / 1000.0,
            "captured_luma": (self.captured_luma * 1000.0).round() / 1000.0,
            "glare_peak": self.glare_peak.map(|v| (f64::from(v) * 1000.0).round() / 1000.0),
            "lint_codes": self.lint_codes,
            "fix": self.fix,
        })
    }
}

/// Captured meant vs camera-saw data for one scene + projector.
#[derive(Debug, Clone)]
pub struct SceneCapture {
    /// Zero-based scene index.
    pub index: usize,
    /// Cue id if from a cue.
    pub cue_id: Option<String>,
    /// Human-readable scene or cue label.
    pub cue_name: String,
    /// Target projector id.
    pub projector: String,
    /// True when a room scan was available to warp meant pixels and score edges/glare.
    pub scan_available: bool,
    /// True when presence delayed capture while waiting for a clear view.
    pub waited_for_clear_view: bool,
    /// Warnings emitted for this scene (e.g. presence wait or missing scan).
    pub warnings: Vec<String>,
    /// Camera-space (if scanned) or projector-space (if photos-only) meant image.
    pub meant_image: Rgba,
    /// Captured camera photograph.
    pub captured_image: Rgba,
    /// Local path where this scene's camera photo was saved, if saved.
    pub camera_photo_path: Option<String>,
    /// Per-surface marks sorted worst-first.
    pub marks: Vec<SurfaceMark>,
}

/// Compact summary kept in app state for Perform's UI card after a proof sheet finishes.
#[derive(Debug, Clone)]
pub struct ProofSummary {
    /// Mode string: `"scanned"`, `"photos_only"`, or `"mixed"`.
    pub mode: String,
    /// Local file path where the proof sheet PNG was written.
    pub sheet_path: String,
    /// True when Co-Pilot photo permission was off so photos stayed local only.
    pub photos_local_only: bool,
    /// Overall warnings (e.g. person detected / missing scan).
    pub warnings: Vec<String>,
    /// All surface marks sorted worst-first.
    pub marks: Vec<SurfaceMark>,
    /// Rendered proof sheet RGBA pixels for in-app preview.
    pub sheet_image: Rgba,
}

#[derive(Debug, Clone)]
pub(crate) struct ProofStep {
    pub(crate) cue_index: Option<usize>,
    pub(crate) cue_id: Option<String>,
    pub(crate) cue_name: String,
    pub(crate) fade_seconds: f64,
}

#[derive(Debug, Clone)]
enum Phase {
    CueStart,
    WaitingFade { until: Instant },
    CheckingPresence { waited_since: Option<Instant> },
    Photographing,
}

/// Multi-scene proof sheet state machine run inside `LabCore`.
pub struct Run {
    steps: Vec<ProofStep>,
    projectors: Vec<String>,
    surface_filter: Vec<String>,
    out_dir: PathBuf,
    step_idx: usize,
    proj_idx: usize,
    phase: Phase,
    started_at: Instant,
    taker: Taker,
    waited_clear_this_shot: bool,
    scene_warnings: Vec<String>,
    captures: Vec<SceneCapture>,
    overall_warnings: Vec<String>,
    meant_cache: Option<(Rgba, Option<Arc<ScanData>>)>,
}

impl Run {
    /// Validates wall/camera availability and prepares a proof sheet run.
    pub fn start(
        app: &mut LumapApp,
        cues: &ProofCues,
        surfaces: Vec<String>,
        out_dir: PathBuf,
        now: Instant,
    ) -> Result<Self, String> {
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to make a proof sheet."
                    .into(),
            );
        }
        if app.scan_running() {
            return Err("A scan is running.".into());
        }
        if app.camera_device().is_none() {
            return Err(app.no_camera());
        }
        let projectors: Vec<String> = app
            .editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled && app.editor.open_outputs.contains(&o.id))
            .map(|o| o.id.clone())
            .collect();
        if projectors.is_empty() {
            return Err("Open a projector window first to take a proof sheet.".into());
        }
        let steps = resolve_steps(&app.editor.project.cues, cues)?;
        Ok(Self {
            steps,
            projectors,
            surface_filter: surfaces,
            out_dir,
            step_idx: 0,
            proj_idx: 0,
            phase: Phase::CueStart,
            started_at: now,
            taker: Taker::default(),
            waited_clear_this_shot: false,
            scene_warnings: Vec::new(),
            captures: Vec::new(),
            overall_warnings: Vec::new(),
            meant_cache: None,
        })
    }

    /// True while photographing the live wall look (used to keep sources polling).
    #[must_use]
    pub fn photographing_live_show(&self) -> bool {
        matches!(self.phase, Phase::Photographing | Phase::WaitingFade { .. })
    }

    /// Live progress snapshot for the floating Lab progress card.
    #[must_use]
    pub fn progress(&self) -> TaskProgress {
        let total = (self.steps.len() * self.projectors.len()).max(1);
        let done = self.captures.len();
        let step_name = self
            .steps
            .get(self.step_idx)
            .map_or("scene", |s| s.cue_name.as_str());
        let step_label = match &self.phase {
            Phase::WaitingFade { .. } => format!("{step_name}: waiting for fade"),
            Phase::CheckingPresence { waited_since } if waited_since.is_some() => {
                format!("{step_name}: person in view, waiting for clear view")
            }
            _ => format!("{step_name}: photo {} of {total}", (done + 1).min(total)),
        };
        let remaining = total.saturating_sub(done) as u32;
        TaskProgress {
            title: "Lab: making proof sheet".into(),
            step_label,
            eta_seconds: Some(remaining.saturating_mul(2).max(1)),
        }
    }

    /// Advances the proof sheet run by one frame.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Value, String>> {
        match self.step_inner(app, now) {
            Ok(None) => None,
            Ok(Some(v)) => {
                app.editor.scan_pattern = None;
                Some(Ok(v))
            }
            Err(e) => {
                app.editor.scan_pattern = None;
                Some(Err(e))
            }
        }
    }

    fn step_inner(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Value>, String> {
        let step = self
            .steps
            .get(self.step_idx)
            .cloned()
            .ok_or("Proof sheet has no scene to capture.")?;
        let projector = self
            .projectors
            .get(self.proj_idx)
            .cloned()
            .ok_or("Proof sheet has no projector.")?;
        let now_s = now.duration_since(self.started_at).as_secs_f64();

        match self.phase.clone() {
            Phase::CueStart => {
                self.waited_clear_this_shot = false;
                self.scene_warnings.clear();
                self.meant_cache = None;
                if let Some(cue_idx) = step.cue_index {
                    app.editor.sources.set_time(now_s);
                    app.editor.cue_go(cue_idx, now_s);
                    let fade_dur = Duration::from_secs_f64(step.fade_seconds.max(0.0));
                    self.phase = Phase::WaitingFade {
                        until: now + fade_dur,
                    };
                } else {
                    self.phase = Phase::CheckingPresence { waited_since: None };
                }
                Ok(None)
            }
            Phase::WaitingFade { until } => {
                app.editor.sources.set_time(now_s);
                let _ = app.editor.tick_cues(now_s);
                if now < until || app.editor.cues.fade.is_some() {
                    return Ok(None);
                }
                if step.cue_index.is_some() {
                    app.editor.cue_stop();
                }
                self.phase = Phase::CheckingPresence { waited_since: None };
                Ok(None)
            }
            Phase::CheckingPresence { waited_since } => {
                if app.editor.presence.seeing_someone {
                    let since = waited_since.unwrap_or(now);
                    if waited_since.is_none() {
                        app.editor.status =
                            "Someone is in view - waiting up to 20 s for a clear view.".into();
                        self.waited_clear_this_shot = true;
                    }
                    if now.duration_since(since) < PRESENCE_WAIT {
                        self.phase = Phase::CheckingPresence {
                            waited_since: Some(since),
                        };
                        return Ok(None);
                    }
                    let msg = format!(
                        "{} ({projector}): person stayed in camera view after 20 s; captured anyway.",
                        step.cue_name
                    );
                    self.scene_warnings.push(msg.clone());
                    self.overall_warnings.push(msg);
                }
                if self.meant_cache.is_none() {
                    let meant_proj = render_meant_projector(app, &projector)?;
                    let scan = app.editor.scans.get(&projector);
                    self.meant_cache = Some((meant_proj, scan));
                }
                self.taker = Taker::default();
                self.phase = Phase::Photographing;
                Ok(None)
            }
            Phase::Photographing => {
                let Some(photo) = self.taker.take_live(app, now)? else {
                    return Ok(None);
                };
                let (meant_proj, scan) = self
                    .meant_cache
                    .take()
                    .unwrap_or_else(|| (Rgba::new(64, 36), app.editor.scans.get(&projector)));
                let capture = self.evaluate_capture(
                    app,
                    &step,
                    &projector,
                    &meant_proj,
                    scan.as_deref(),
                    &photo,
                )?;
                self.captures.push(capture);
                self.advance_cursor(app)
            }
        }
    }

    fn evaluate_capture(
        &mut self,
        app: &LumapApp,
        step: &ProofStep,
        projector: &str,
        meant_proj: &Rgba,
        scan: Option<&ScanData>,
        captured_cam: &Rgba,
    ) -> Result<SceneCapture, String> {
        let mut warnings = std::mem::take(&mut self.scene_warnings);
        let (meant_image, marks) = if let Some(scan) = scan {
            score_scanned_scene(
                app,
                self.captures.len(),
                step,
                projector,
                meant_proj,
                scan,
                captured_cam,
                &self.surface_filter,
            )
        } else {
            let msg = format!("{projector} has no scan: proof sheet degraded to photos only.");
            warnings.push(msg.clone());
            if !self.overall_warnings.contains(&msg) {
                self.overall_warnings.push(msg);
            }
            (meant_proj.clone(), Vec::new())
        };
        let photo_path =
            save_local_photo(&self.out_dir, self.captures.len(), projector, captured_cam).ok();

        Ok(SceneCapture {
            index: self.captures.len(),
            cue_id: step.cue_id.clone(),
            cue_name: step.cue_name.clone(),
            projector: projector.to_string(),
            scan_available: scan.is_some(),
            waited_for_clear_view: self.waited_clear_this_shot,
            warnings,
            meant_image,
            captured_image: captured_cam.clone(),
            camera_photo_path: photo_path,
            marks,
        })
    }

    fn advance_cursor(&mut self, app: &mut LumapApp) -> Result<Option<Value>, String> {
        if self.proj_idx + 1 < self.projectors.len() {
            self.proj_idx += 1;
            self.phase = Phase::CheckingPresence { waited_since: None };
            return Ok(None);
        }
        if self.step_idx + 1 < self.steps.len() {
            self.proj_idx = 0;
            self.step_idx += 1;
            self.phase = Phase::CueStart;
            return Ok(None);
        }
        Ok(Some(self.finish_with_app(app)?))
    }

    fn finish_with_app(&mut self, app: &mut LumapApp) -> Result<Value, String> {
        let scanned_count = self.captures.iter().filter(|c| c.scan_available).count();
        let mode = if scanned_count == self.captures.len() && scanned_count > 0 {
            "scanned"
        } else if scanned_count == 0 {
            "photos_only"
        } else {
            "mixed"
        }
        .to_string();

        let mode_label = match mode.as_str() {
            "scanned" => "SCANNED",
            "photos_only" => "PHOTOS ONLY",
            _ => "MIXED",
        };
        let sheet_img = render_proof_sheet(&self.captures, &self.overall_warnings, mode_label);
        let sheet_png = encode_png(&sheet_img)?;
        let dir = self.out_dir.join("proof");
        std::fs::create_dir_all(&dir).map_err(|e| format!("cannot create proof dir: {e}"))?;
        let sheet_file = dir.join(format!("proof-{}.png", super::images::stamp()));
        std::fs::write(&sheet_file, &sheet_png)
            .map_err(|e| format!("cannot write proof sheet PNG: {e}"))?;
        let sheet_path = sheet_file.display().to_string();

        let allow_photos = app.settings.assistant.allow_photos;
        let photos_local_only = !allow_photos;
        let sheet_png_base64 = allow_photos.then(|| encode_base64(&sheet_png));

        let mut all_marks: Vec<SurfaceMark> = self
            .captures
            .iter()
            .flat_map(|c| c.marks.iter().cloned())
            .collect();
        sort_marks_worst_first(&mut all_marks);

        let scenes_json: Vec<Value> = self
            .captures
            .iter()
            .map(|c| {
                json!({
                    "scene": c.index,
                    "cue_id": c.cue_id,
                    "cue_name": c.cue_name,
                    "projector": c.projector,
                    "scan_available": c.scan_available,
                    "waited_for_clear_view": c.waited_for_clear_view,
                    "warnings": c.warnings,
                    "camera_photo_path": c.camera_photo_path,
                    "meant_size": [c.meant_image.width, c.meant_image.height],
                    "camera_size": [c.captured_image.width, c.captured_image.height],
                    "marks": c.marks.iter().map(SurfaceMark::to_json).collect::<Vec<_>>(),
                })
            })
            .collect();

        let marks_json: Vec<Value> = all_marks.iter().map(SurfaceMark::to_json).collect();
        let issues = all_marks
            .iter()
            .filter(|m| m.mark != ProofMarkKind::Ok)
            .count();
        app.editor.status = if issues == 0 {
            format!("Proof sheet ready ({} checked, all good).", all_marks.len())
        } else {
            format!(
                "Proof sheet ready: {} issue{} (worst first).",
                issues,
                if issues == 1 { "" } else { "s" }
            )
        };

        let summary = ProofSummary {
            mode: mode.clone(),
            sheet_path: sheet_path.clone(),
            photos_local_only,
            warnings: self.overall_warnings.clone(),
            marks: all_marks,
            sheet_image: sheet_img,
        };
        let photos_local_only = summary.photos_local_only;
        app.live.last_proof = Some(summary);

        Ok(json!({
            "ok": true,
            "mode": mode,
            "sheet_path": sheet_path,
            "sheet_png_base64": sheet_png_base64,
            "photos_local_only": photos_local_only,
            "warnings": self.overall_warnings,
            "marks": marks_json,
            "scenes": scenes_json,
        }))
    }
}

fn resolve_steps(
    cues: &[lumap_core::cues::Cue],
    asked: &ProofCues,
) -> Result<Vec<ProofStep>, String> {
    match asked {
        ProofCues::Current => Ok(vec![ProofStep {
            cue_index: None,
            cue_id: None,
            cue_name: "Current look".into(),
            fade_seconds: 0.0,
        }]),
        ProofCues::All => {
            if cues.is_empty() {
                return Ok(vec![ProofStep {
                    cue_index: None,
                    cue_id: None,
                    cue_name: "Current look".into(),
                    fade_seconds: 0.0,
                }]);
            }
            let non_hits: Vec<ProofStep> = cues
                .iter()
                .enumerate()
                .filter(|(_, c)| !c.is_hit())
                .map(|(i, c)| ProofStep {
                    cue_index: Some(i),
                    cue_id: Some(c.id.clone()),
                    cue_name: if c.name.is_empty() {
                        c.id.clone()
                    } else {
                        c.name.clone()
                    },
                    fade_seconds: c.fade_seconds,
                })
                .collect();
            if !non_hits.is_empty() {
                return Ok(non_hits);
            }
            Ok(cues
                .iter()
                .enumerate()
                .map(|(i, c)| ProofStep {
                    cue_index: Some(i),
                    cue_id: Some(c.id.clone()),
                    cue_name: if c.name.is_empty() {
                        c.id.clone()
                    } else {
                        c.name.clone()
                    },
                    fade_seconds: c.fade_seconds,
                })
                .collect())
        }
        ProofCues::List(wanted) => {
            let mut out = Vec::with_capacity(wanted.len());
            for key in wanted {
                let Some((i, c)) = cues
                    .iter()
                    .enumerate()
                    .find(|(_, c)| c.id == *key || c.name == *key)
                else {
                    return Err(format!("No cue {key:?}."));
                };
                out.push(ProofStep {
                    cue_index: Some(i),
                    cue_id: Some(c.id.clone()),
                    cue_name: if c.name.is_empty() {
                        c.id.clone()
                    } else {
                        c.name.clone()
                    },
                    fade_seconds: c.fade_seconds,
                });
            }
            Ok(out)
        }
    }
}

fn render_meant_projector(app: &mut LumapApp, projector: &str) -> Result<Rgba, String> {
    let output = app
        .editor
        .project
        .output(projector)
        .ok_or_else(|| format!("No projector {projector}."))?;
    let (pw, ph) = (output.width.max(1), output.height.max(1));
    let rw = pw.min(640);
    let rh = ((u64::from(ph) * u64::from(rw)) / u64::from(pw)).max(1) as u32;
    let scene = scene_for(&mut app.editor, projector)
        .ok_or_else(|| format!("{projector}'s picture could not be made."))?;
    let rendered = lumap_render::software::render_at(&scene, rw, rh);
    Ok(Rgba {
        width: rw,
        height: rh,
        data: rendered.into_raw(),
    })
}

fn save_local_photo(
    out_dir: &std::path::Path,
    scene_idx: usize,
    projector: &str,
    photo: &Rgba,
) -> Result<String, String> {
    let dir = out_dir.join("proof").join("photos");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("scene-{scene_idx}-{projector}.png"));
    let png = encode_png(photo)?;
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}
