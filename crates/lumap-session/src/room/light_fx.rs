//! The light and relief room effects (Relief contours, Tesla arcs, Kintsugi, Shadow portals)
//! and the living patterns (Wind Tunnel): what a room source keeps of them between frames, and
//! one frame of each.
//!
//! Each reads its scan's [`RoomFields`] (worked out once per scan by [`fields_for`] and held
//! here; the render thread's state is rebuilt when the scan changes, so they are too), the
//! source's [`RoomTuning`] and what is happening in the room ([`super::LiveSignals`]). With
//! no scan they draw from empty fields: contours over a dome, arcs round a ring, a wind with
//! nothing in its way, and nothing for the effects that need the scan's seams or shadows.

use super::fields::fields_for;
use super::Inputs;
use lumap_core::haptics::RumblePulse;
use lumap_core::project::{RoomEffect, RoomTuning};
use lumap_vision::room_fields::{Field, Layers, RoomFields};
use lumap_vision::room_fx::fx_kit::sure_only;
use lumap_vision::room_fx::{
    Kintsugi, LightDrive as Drive, RoomArcs, ShadowPortals, Topography, WindTunnel,
};
use lumap_vision::{Gray, Rgba};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// The lamps bolts struck since the app last asked, a bit each: what their rumble answers to.
static STRIKES: AtomicU32 = AtomicU32::new(0);

/// The tap a lamp feels when a Tesla arc strikes it: short and light, on the high motor.
pub const ARC_TAP: RumblePulse = RumblePulse {
    left: 0.0,
    right: 0.4,
    duration_ms: 45,
    rate_hz: 0.0,
};

/// The lamps a Tesla arc has struck since this was last asked: bit `n` is the lamp numbered
/// `n + 1`. The app taps each (it honours blackout and the show's vibration).
pub fn take_strikes() -> u32 {
    STRIKES.swap(0, Ordering::Relaxed)
}

/// The Wind Tunnels that are drawn for the wall: each one's number, the projector it is for,
/// and when it was last drawn. Each draws on a thread of its own, and a wall may have several.
static BLOWING: Mutex<Vec<(u64, String, Instant)>> = Mutex::new(Vec::new());
/// The number the next Wind Tunnel gets.
static NEXT_WIND: AtomicU64 = AtomicU64::new(0);
/// One not drawn for this long is off the wall.
const OFF_THE_WALL: Duration = Duration::from_millis(500);

/// A Wind Tunnel and the number it goes by in [`BLOWING`], which it leaves when it is dropped.
struct Wind {
    tunnel: WindTunnel,
    number: u64,
}

impl Wind {
    fn new(fields: &RoomFields) -> Self {
        Self {
            tunnel: WindTunnel::new(fields, 31),
            number: NEXT_WIND.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Its even share of the light of all that are drawn for `projector` at `now`: together
    /// they are no brighter, and change no faster, than one that keeps the flash limit.
    fn share(&self, projector: &str, now: Instant) -> f32 {
        let mut all = BLOWING.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|(n, _, at)| {
            *n != self.number && now.saturating_duration_since(*at) < OFF_THE_WALL
        });
        all.push((self.number, projector.to_string(), now));
        1.0 / all.iter().filter(|(_, p, _)| p == projector).count() as f32
    }
}

impl Drop for Wind {
    fn drop(&mut self) {
        let mut all = BLOWING.lock().unwrap_or_else(PoisonError::into_inner);
        all.retain(|(n, _, _)| *n != self.number);
    }
}

/// Whether `effect` is one of the light and relief effects drawn here.
pub(super) fn draws(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Topography
            | RoomEffect::RoomArcs
            | RoomEffect::Kintsugi
            | RoomEffect::ShadowPortals
            | RoomEffect::WindTunnel
    )
}

/// What a room source keeps of the light and relief effects between frames.
#[derive(Default)]
pub(super) struct LightFx {
    fields: Option<Arc<RoomFields>>,
    /// The effect's own time in seconds, real time scaled by its speed.
    clock: f64,
    topography: Option<Topography>,
    arcs: Option<RoomArcs>,
    kintsugi: Option<Kintsugi>,
    portals: Option<ShadowPortals>,
    wind: Option<Wind>,
}

/// Fields with nothing in them, for a source with no scan yet.
fn empty_fields(size: (u32, u32)) -> RoomFields {
    let (w, h) = size;
    RoomFields::compute(&Layers {
        size,
        edges: &Gray::new(w, h),
        off_wall: &Field::new(w, h),
        steps: &Gray::new(w, h),
        unreached: &Gray::new(w, h),
        features: &[],
        photo: &Rgba::default(),
        blur: None,
        projector_per_px: 1.0,
        reach: None,
    })
}

