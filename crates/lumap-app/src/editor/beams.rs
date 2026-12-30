//! Beam dimming, frame by frame: which side cameras watch which projectors, and what
//! each projector may light now. The judging is `lumap_session::beam`'s, on its own threads;
//! this only reads what it last said and never waits for it.

use super::LumapApp;
use lumap_core::project::{CameraRole, CameraSlot};
use lumap_render::scene::BeamRaster;
use lumap_session::beam::ramp::{limit_show_jump, RasterRamp};
use lumap_session::beam::{
    both, climb_rise_secs, dark, delay_note, is_weak_projector_view, scene_luma,
    watched_share_view, window_width_secs, BeamScanView, BeamVerdict, BeamWatch, PersonHold,
    WatchSource, Watched, BESIDE_PROJECTOR_NOTE, CLEAR, DARK, MAIN_CAMERA_HELD_NOTE, RASTER,
    RECENT_PERSON_SECS, RISE_SECS,
};
use lumap_session::scan::ScanData;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Remembered last judgement for a `(slot_id, projector)` pair so a lost camera keeps
/// places where somebody stood dark for Hold's wait while dimming the rest to 30 % (D1).
struct LostMemory {
    scan: Arc<ScanData>,
    person_hold: Arc<PersonHold>,
}

/// The side cameras watching beams, by slot id.
#[derive(Default)]
pub struct Beams {
    watches: HashMap<String, BeamWatch>,
    /// How much of a projector's frame each camera can watch, by slot and projector, worked
    /// out once for the scan it is of.
    shares: HashMap<(String, String), (Arc<ScanData>, f64)>,
    /// Whether each projector's contrast is too weak (< 120 levels) to clear 30 % on its own.
    weak: HashMap<(String, String), (Arc<ScanData>, bool)>,
    /// Per-projector frame-clock ramp state (dark at once, rise >= 0.5 s).
    ramps: HashMap<String, RasterRamp>,
    /// Previous frame tick time for frame-clock ramping.
    last_tick: Option<Instant>,
    /// Last time somebody was seen in each projector's beam (for 10 s show-jump limiting).
    last_seen_person: HashMap<String, Instant>,
    /// Last allowed undimmed show brightness per projector (used while someone was seen recently).
    prev_show_luma: HashMap<String, Vec<f64>>,
    /// Per `(slot_id, projector)` last judgement memory for lost-camera 30 % + held dark.
    lost_memory: HashMap<(String, String), LostMemory>,
    /// Whether each beam-dimming camera slot is currently considered lost.
    lost_slots: HashMap<String, bool>,
    /// Last raster sent to each `(slot_id, projector)` beam worker so brightness changes are noted right away.
    last_sent_beam: HashMap<(String, String), Arc<BeamRaster>>,
    /// Pauses beam worker threads while `true` (used by tests to simulate a slow worker).
    pub(super) worker_hold: Arc<AtomicBool>,
}

impl Beams {
    /// True while the camera of slot `id` watches a beam.
    pub(super) fn watches(&self, id: &str) -> bool {
        self.watches.contains_key(id)
    }
}

/// The end of the note on a projector that is lit whoever stands in its light.
pub const UNPROTECTED: &str = "is not protected: scan it with this camera first.";
/// Card copy when a previously judging beam camera is lost (owner decision D1).
pub const CAMERA_LOST: &str = "The camera stopped, so lumap cannot see people. The picture is dimmed to be gentle. Fix the camera or turn dimming off.";
/// Note when a projector is too weak (`white - black < 120` levels) to clear 30 % by itself.
const WEAK_PROJECTOR: &str =
    "is too dim for this camera to clear automatically (white is less than 120 levels over black).";

impl LumapApp {
    /// Any scanned camera role (`Main`, `SecondView`, `AudienceView`) with beam dimming enabled.
    fn beam_cameras(&self) -> Vec<CameraSlot> {
        self.editor
            .project
            .camera
            .all_slots()
            .into_iter()
            .filter(|v| {
                matches!(
                    v.role,
                    CameraRole::Main | CameraRole::SecondView | CameraRole::AudienceView
                ) && v.beam_dimming
            })
            .collect()
    }

