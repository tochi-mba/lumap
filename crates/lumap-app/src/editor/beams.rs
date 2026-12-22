//! Eye-safe beam dimming, frame by frame: which side cameras watch which projectors, and what
//! each projector may light now. The judging is `lumap_session::beam`'s, on its own threads;
//! this only reads what it last said and never waits for it.

use super::LumapApp;
use lumap_core::project::{CameraRole, CameraSlot};
use lumap_session::beam::{both, dark, watched_share, BeamWatch, Watched};
use lumap_session::scan::ScanData;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

/// The side cameras watching beams, by slot id.
#[derive(Default)]
pub struct Beams {
    watches: HashMap<String, BeamWatch>,
    /// How much of a projector's frame each camera can watch, by slot and projector, worked
    /// out once for the scan it is of.
    shares: HashMap<(String, String), (Arc<ScanData>, f64)>,
}

impl Beams {
    /// True while the camera of slot `id` watches a beam.
    pub(super) fn watches(&self, id: &str) -> bool {
        self.watches.contains_key(id)
    }
}

/// The end of the note on a projector that is lit whoever stands in its light.
pub const UNPROTECTED: &str = "is not protected: scan it with this camera first.";
/// What a projector lights while nobody can say who stands in its beam, in words.
const DARK: &str = "is dark until the camera's picture is back";

impl LumapApp {
    /// The cameras that dim beams.
    fn beam_cameras(&self) -> Vec<CameraSlot> {
        let views = &self.editor.project.camera.views;
        let dims = |v: &&CameraSlot| v.role == CameraRole::SecondView && v.beam_dimming;
        views.iter().filter(dims).cloned().collect()
    }

    /// Works out what every projector may light now, from what its side cameras last saw.
    ///
    /// While lumap itself measures the room (a scan, a position check) the projectors show test
    /// patterns that must arrive whole, and somebody started that: nothing is dimmed then.
    pub(super) fn tick_beams(&mut self, now: Instant) {
        self.editor.beams.clear();
        self.editor.beam_notes.clear();
        let slots = self.beam_cameras();
        self.live
            .beams
            .watches
            .retain(|id, _| slots.iter().any(|s| s.id == *id));
        if slots.is_empty() {
            self.live.beams.shares.clear();
            return;
        }
        if self.optical_scan_active() {
            self.live.beams.watches.clear();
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
            let watches = &mut self.live.beams.watches;
            match stream {
                None => {
                    watches.remove(&slot.id);
                }
                Some(stream) if watches.get(&slot.id).is_some_and(|w| w.watches(&stream)) => {}
                Some(stream) => {
                    watches.insert(slot.id.clone(), BeamWatch::start(&slot.id, stream));
                }
            }
            let mut sees = Vec::new();
            for projector in &projectors {
                if let Some(scan) = self.judge_beam(slot, projector, now) {
                    sees.push((projector.clone(), scan));
                }
            }
            watched.push((slot.id.clone(), sees));
        }
        // What the windows show is said after all of it is decided: the dimming is part of it.
        for (id, sees) in watched {
            if !self.live.beams.watches.get(&id).is_some_and(|w| w.due(now)) {
                continue;
            }
            let list = sees
                .into_iter()
                .map(|(projector, scan)| Watched {
                    scene: self.editor.output_scene(&projector),
                    projector,
                    scan,
                })
                .collect();
            if let Some(w) = self.live.beams.watches.get_mut(&id) {
                w.watch(list, now);
            }
        }
    }

    /// Decides what `slot`'s camera lets `projector` light now and says it in words for the
    /// camera's card. Gives the scan to watch by, when that camera has one that still fits.
    fn judge_beam(
        &mut self,
        slot: &CameraSlot,
        projector: &str,
        now: Instant,
    ) -> Option<Arc<ScanData>> {
        let scan = self.editor.scans.get(projector);
        let view = scan.as_ref().and_then(|s| s.views.get(&slot.id));
        let (scan, beam, note) = match (&scan, view) {
            _ if self.editor.scans.loading(projector) => (
                None,
                Some(Arc::new(dark())),
                format!("{projector} is dark until its scan is loaded."),
            ),
            (Some(scan), Some(view)) if view.stats.view == slot.view => {
                let share = self.beam_share(&slot.id, projector, scan);
                let said = self
                    .live
                    .beams
                    .watches
                    .get(&slot.id)
                    .and_then(|w| w.judge(projector, now));
                let note = match &said {
                    Some(b) if b.data.iter().all(|v| *v == 0) => {
                        format!("{projector} is clear: {share} of its picture is watched.")
                    }
                    Some(_) => format!("{projector} is dimmed: {share} of its picture is watched."),
                    None => format!("{projector} {DARK}."),
                };
                let beam = said.unwrap_or_else(|| Arc::new(dark()));
                (Some(Arc::clone(scan)), Some(beam), note)
            }
            (Some(_), Some(_)) => (
                None,
                Some(Arc::new(dark())),
                format!("{projector} is dark: the camera was turned since its scan. Scan again."),
            ),
            _ => (None, None, format!("{projector} {UNPROTECTED}")),
        };
        if let Some(beam) = beam {
            let beams = &mut self.editor.beams;
            let joined = match beams.get(projector) {
                Some(other) => Arc::new(both(other, &beam)),
                None => beam,
            };
            beams.insert(projector.to_string(), joined);
        }
        self.editor
            .beam_notes
            .entry(slot.id.clone())
            .or_default()
            .push(note);
        scan
    }

    /// How much of `projector`'s frame the camera in slot `id` can watch, in words.
    fn beam_share(&mut self, id: &str, projector: &str, scan: &Arc<ScanData>) -> String {
        let key = (id.to_string(), projector.to_string());
        let shares = &mut self.live.beams.shares;
        let share = match shares.get(&key) {
            Some((of, share)) if Arc::ptr_eq(of, scan) => *share,
            _ => {
                let share = scan.views.get(id).map_or(0.0, watched_share);
                shares.insert(key, (Arc::clone(scan), share));
                share
            }
        };
        format!("{:.0} %", share * 100.0)
    }
}