/// What one frame of a light or relief effect sees.
pub(super) struct Frame<'a> {
    pub(super) effect: RoomEffect,
    pub(super) color: [f32; 4],
    pub(super) speed: f32,
    pub(super) tuning: &'a RoomTuning,
    /// People's shadows at the source size (empty when nobody watches for them).
    pub(super) shadow: &'a Gray,
    /// Real seconds since the last frame.
    pub(super) dt: f64,
}

/// Draws one frame of a light or relief effect into `out`, at `size`.
pub(super) fn render(
    fx: &mut LightFx,
    out: &mut Rgba,
    inputs: &Inputs,
    frame: &Frame<'_>,
    size: (u32, u32),
) {
    let fields = Arc::clone(fx.fields.get_or_insert_with(|| match &inputs.scan {
        Some(scan) => sure_only(&fields_for(scan, size), &scan.features),
        None => Arc::new(empty_fields(size)),
    }));
    let pace = if frame.speed.is_finite() {
        f64::from(frame.speed.max(0.0))
    } else {
        0.0
    };
    let dt = frame.dt.max(0.0) * pace;
    fx.clock += dt;
    let signals = &inputs.signals;
    let tuning = frame.tuning.sane();
    let drive = Drive {
        color: frame.color,
        intensity: tuning.intensity,
        audio: signals.audio_drive(tuning.audio_react),
        raw_beat: signals.raw_beat(tuning.audio_react),
        respect_clutter: tuning.respect_clutter,
        lamps: signals.lamps_px(size),
        trigger: signals.trigger_pulse,
        people: tuning.camera_react.then_some(frame.shadow),
        t: fx.clock,
        dt,
    };
    match frame.effect {
        RoomEffect::Topography => fx
            .topography
            .get_or_insert_with(|| Topography::new(&fields))
            .render(out, &fields, &drive),
        RoomEffect::RoomArcs => {
            let arcs = fx.arcs.get_or_insert_with(|| RoomArcs::new(&fields, 17));
            arcs.render(out, &fields, &drive);
            STRIKES.fetch_or(arcs.take_strikes(), Ordering::Relaxed);
        }
        RoomEffect::Kintsugi => fx
            .kintsugi
            .get_or_insert_with(|| Kintsugi::new(&fields, 23))
            .render(out, &fields, &drive),
        RoomEffect::ShadowPortals => fx
            .portals
            .get_or_insert_with(|| ShadowPortals::new(&fields, 29))
            .render(out, &fields, &drive),
        RoomEffect::WindTunnel => {
            let wind = fx.wind.get_or_insert_with(|| Wind::new(&fields));
            // A frame drawn for a file or a test is on no wall, and shares with nobody.
            if let Some(now) = signals.at {
                let projector = inputs.scan.as_ref().map_or("", |s| s.projector.as_str());
                let share = wind.share(projector, now);
                wind.tunnel.set_share(share);
            }
            // How fast its light may change goes by real time, whatever its speed.
            wind.tunnel.render(out, &fields, &drive, frame.dt);
        }
        _ => {}
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render as render_room, State};
    use super::*;
    use crate::room::LiveSignals;
    use lumap_core::project::SourceKind;
    use lumap_sources::Frame as Picture;
    use lumap_vision::room_fx::Lamp;

    fn kind(effect: RoomEffect, tuning: RoomTuning) -> SourceKind {
        SourceKind::Room {
            projector: "left".into(),
            effect,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning,
        }
    }

    fn lit(frame: &Picture) -> usize {
        frame.rgba.chunks_exact(4).filter(|p| p[3] > 0).count()
    }

    /// The leaning scan with an edge along the middle of its picture and a cast shadow.
    fn scan() -> Arc<crate::scan::ScanData> {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        for x in 30..290 {
            edges.set(x, 90, 255);
        }
        scan.edges = edges;
        Arc::new(scan)
    }

    #[test]
    fn each_light_effect_draws_from_the_scan_at_the_source_size() {
        let inputs = Inputs {
            scan: Some(scan()),
            ..Inputs::default()
        };
        for effect in [
            RoomEffect::Topography,
            RoomEffect::RoomArcs,
            RoomEffect::Kintsugi,
            RoomEffect::ShadowPortals,
            RoomEffect::WindTunnel,
        ] {
            assert!(draws(effect));
            let mut state = State::default();
            let k = kind(effect, RoomTuning::default());
            let mut drew = 0;
            for i in 0..30 {
                let t = f64::from(i) / 30.0;
                let frame = render_room(&k, &inputs, &mut state, 1.0 / 30.0, t, 0);
                // A third of the 320 by 180 projector.
                assert_eq!((frame.width, frame.height), (106, 60), "{effect:?}");
                assert_eq!(frame.rgba.len(), 106 * 60 * 4);
                // What it does not light is true black.
                assert!(frame
                    .rgba
                    .chunks_exact(4)
                    .all(|p| p[3] > 0 || p == [0, 0, 0, 0]));
                drew = drew.max(lit(&frame));
            }
            assert!(drew > 0, "{effect:?} draws on the scan's edge");
            let fields = state.light.fields.as_ref().unwrap();
            assert_eq!((fields.width, fields.height), (106, 60));
        }
        assert!(!draws(RoomEffect::Snow));
    }

    #[test]
    fn with_no_scan_contours_and_arcs_still_draw_and_the_rest_wait_for_one() {
        let inputs = Inputs::default();
        for (effect, drawn) in [
            (RoomEffect::Topography, true),
            (RoomEffect::RoomArcs, true),
            (RoomEffect::Kintsugi, false),
            (RoomEffect::ShadowPortals, false),
        ] {
            let mut state = State::default();
            let k = kind(effect, RoomTuning::default());
            let mut drew = 0;
            for _ in 0..4 {
                let frame = render_room(&k, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
                assert_eq!((frame.width, frame.height), (640, 360));
                drew = drew.max(lit(&frame));
            }
            assert_eq!(drew > 0, drawn, "{effect:?}");
        }
    }

    #[test]
    fn the_wind_blows_with_no_scan_and_never_flashes_at_any_speed_on_any_beat() {
        // Four times the speed, a beat every fifth of a second and somebody who is there every
        // other frame, through the same door the show uses.
        let loud = RoomTuning {
            intensity: 1.0,
            audio_react: 1.0,
            camera_react: true,
            ..RoomTuning::default()
        };
        let mut k = kind(RoomEffect::WindTunnel, loud);
        if let SourceKind::Room { speed, .. } = &mut k {
            *speed = 4.0;
        }
        for scan in [None, Some(scan())] {
            let mut state = State::default();
            let mut last: Vec<f32> = Vec::new();
            let mut top = 0.0f32;
            for i in 0..150u32 {
                let inputs = Inputs {
                    scan: scan.clone(),
                    sim_pointer: (i % 2 == 0).then_some(([0.5, 0.5], false)),
                    signals: LiveSignals {
                        beat_pulse: if i % 6 == 0 { 1.0 } else { 0.0 },
                        bar_energy: 1.0,
                        ..LiveSignals::default()
                    },
                    ..Inputs::default()
                };
                let t = f64::from(i) / 30.0;
                let frame = render_room(&k, &inputs, &mut state, 1.0 / 30.0, t, 0);
                // What reaches the wall is the colour times the alpha.
                let light: Vec<f32> = frame
                    .rgba
                    .chunks_exact(4)
                    .map(|p| f32::from(p[0].max(p[1]).max(p[2])) * f32::from(p[3]) / 255.0)
                    .collect();
                // 0.18 of full light a second is 1.53 of 255 a frame, and 8 bits round twice.
                for (now, was) in light.iter().zip(&last) {
                    assert!((now - was).abs() <= 1.53 + 2.0, "{was} to {now}");
                }
                top = light.iter().copied().fold(top, f32::max);
                last = light;
            }
            assert!(top > 10.0, "it drew: {top}");
            assert!(top <= 0.66 * 255.0 + 1.0, "far from white: {top}");
        }
    }

    #[test]
    fn two_wind_tunnels_on_one_wall_are_together_no_brighter_and_no_faster_than_one() {
        // A projector no other test draws for, and far from the clock their threads go by.
        let mut inputs = Inputs {
            scan: Some(Arc::new(crate::scan::leaning_scan("two winds"))),
            ..Inputs::default()
        };
        let tuning = RoomTuning {
            intensity: 1.0,
            ..RoomTuning::default()
        };
        let k = kind(RoomEffect::WindTunnel, tuning);
        let start = Instant::now() + Duration::from_secs(7200);
        let mut states = [State::default(), State::default()];
        let mut alone = State::default();
        let mut last: Vec<f32> = Vec::new();
        let mut top = 0.0f32;
        for i in 0..150u32 {
            let t = f64::from(i) / 30.0;
            // The same smoke from one that shares with nobody.
            inputs.signals.at = None;
            let one = render_room(&k, &inputs, &mut alone, 1.0 / 30.0, t, 0);
            inputs.signals.at = Some(start + Duration::from_secs_f64(t));
            // The most two layers can give: their light added up.
            let mut sum = vec![0.0f32; 106 * 60];
            for state in &mut states {
                let frame = render_room(&k, &inputs, state, 1.0 / 30.0, t, 0);
                for (s, p) in sum.iter_mut().zip(frame.rgba.chunks_exact(4)) {
                    *s += f32::from(p[0].max(p[1]).max(p[2])) * f32::from(p[3]) / 255.0;
                }
            }
            // Each of the two is rounded to 8 bits twice.
            for (now, was) in sum.iter().zip(&last) {
                assert!((now - was).abs() <= 1.53 + 4.0, "{was} to {now} at {i}");
            }
            // Those roundings and its own come to 3, and light too faint to draw to 1.
            for (two, p) in sum.iter().zip(one.rgba.chunks_exact(4)) {
                let one = f32::from(p[0].max(p[1]).max(p[2])) * f32::from(p[3]) / 255.0;
                assert!(*two <= one + 4.0, "{two} for {one} at {i}");
            }
            top = sum.iter().copied().fold(top, f32::max);
            last = sum;
        }
        assert!(top > 10.0 && top <= 0.66 * 255.0 + 2.0, "{top}");
        // One that is gone, or not drawn for half a second, leaves the other all of it.
        let at = |ms: u64| start + Duration::from_secs(60) + Duration::from_millis(ms);
        let fields = empty_fields((16, 16));
        let (one, two) = (Wind::new(&fields), Wind::new(&fields));
        assert!((one.share("a wall", at(0)) - 1.0).abs() < 1e-6);
        assert!((two.share("a wall", at(0)) - 0.5).abs() < 1e-6);
        assert!((one.share("a wall", at(400)) - 0.5).abs() < 1e-6);
        assert!((one.share("a wall", at(600)) - 1.0).abs() < 1e-6);
        assert!((two.share("another", at(600)) - 1.0).abs() < 1e-6);
        assert!((two.share("a wall", at(700)) - 0.5).abs() < 1e-6);
        drop(one);
        assert!((two.share("a wall", at(700)) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_camera_joins_in_only_when_the_show_asks() {
        let inputs = Inputs {
            sim_pointer: Some(([0.5, 0.5], false)),
            ..Inputs::default()
        };
        let off = kind(RoomEffect::Kintsugi, RoomTuning::default());
        let mask = super::super::shadow_mask(&inputs, &off, (120, 80));
        assert_eq!(mask.get(60, 40), 0, "no camera unless asked");
        let asked = RoomTuning {
            camera_react: true,
            ..RoomTuning::default()
        };
        let on = kind(RoomEffect::Kintsugi, asked);
        let mask = super::super::shadow_mask(&inputs, &on, (120, 80));
        assert!(mask.get(60, 40) > 0, "the Simulated Wall's shadow joins in");
    }

    #[test]
    fn an_arc_on_a_lamp_asks_for_its_tap_and_a_paused_effect_holds_still() {
        let _ = take_strikes();
        let inputs = Inputs {
            scan: Some(scan()),
            signals: LiveSignals {
                lamps: [
                    Lamp {
                        number: 1,
                        pos: [0.5, 0.5],
                        ..Lamp::default()
                    },
                    Lamp {
                        number: 4,
                        pos: [0.2, 0.5],
                        ..Lamp::default()
                    },
                ]
                .into_iter()
                .collect(),
                ..LiveSignals::default()
            },
            ..Inputs::default()
        };
        let tuning = RoomTuning {
            intensity: 1.0,
            ..RoomTuning::default()
        };
        let k = kind(RoomEffect::RoomArcs, tuning);
        let mut state = State::default();
        let mut struck = 0;
        for _ in 0..180 {
            render_room(&k, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
            struck |= take_strikes();
        }
        assert_eq!(struck, 0b1_0010, "a bolt struck each lamp");
        assert_eq!(take_strikes(), 0, "taken");
        assert!(!ARC_TAP.is_stop());
        // At speed 0 the contours' clock stands still.
        let still = SourceKind::Room {
            projector: "left".into(),
            effect: RoomEffect::Topography,
            color: [1.0; 4],
            speed: 0.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        };
        let mut state = State::default();
        let a = render_room(&still, &inputs, &mut state, 1.0 / 30.0, 0.0, 0);
        let b = render_room(&still, &inputs, &mut state, 1.0, 1.0, 0);
        assert_eq!(a.rgba, b.rgba);
    }
}