    /// Measured lag in milliseconds for `slot` on `scan` (`AuxScanView::lag_ms`, falling back to
    /// the per-camera lag table in `scan/times.rs`, which also stores the main camera's lag).
    fn slot_lag_ms(&self, slot: &CameraSlot, scan: Option<&ScanData>) -> u64 {
        if let Some(aux) = scan.and_then(|s| s.views.get(&slot.id)) {
            if aux.lag_ms > 0 {
                return aux.lag_ms;
            }
        }
        self.editor
            .scans
            .timing(&slot.hub_key())
            .map_or(0, lumap_session::scan::times::Timing::as_ms)
    }

    /// Active depth report from the vision worker (when running) or standalone Kinect ingest.
    fn current_depth_report(&self) -> lumap_vision::depth_input::DepthReport {
        self.vision.as_ref().map_or_else(
            || self.live.kinect.latest_report().clone(),
            |v| v.seen().depth,
        )
    }

    /// Builds a projector-space Kinect beam raster for `projector`, warping through the scan eye
    /// when calibrated and falling back to raw `beam_dimming_bytes` only when unscanned.
    /// Returns `(raster, depth_sees_empty)`.
    fn kinect_beam_for_projector(
        &self,
        depth: &lumap_vision::depth_input::DepthReport,
        projector: &str,
    ) -> Option<(BeamRaster, bool)> {
        if !depth.active {
            return None;
        }
        let mask = depth.mask.as_deref()?;
        if let Some(scan) = self.editor.scans.get(projector) {
            let main_cam = self.editor.project.camera.main_camera();
            let eye = self
                .vision
                .as_ref()
                .and_then(|v| scan.eye(v.camera()))
                .or_else(|| scan.eye(&main_cam))
                .or_else(|| scan.eye(""));
            if let Some(eye) = eye.filter(|e| {
                e.corr.cam_w > 0 && e.corr.cam_h > 0 && e.map.proj_w > 0 && e.map.proj_h > 0
            }) {
                let cam_gray = mask.to_gray(eye.corr.cam_w, eye.corr.cam_h);
                let (pw, ph) = (f64::from(eye.map.proj_w), f64::from(eye.map.proj_h));
                let (rw, rh) = (f64::from(RASTER.0), f64::from(RASTER.1));
                let warped =
                    lumap_vision::shadow::to_projector(&cam_gray, RASTER.0, RASTER.1, &|pt| {
                        eye.map
                            .sample(lumap_core::geom::Vec2::new(pt.x / rw * pw, pt.y / rh * ph))
                    });
                let dilated = dilate_mask(&warped.data, RASTER.0 as usize, RASTER.1 as usize, 3);
                let empty = !dilated.iter().any(|&v| v > 0);
                return BeamRaster::new(RASTER.0, RASTER.1, dilated).map(|r| (r, empty));
            }
        }
        let bytes = depth.beam_dimming_bytes(RASTER.0, RASTER.1)?;
        let empty = !bytes.iter().any(|&v| v > 0);
        BeamRaster::new(RASTER.0, RASTER.1, bytes).map(|r| (r, empty))
    }

