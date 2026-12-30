//! A drawn room to run any room effect in, with no projector, camera or sound: what
//! `examples/room_fx_sheets.rs` films. Built only for tests and with the `test-sandbox`
//! feature, so none of it is in a release.
//!
//! An effect is drawn by the same call as on a room source's own thread, so a new
//! [`RoomEffect`] works here as soon as the app can draw it.

use crate::room::{self, Inputs, LiveSignals, State};
use crate::scan::{drawn_scan, ScanData};
use crate::vision::Shared as VisionShared;
use lumap_core::project::{RoomEffect, RoomTuning, SourceKind};
use lumap_sources::Frame;
use lumap_vision::room_fx::Lamp;
use lumap_vision::testroom::{Block, DrawnRoom};
use lumap_vision::Gray;
use std::sync::{Arc, PoisonError};

/// Frames a second, as a room source draws.
pub const FPS: u32 = 30;
/// The projector the drawn room is scanned from.
const PROJECTOR: &str = "left";
/// Seconds between two beats of the scene with music: 120 a minute.
const BEAT: f64 = 0.5;

/// What happens in the room while an effect runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scene {
    /// Nobody, no sound, no lamp.
    Silent,
    /// Music at 120 beats a minute.
    Beat,
    /// Two people walking to and fro, waving, as a camera sees their shadows, with the camera
    /// reaction on.
    People,
    /// One lamp, moving slowly about, its trigger pulled every four seconds.
    OneLamp,
    /// Three lamps, each a colour of its own, their triggers pulled in turn.
    ThreeLamps,
    /// A wall with nothing on it but paint, and no camera.
    BlankWall,
}

impl Scene {
    /// Every scene, in the order of the sheets.
    pub const ALL: [Self; 6] = [
        Self::Silent,
        Self::Beat,
        Self::People,
        Self::OneLamp,
        Self::ThreeLamps,
        Self::BlankWall,
    ];

    /// What its sheet is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Silent => "silent",
            Self::Beat => "beat",
            Self::People => "people",
            Self::OneLamp => "onelamp",
            Self::ThreeLamps => "threelamps",
            Self::BlankWall => "blankwall",
        }
    }
}

/// The room with things in it, as it is drawn before it is scanned: shelves, a cabinet, a
/// picture frame and clutter.
#[must_use]
pub fn furnished() -> DrawnRoom {
    let mut drawn = DrawnRoom::shelves(1.5);
    let mut bar = |x0: f64, x1: f64, y0: f64, y1: f64| {
        drawn.blocks.push(Block {
            lo: [x0, y0, 0.0],
            hi: [x1, y1, 0.08],
            tone: 0.4,
        });
    };
    // The four sides of the picture frame.
    bar(0.72, 1.28, 2.02, 2.06);
    bar(0.72, 1.28, 1.60, 1.64);
    bar(0.72, 0.76, 1.64, 2.02);
    bar(1.24, 1.28, 1.64, 2.02);
    drawn
}

/// The scans the scenes play in.
#[derive(Clone)]
pub struct Stage {
    room: Arc<ScanData>,
    blank: Arc<ScanData>,
}

impl Stage {
    /// Draws and scans both rooms: shelves, a cabinet, a picture frame and clutter; and a
    /// bare wall. A few seconds.
    #[must_use]
    pub fn new() -> Self {
        let scanned = |room: &DrawnRoom| Arc::new(drawn_scan(PROJECTOR, room.scan()));
        Self {
            room: scanned(&furnished()),
            blank: scanned(&DrawnRoom::bare(1.5)),
        }
    }

    /// The scan of the room with things in it.
    #[must_use]
    pub fn room(&self) -> &ScanData {
        &self.room
    }

    /// The room of [`Scene::Silent`] scanned again, with no surface found in it.
    #[must_use]
    pub fn nothing_found() -> ScanData {
        let mut scan = drawn_scan(PROJECTOR, DrawnRoom::shelves(1.5).scan());
        scan.found.clear();
        scan
    }

    /// The scan `scene` plays in.
    #[must_use]
    pub fn scan(&self, scene: Scene) -> &Arc<ScanData> {
        if scene == Scene::BlankWall {
            &self.blank
        } else {
            &self.room
        }
    }
}

impl Default for Stage {
    fn default() -> Self {
        Self::new()
    }
}