    /// Works out what every projector may light now, from what its side cameras last saw.
    ///
    /// While lumap itself measures the room (a scan, a position check) the projectors show test
    /// patterns that must arrive whole, and somebody started that: nothing is dimmed then.
    #[allow(clippy::too_many_lines)]
    pub(super) fn tick_beams(&mut self, now: Instant) {
        self.editor.beams.clear();
        self.editor.beam_notes.clear();
        let dt_secs = self.live.beams.last_tick.map_or(0.0, |prev| {
            now.saturating_duration_since(prev).as_secs_f64()
        });
        self.live.beams.last_tick = Some(now);

        let slots = self.beam_cameras();
        self.live
            .beams
            .watches
            .retain(|id, _| slots.iter().any(|s| s.id == *id));
        self.live
            .beams
            .lost_slots
            .retain(|id, _| slots.iter().any(|s| s.id == *id));
        self.live
            .beams
            .lost_memory
            .retain(|(id, _), _| slots.iter().any(|s| s.id == *id));
        if slots.is_empty() {
            self.live.beams.shares.clear();
            self.live.beams.weak.clear();
            self.live.beams.ramps.clear();
            self.live.beams.last_seen_person.clear();
            self.live.beams.prev_show_luma.clear();
            self.live.beams.last_sent_beam.clear();
            return;
        }
        if self.optical_scan_active() {
            self.live.beams.watches.clear();
            self.live.beams.ramps.clear();
            return;
        }
        let projectors: Vec<String> = self
            .editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .map(|o| o.id.clone())
            .collect();
        self.live
            .beams
            .ramps
            .retain(|p, _| projectors.iter().any(|id| id == p));
        let depth_report = self.current_depth_report();
        let depth_beams: HashMap<String, (BeamRaster, bool)> = projectors
            .iter()
            .filter_map(|p| {
                self.kinect_beam_for_projector(&depth_report, p)
                    .map(|kb| (p.clone(), kb))
            })
            .collect();
        let mut wanted_by_proj: HashMap<String, BeamRaster> = HashMap::new();
        let mut hold_by_proj: HashMap<String, Option<Vec<bool>>> = HashMap::new();
        let mut climb_by_proj: HashMap<String, f64> = HashMap::new();
        let mut hard_dark: HashMap<String, bool> = HashMap::new();
        let mut watched: Vec<(String, Vec<(String, Arc<ScanData>)>)> = Vec::new();
        for slot in &slots {
            let key = slot.hub_key();
            lumap_sources::live_input::camera::set_view(&key, slot.view);
            let held = self.camera_is_busy(&slot.id) || self.camera_is_busy(&key);
            // The hub's one stream of this camera, never one of its own.
            let stream = if held {
                None
            } else {
                self.camera.ensure(&key, now)
            };
            let hold = Arc::clone(&self.live.beams.worker_hold);
            let is_main = slot.role == CameraRole::Main;
            let main_lag = self.slot_lag_ms(slot, None);
            let watches = &mut self.live.beams.watches;
            match stream {
                None => {
                    watches.remove(&slot.id);
                }
                Some(stream)
                    if watches
                        .get(&slot.id)
                        .is_some_and(|w| w.watches(&stream) && w.view() == slot.view) =>
                {
                    if let Some(w) = watches.get(&slot.id) {
                        w.set_main_lag_ms(main_lag);
                    }
                }
                Some(stream) => {
                    let watch = BeamWatch::start_with_source(
                        WatchSource {
                            camera_id: slot.id.clone(),
                            is_main,
                            camera_key: key.clone(),
                            view: slot.view,
                        },
                        stream,
                        hold,
                    );
                    watch.set_main_lag_ms(main_lag);
                    watches.insert(slot.id.clone(), watch);
                }
            }
            let mut sees = Vec::new();
            let mut slot_lost = false;
            for projector in &projectors {
                let depth_confirms_empty =
                    depth_beams.get(projector).is_some_and(|(_, empty)| *empty);
                let outcome = self.judge_beam(slot, projector, depth_confirms_empty, now);
                if outcome.lost {
                    slot_lost = true;
                }
                if let Some(scan) = outcome.scan {
                    let lag_ms = self.slot_lag_ms(slot, Some(&scan));
                    let pace = climb_rise_secs(window_width_secs(lag_ms));
                    climb_by_proj
                        .entry(projector.clone())
                        .and_modify(|cur| *cur = cur.max(pace))
                        .or_insert(pace);
                    sees.push((projector.clone(), scan));
                }
                if outcome.hard_dark {
                    hard_dark.insert(projector.clone(), true);
                }
                if let Some(raster) = outcome.raster {
                    wanted_by_proj
                        .entry(projector.clone())
                        .and_modify(|cur| *cur = both(cur, &raster))
                        .or_insert_with(|| (*raster).clone());
                }
                // Only hold SelfRising pixels when every fresh camera agrees they are SelfRising.
                if let Some(rising) = outcome.self_rising {
                    hold_by_proj
                        .entry(projector.clone())
                        .and_modify(|cur| {
                            if let Some(mask) = cur {
                                if mask.len() == rising.len() {
                                    for (a, &b) in mask.iter_mut().zip(rising.iter()) {
                                        *a &= b;
                                    }
                                } else {
                                    *cur = None;
                                }
                            }
                        })
                        .or_insert_with(|| Some((*rising).clone()));
                } else if outcome.had_raster {
                    hold_by_proj.insert(projector.clone(), None);
                }
            }
            self.live
                .beams
                .lost_slots
                .insert(slot.id.clone(), slot_lost);
            watched.push((slot.id.clone(), sees));
        }

        // Merge active Kinect depth silhouette into dark-room beam protection for every projector.
        if !depth_beams.is_empty() {
            for (projector, (kb, empty)) in &depth_beams {
                if !empty {
                    self.live
                        .beams
                        .last_seen_person
                        .insert(projector.clone(), now);
                }
                wanted_by_proj
                    .entry(projector.clone())
                    .and_modify(|cur| *cur = both(cur, kb))
                    .or_insert_with(|| kb.clone());
            }
            for slot in &slots {
                self.editor
                    .beam_notes
                    .entry(slot.id.clone())
                    .or_default()
                    .push("Kinect depth silhouette active for dark-room beam dimming.".to_string());
            }
        }

        // Apply per-projector frame-clock ramp (and 10 s show-jump limiting when someone was seen).
        for (projector, mut wanted) in wanted_by_proj {
            if hard_dark.get(&projector).copied().unwrap_or(false) {
                let ramp = self.live.beams.ramps.entry(projector.clone()).or_default();
                ramp.reset_dark();
                self.editor.beams.insert(projector, Arc::new(dark()));
                continue;
            }
            let recent_person = self
                .live
                .beams
                .last_seen_person
                .get(&projector)
                .is_some_and(|&at| {
                    now.saturating_duration_since(at) <= Duration::from_secs_f64(RECENT_PERSON_SECS)
                });
            if recent_person {
                if let Some(show) = self.editor.undimmed_output_scene(&projector) {
                    let luma = scene_luma(&show);
                    let prev = self
                        .live
                        .beams
                        .prev_show_luma
                        .entry(projector.clone())
                        .or_default();
                    let cap = limit_show_jump(prev, &luma.data, luma.width, luma.height, dt_secs);
                    wanted = both(&wanted, &cap);
                }
            } else {
                self.live.beams.prev_show_luma.remove(&projector);
            }
            let hold_mask = hold_by_proj.get(&projector).and_then(Option::as_deref);
            let climb_secs = climb_by_proj.get(&projector).copied().unwrap_or(RISE_SECS);
            let ramp = self.live.beams.ramps.entry(projector.clone()).or_default();
            let ramped = ramp.step_paced(&wanted, dt_secs, hold_mask, climb_secs);
            self.editor.beams.insert(projector, Arc::new(ramped));
        }

        // What the windows show is said after all of it is decided: the dimming is part of it.
        // Whenever a projector's dimming raster changes, notify immediately so the camera never
        // mistakes lumap's own brightening for a person stepping into the beam.
        for (id, sees) in watched {
            let beam_changed = sees.iter().any(|(projector, _)| {
                let key = (id.clone(), projector.clone());
                match (
                    self.live.beams.last_sent_beam.get(&key),
                    self.editor.beams.get(projector),
                ) {
                    (Some(prev), Some(cur)) => prev.as_ref() != cur.as_ref(),
                    (None, None) => false,
                    _ => true,
                }
            });
            let due = self
                .live
                .beams
                .watches
                .get(&id)
                .is_some_and(|w| w.due(now) || w.watch_changed(&sees) || beam_changed);
            if !due {
                continue;
            }
            let mut shows = HashMap::new();
            let list = sees
                .into_iter()
                .map(|(projector, scan)| {
                    let key = (id.clone(), projector.clone());
                    if let Some(cur) = self.editor.beams.get(&projector) {
                        self.live.beams.last_sent_beam.insert(key, Arc::clone(cur));
                    } else {
                        self.live.beams.last_sent_beam.remove(&key);
                    }
                    shows.insert(
                        projector.clone(),
                        self.editor.undimmed_output_scene(&projector),
                    );
                    Watched {
                        scene: self.editor.output_scene(&projector),
                        projector,
                        scan,
                    }
                })
                .collect();
            if let Some(w) = self.live.beams.watches.get_mut(&id) {
                w.watch_with_show(list, shows, now);
            }
        }
    }

    /// Re-checks beam safety after UI/panel edits and immediately before projector windows draw,
    /// so turning, mirroring, busy-holding, or enabling a beam camera takes effect in the very
    /// same frame instead of letting one frame of stale mask through.
    pub(super) fn recheck_beams_after_ui(&mut self) {
        if self.optical_scan_active() {
            return;
        }
        let slots = self.beam_cameras();
        if slots.is_empty() {
            if !self.editor.beams.is_empty() {
                self.editor.beams.clear();
                self.editor.invalidate_frame_scenes();
            }
            self.live.beams.watches.clear();
            return;
        }
        let now = Instant::now();
        let projectors: Vec<String> = self
            .editor
            .project
            .outputs
            .iter()
            .filter(|o| o.enabled)
            .map(|o| o.id.clone())
            .collect();
        let mut changed = false;
        for slot in &slots {
            let key = slot.hub_key();
            let view_changed = self
                .live
                .beams
                .watches
                .get(&slot.id)
                .is_some_and(|w| w.view() != slot.view);
            if view_changed {
                lumap_sources::live_input::camera::set_view(&key, slot.view);
                self.live.beams.watches.remove(&slot.id);
            }
            let held = self.camera_is_busy(&slot.id) || self.camera_is_busy(&key);
            let missing_watch = !self.live.beams.watches.contains_key(&slot.id);
            for projector in &projectors {
                let scan = self.editor.scans.get(projector);
                let lag_ms = self.slot_lag_ms(slot, scan.as_deref());
                let is_main = slot.role == CameraRole::Main;
                let view = scan
                    .as_deref()
                    .and_then(|s| BeamScanView::for_slot(s, &slot.id, is_main, &key, lag_ms));
                if self.editor.scans.loading(projector) {
                    let already_dark = self
                        .editor
                        .beams
                        .get(projector)
                        .is_some_and(|b| b.data.iter().all(|v| *v == DARK));
                    if !already_dark {
                        self.live
                            .beams
                            .ramps
                            .entry(projector.clone())
                            .or_default()
                            .reset_dark();
                        self.editor
                            .beams
                            .insert(projector.clone(), Arc::new(dark()));
                        changed = true;
                    }
                    continue;
                }
                let must_block = view.is_some_and(|v| v.view != slot.view)
                    || (view.is_some() && (held || missing_watch || view_changed));
                if !must_block {
                    continue;
                }
                // By owner decision D1, a lost camera (after having judged this scan) dims to
                // 30 % while keeping held person places dark; before any judgement it stays dark.
                let block = self.lost_or_dark(&slot.id, projector, scan.as_ref(), now);
                let joined = match self.editor.beams.get(projector) {
                    Some(existing) => both(existing, &block),
                    None => block,
                };
                let ramp = self.live.beams.ramps.entry(projector.clone()).or_default();
                let applied = ramp.step(&joined, 0.0, None);
                let unchanged = self
                    .editor
                    .beams
                    .get(projector)
                    .is_some_and(|cur| cur.as_ref() == &applied);
                if !unchanged {
                    self.editor
                        .beams
                        .insert(projector.clone(), Arc::new(applied));
                    changed = true;
                }
            }
        }
        if changed {
            self.editor.invalidate_frame_scenes();
        }
    }