/// One effect running in one scene.
pub struct Run {
    kind: SourceKind,
    scene: Scene,
    inputs: Inputs,
    state: State,
    frame: u32,
    pressed: bool,
}

/// Whether the shadow of somebody at `x` (a share of the width) covers `(u, v)`, `t` seconds
/// in: head, shoulders, body, legs in stride and an arm that waves. In shares of the height.
fn somebody((u, v): (f64, f64), x: f64, t: f64) -> bool {
    let near = |a: (f64, f64), b: (f64, f64), r: f64| {
        let (ab, ap) = ((b.0 - a.0, b.1 - a.1), (u - a.0, v - a.1));
        let len = (ab.0 * ab.0 + ab.1 * ab.1).max(1e-9);
        let k = ((ap.0 * ab.0 + ap.1 * ab.1) / len).clamp(0.0, 1.0);
        (ap.0 - ab.0 * k).hypot(ap.1 - ab.1 * k) < r
    };
    let step = 0.09 * (t * 5.0).sin();
    let wave = 0.12 * (t * 3.0).sin();
    near((x, 0.26), (x, 0.28), 0.075)
        || near((x, 0.44), (x, 0.66), 0.095)
        || near((x - 0.1, 0.42), (x + 0.1, 0.42), 0.045)
        || near((x, 0.7), (x + step, 1.05), 0.05)
        || near((x, 0.7), (x - step, 1.05), 0.05)
        || near((x - 0.11, 0.43), (x - 0.16, 0.7), 0.032)
        || near((x + 0.11, 0.42), (x + 0.24, 0.3), 0.032)
        || near((x + 0.24, 0.3), (x + 0.24 + wave, 0.12), 0.028)
}

/// What a camera reports of the people in `scan`'s room `t` seconds in.
fn watch(scan: &ScanData, t: f64, seen: &VisionShared) {
    let corr = &scan.corr;
    let (w, h) = (f64::from(corr.proj_w), f64::from(corr.proj_h));
    let wide = w / h;
    let at = [
        wide * (0.35 + 0.22 * (t * 0.45).sin()),
        wide * (0.72 + 0.14 * (t * 0.31 + 1.0).sin()),
    ];
    let mask = Gray::from_fn(corr.cam_w, corr.cam_h, |x, y| {
        let Some(p) = corr.get(x, y) else {
            return 0;
        };
        let p = (p.x / h, p.y / h);
        if somebody(p, at[0], t) || somebody(p, at[1], t + 1.3) {
            255
        } else {
            0
        }
    });
    let mut seen = seen.seen.lock().unwrap_or_else(PoisonError::into_inner);
    seen.size = (corr.cam_w, corr.cam_h);
    seen.shadows.insert(PROJECTOR.into(), Arc::new(mask));
}

impl Run {
    /// `effect` from its first frame in `scene`, tinted `color`, or its own when `None`.
    #[must_use]
    pub fn new(stage: &Stage, effect: RoomEffect, scene: Scene, color: Option<[f32; 4]>) -> Self {
        let scan = stage.scan(scene);
        let (w, h) = room::source_size(Some(scan));
        Self {
            kind: SourceKind::Room {
                projector: PROJECTOR.into(),
                effect,
                color: color.unwrap_or_else(|| effect.default_color()),
                speed: 1.0,
                text: String::new(),
                tuning: RoomTuning {
                    camera_react: scene == Scene::People,
                    ..RoomTuning::default()
                },
            },
            scene,
            inputs: Inputs {
                scan: Some(Arc::clone(scan)),
                backdrop: (scene != Scene::BlankWall).then(|| Arc::new(Gray::new(w, h))),
                vision: (scene == Scene::People).then(|| Arc::new(VisionShared::default())),
                ..Inputs::default()
            },
            state: State::default(),
            frame: 0,
            pressed: false,
        }
    }

    /// Changes the effect's settings, before its first frame or while it runs.
    pub fn tune(&mut self, f: impl FnOnce(&mut RoomTuning)) {
        if let SourceKind::Room { tuning, .. } = &mut self.kind {
            f(tuning);
        }
    }

    /// Asks for the big moment on the next frame.
    pub fn press(&mut self) {
        self.pressed = true;
    }