    /// Lost-camera raster (30 % overall, held person dark by D1) if `(slot_id, projector)` has
    /// previously been judged for `scan`, otherwise completely dark.
    fn lost_or_dark(
        &self,
        slot_id: &str,
        projector: &str,
        scan: Option<&Arc<ScanData>>,
        now: Instant,
    ) -> BeamRaster {
        let Some(scan) = scan else {
            return dark();
        };
        let key = (slot_id.to_string(), projector.to_string());
        match self.live.beams.lost_memory.get(&key) {
            Some(mem) if Arc::ptr_eq(&mem.scan, scan) => mem.person_hold.lost_raster_at(now),
            _ => dark(),
        }
    }

    /// Decides what `slot`'s camera lets `projector` light now and says it in words for the
    /// camera's card.
    #[allow(clippy::too_many_lines)]
    fn judge_beam(
        &mut self,
        slot: &CameraSlot,
        projector: &str,
        depth_confirms_empty: bool,
        now: Instant,
    ) -> BeamOutcome {
        let scan = self.editor.scans.get(projector);
        let key = slot.hub_key();
        let is_main = slot.role == CameraRole::Main;
        let lag_ms = self.slot_lag_ms(slot, scan.as_deref());
        let view = scan
            .as_deref()
            .and_then(|s| BeamScanView::for_slot(s, &slot.id, is_main, &key, lag_ms));
        let view_match = view.map(|v| (v.view, v.lag_ms));
        let mem_key = (slot.id.clone(), projector.to_string());
        let mut outcome = BeamOutcome::default();
        let mut notes = Vec::new();
        match (&scan, view_match) {
            _ if self.editor.scans.loading(projector) => {
                self.live.beams.lost_memory.remove(&mem_key);
                outcome.raster = Some(Arc::new(dark()));
                outcome.hard_dark = true;
                outcome.had_raster = true;
                notes.push(format!("{projector} is dark until its scan is loaded."));
            }
            (Some(scan), Some((scan_view, view_lag_ms))) if scan_view == slot.view => {
                let share = self.beam_share(slot, projector, scan, view_lag_ms);
                let weak = self.beam_weak(slot, projector, scan, view_lag_ms);
                let verdict = self
                    .live
                    .beams
                    .watches
                    .get(&slot.id)
                    .map(|w| w.judge_verdict(projector, scan, now));
                outcome.scan = Some(Arc::clone(scan));
                outcome.had_raster = true;
                match verdict {
                    Some(BeamVerdict::Fresh {
                        raster,
                        self_rising,
                        person_seen,
                        very_close,
                        person_hold,
                    }) => {
                        self.live.beams.lost_memory.insert(
                            mem_key,
                            LostMemory {
                                scan: Arc::clone(scan),
                                person_hold,
                            },
                        );
                        if person_seen {
                            self.live
                                .beams
                                .last_seen_person
                                .insert(projector.to_string(), now);
                        }
                        let cleared_by_depth = depth_confirms_empty
                            && !person_seen
                            && !very_close
                            && raster.data.contains(&lumap_session::beam::DIM_30)
                            && raster
                                .data
                                .iter()
                                .all(|&v| v == CLEAR || v == lumap_session::beam::DIM_30);
                        let raster = if cleared_by_depth {
                            Arc::new(BeamRaster {
                                width: raster.width,
                                height: raster.height,
                                data: vec![CLEAR; raster.data.len()],
                            })
                        } else {
                            raster
                        };
                        let note = if very_close {
                            format!(
                                "{projector} is dimmed to 10 % (very close): {share} of its picture is watched."
                            )
                        } else if cleared_by_depth {
                            format!(
                                "{projector} is clear (Kinect depth confirms empty dark room): {share} of its picture is watched."
                            )
                        } else if raster.data.iter().all(|v| *v == CLEAR) {
                            format!("{projector} is clear: {share} of its picture is watched.")
                        } else {
                            format!("{projector} is dimmed: {share} of its picture is watched.")
                        };
                        notes.push(note);
                        notes.push(delay_note(view_lag_ms));
                        if view_lag_ms > 0 {
                            notes.push(format!("Measured delay: {view_lag_ms} ms."));
                        }
                        if is_main {
                            notes.push(BESIDE_PROJECTOR_NOTE.to_string());
                            notes.push(MAIN_CAMERA_HELD_NOTE.to_string());
                        }
                        if weak {
                            notes.push(format!("{projector} {WEAK_PROJECTOR}"));
                        }
                        outcome.raster = Some(raster);
                        outcome.self_rising = Some(self_rising);
                    }
                    Some(BeamVerdict::Lost {
                        raster,
                        person_hold,
                    }) => {
                        self.live.beams.lost_memory.insert(
                            mem_key,
                            LostMemory {
                                scan: Arc::clone(scan),
                                person_hold,
                            },
                        );
                        outcome.raster = Some(raster);
                        outcome.lost = true;
                        notes.push(format!("{projector}: {CAMERA_LOST}"));
                    }
                    None | Some(BeamVerdict::Unjudged) => {
                        // Watch dropped (camera busy/stopped/disconnected) or not yet judged on
                        // this watch: use remembered lost state (30 % by D1, held person dark) if
                        // previously judged on this scan, else stay completely dark.
                        let mem = self
                            .live
                            .beams
                            .lost_memory
                            .get(&mem_key)
                            .filter(|m| Arc::ptr_eq(&m.scan, scan));
                        if let Some(m) = mem {
                            outcome.raster = Some(Arc::new(m.person_hold.lost_raster_at(now)));
                            outcome.lost = true;
                            notes.push(format!("{projector}: {CAMERA_LOST}"));
                        } else {
                            outcome.raster = Some(Arc::new(dark()));
                            outcome.hard_dark = true;
                            notes.push(format!(
                                "{projector} is dark until the camera's picture arrives."
                            ));
                        }
                    }
                }
            }
            (Some(scan), Some(_)) => {
                outcome.had_raster = true;
                let mem = self
                    .live
                    .beams
                    .lost_memory
                    .get(&mem_key)
                    .filter(|m| Arc::ptr_eq(&m.scan, scan));
                if let Some(m) = mem {
                    outcome.raster = Some(Arc::new(m.person_hold.lost_raster_at(now)));
                    outcome.lost = true;
                    notes.push(format!(
                        "{projector}: the camera was turned since its scan. Scan again. {CAMERA_LOST}"
                    ));
                } else {
                    outcome.raster = Some(Arc::new(dark()));
                    outcome.hard_dark = true;
                    notes.push(format!(
                        "{projector} is dark: the camera was turned since its scan. Scan again."
                    ));
                }
            }
            _ => {
                self.live.beams.lost_memory.remove(&mem_key);
                notes.push(format!("{projector} {UNPROTECTED}"));
            }
        }
        self.editor
            .beam_notes
            .entry(slot.id.clone())
            .or_default()
            .extend(notes);
        outcome
    }