    /// Draws against an empty room instead of the example scan.
    #[must_use]
    pub fn without_scan(mut self) -> Self {
        self.inputs.scan = None;
        self
    }

    /// Draws the next frame, a thirtieth of a second on.
    pub fn next_frame(&mut self) -> Frame {
        self.next_with(|_, _| {})
    }

    /// Draws the next frame with the provided change to the room signals.
    pub fn next_with(&mut self, change: impl FnOnce(&mut LiveSignals, f64)) -> Frame {
        let t = f64::from(self.frame) / f64::from(FPS);
        self.frame += 1;
        self.inputs.signals = signals(self.scene, t);
        if let (Some(scan), Some(seen)) = (&self.inputs.scan, &self.inputs.vision) {
            watch(scan, t, seen);
        }
        self.inputs.signals.called = std::mem::take(&mut self.pressed);
        change(&mut self.inputs.signals, t);
        // A slow figure of eight across the whole picture.
        self.inputs.sim_pointer = (self.scene == Scene::People).then(|| {
            let (u, v) = (0.5 + 0.4 * (t * 0.5).sin(), 0.5 + 0.3 * t.sin());
            ([u as f32, v as f32], false)
        });
        let dt = 1.0 / f64::from(FPS);
        room::render(&self.kind, &self.inputs, &mut self.state, dt, t, 0)
    }
}

/// What is happening in `scene` at `t` seconds.
fn signals(scene: Scene, t: f64) -> LiveSignals {
    let mut out = LiveSignals::default();
    match scene {
        Scene::Beat => {
            let pulse = (-(t % BEAT) / 0.15).exp() as f32;
            out.beat_pulse = pulse;
            out.bar_energy = 0.6;
            out.audio_peak = 0.3 + 0.5 * pulse;
            out.bpm = Some((60.0 / BEAT) as f32);
        }
        Scene::OneLamp => {
            let trigger = (-(t + 3.0).rem_euclid(4.0) / 0.25).exp() as f32;
            out.trigger_pulse = trigger;
            let lamp = Lamp {
                number: 0,
                pos: [
                    (0.5 + 0.3 * (t * 0.35).sin()) as f32,
                    (0.5 + 0.2 * (t * 0.5).cos()) as f32,
                ],
                rgb: [1.0, 0.2, 0.75],
                trigger,
                held: 0.0,
                shake: 0.0,
            };
            out.lamps = std::iter::once(lamp).collect();
        }
        Scene::ThreeLamps => {
            let places = [
                ([0.2, 0.35], [1.0, 0.15, 0.1]),
                ([0.55, 0.55], [0.1, 1.0, 0.25]),
                ([0.82, 0.3], [0.2, 0.35, 1.0]),
            ];
            out.lamps = (0u8..)
                .zip(places)
                .map(|(number, (pos, rgb))| {
                    // Each is pulled every six seconds, two seconds after the last.
                    let since = (t + 6.0 - 2.0 * f64::from(number) - 1.0).rem_euclid(6.0);
                    Lamp {
                        number,
                        pos,
                        rgb,
                        trigger: (-since / 0.25).exp() as f32,
                        held: 0.0,
                        shake: 0.0,
                    }
                })
                .collect();
            out.trigger_pulse = out.lamps.iter().map(|l| l.trigger).fold(0.0, f32::max);
        }
        Scene::Silent | Scene::People | Scene::BlankWall => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scenes_say_what_happens_in_them() {
        let beat = signals(Scene::Beat, 0.5);
        assert!(beat.raw_beat(0.5) > 0.99 && signals(Scene::Beat, 0.9).beat_pulse < 0.1);
        let one = signals(Scene::OneLamp, 1.0).lamps;
        assert!(one.len() == 1 && one[0].trigger > 0.99);
        let lamps = signals(Scene::ThreeLamps, 1.0).lamps;
        assert_eq!(lamps.len(), 3);
        assert!(lamps[0].trigger > 0.99 && lamps[1].trigger < 0.01);
        assert!(signals(Scene::ThreeLamps, 3.0).lamps[1].trigger > 0.99);
        assert_eq!(signals(Scene::Silent, 1.0), LiveSignals::default());
        let mut names: Vec<&str> = Scene::ALL.into_iter().map(Scene::name).collect();
        names.dedup();
        assert_eq!(names.len(), Scene::ALL.len());
    }
}