    /// How much of `projector`'s frame `slot`'s camera can watch, in words.
    fn beam_share(
        &mut self,
        slot: &CameraSlot,
        projector: &str,
        scan: &Arc<ScanData>,
        lag_ms: u64,
    ) -> String {
        let key = (slot.id.clone(), projector.to_string());
        let cam_key = slot.hub_key();
        let is_main = slot.role == CameraRole::Main;
        let shares = &mut self.live.beams.shares;
        let share = match shares.get(&key) {
            Some((of, share)) if Arc::ptr_eq(of, scan) => *share,
            _ => {
                let share = BeamScanView::for_slot(scan, &slot.id, is_main, &cam_key, lag_ms)
                    .map_or(0.0, |v| watched_share_view(&v));
                shares.insert(key, (Arc::clone(scan), share));
                share
            }
        };
        format!("{:.0} %", share * 100.0)
    }

    /// Whether `projector` is too weak (`white - black < 120`) for 30 % light to clear by itself.
    fn beam_weak(
        &mut self,
        slot: &CameraSlot,
        projector: &str,
        scan: &Arc<ScanData>,
        lag_ms: u64,
    ) -> bool {
        let key = (slot.id.clone(), projector.to_string());
        let cam_key = slot.hub_key();
        let is_main = slot.role == CameraRole::Main;
        let weak = &mut self.live.beams.weak;
        match weak.get(&key) {
            Some((of, flag)) if Arc::ptr_eq(of, scan) => *flag,
            _ => {
                let flag = BeamScanView::for_slot(scan, &slot.id, is_main, &cam_key, lag_ms)
                    .is_some_and(|v| is_weak_projector_view(&v));
                weak.insert(key, (Arc::clone(scan), flag));
                flag
            }
        }
    }
}

#[derive(Default)]
struct BeamOutcome {
    scan: Option<Arc<ScanData>>,
    raster: Option<Arc<BeamRaster>>,
    self_rising: Option<Arc<Vec<bool>>>,
    hard_dark: bool,
    had_raster: bool,
    lost: bool,
}

fn dilate_mask(src: &[u8], w: usize, h: usize, grow_px: usize) -> Vec<u8> {
    let mut out = vec![0u8; w.saturating_mul(h)];
    if src.len() != out.len() || w == 0 || h == 0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            if src[y * w + x] == 0 {
                continue;
            }
            for yy in y.saturating_sub(grow_px)..=(y + grow_px).min(h - 1) {
                let row = yy * w;
                out[row + x.saturating_sub(grow_px)..=row + (x + grow_px).min(w - 1)].fill(255);
            }
        }
    }
    out
}
