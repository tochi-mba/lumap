//! The room effects to play with (Bouncing light, Marble run, Shadow fill, Shadow monsters)
//! on a room source's render thread: each keeps its simulation, made once per scan, and is
//! fed the people's shadows, the lamps and the sound every frame.
//!
//! What a ball knocks, or a lamp's own trigger sets off, is felt in that lamp
//! ([`super::light_fx::take_strikes`]).

use super::light_fx::{fields_of, strike, Frame};
use super::Inputs;
use lumap_core::project::RoomEffect;
use lumap_vision::room_fields::RoomFields;
use lumap_vision::room_fx::{Bounce, MarbleRun};
use lumap_vision::shadowplay::{
    forbid_shadow_margin, keep_out_of_shadow, MaskDropGuard, ShadowPlay,
};
use lumap_vision::{Gray, Rgba};
use std::sync::Arc;

/// Safety margin around a person's shadow, roughly 3 cm on a typical 2 m tall wall projection.
const SHADOW_MARGIN_CM: f32 = 3.0;
const TYPICAL_WALL_HEIGHT_CM: f32 = 200.0;

fn shadow_margin_px(height: u32) -> u32 {
    let px = (height as f32 * SHADOW_MARGIN_CM / TYPICAL_WALL_HEIGHT_CM).round();
    if px.is_finite() {
        (px as u32).clamp(3, 24)
    } else {
        3
    }
}

/// Shadow effect state together with D1 safety buffers that hold masks across brief camera drops
/// and strip effect light inside the dilated shadow margin.
struct ShadowState {
    play: Box<ShadowPlay>,
    guard: MaskDropGuard,
    forbidden: Gray,
    margin_px: u32,
}

impl ShadowState {
    fn new(size: (u32, u32)) -> Self {
        Self {
            play: Box::new(ShadowPlay::new(size.0, size.1).pooled()),
            guard: MaskDropGuard::new(size.0, size.1),
            forbidden: Gray::new(size.0, size.1),
            margin_px: shadow_margin_px(size.1),
        }
    }

    fn render(
        &mut self,
        monsters: bool,
        out: &mut Rgba,
        shadow: &Gray,
        backdrop: Option<&Gray>,
        drive: &lumap_vision::room_fx::LightDrive<'_>,
        real_dt: f32,
    ) -> u32 {
        // Hold in real seconds so playback speed never weakens the 3 Hz dropout guard.
        let safe = self.guard.update(shadow, real_dt);
        forbid_shadow_margin(safe, self.margin_px, &mut self.forbidden);
        if monsters {
            self.play.monsters(out, safe, backdrop, drive);
        } else {
            self.play.fill(out, safe, backdrop, drive);
        }
        keep_out_of_shadow(out, &self.forbidden, backdrop);
        self.play.take_strikes()
    }
}

/// One of the simulations.
enum Sim {
    Bounce(Box<Bounce>),
    Marbles(Box<MarbleRun>),
    Fill(ShadowState),
    Monsters(ShadowState),
}

/// A running one of these effects.
pub(super) struct Play {
    effect: RoomEffect,
    fields: Arc<RoomFields>,
    /// The effect's own time in seconds, real time scaled by its speed.
    clock: f64,
    sim: Sim,
}

/// Whether `effect` is one of those drawn here.
pub(super) fn owns(effect: RoomEffect) -> bool {
    matches!(
        effect,
        RoomEffect::Bounce
            | RoomEffect::MarbleRun
            | RoomEffect::ShadowFill
            | RoomEffect::ShadowMonsters
    )
}

impl Play {
    fn new(effect: RoomEffect, inputs: &Inputs, solids: Option<&Gray>, size: (u32, u32)) -> Self {
        let fields = fields_of(inputs, size);
        let sim = match effect {
            RoomEffect::Bounce => Sim::Bounce(Box::new(Bounce::new(&fields, solids, 11))),
            RoomEffect::MarbleRun => Sim::Marbles(Box::new(MarbleRun::new(&fields, solids, 11))),
            RoomEffect::ShadowFill => Sim::Fill(ShadowState::new(size)),
            _ => Sim::Monsters(ShadowState::new(size)),
        };
        Self {
            effect,
            fields,
            clock: 0.0,
            sim,
        }
    }
}

/// Moves the effect `frame` asks for on and draws it into `out` at `size`, against `solids`
/// (the edges the scan vouches for). A change of effect starts it afresh.
pub(super) fn render(
    slot: &mut Option<Play>,
    out: &mut Rgba,
    inputs: &Inputs,
    frame: &Frame<'_>,
    solids: Option<&Gray>,
    size: (u32, u32),
) {
    if slot.as_ref().is_none_or(|p| p.effect != frame.effect) {
        *slot = Some(Play::new(frame.effect, inputs, solids, size));
    }
    let Some(play) = slot.as_mut() else {
        return;
    };
    let drive = frame.drive(inputs, size, &mut play.clock);
    let backdrop = inputs.backdrop.as_deref();
    let real_dt = if frame.dt.is_finite() {
        frame.dt.max(0.0) as f32
    } else {
        0.0
    };
    let struck = match &mut play.sim {
        Sim::Bounce(s) => {
            s.render(out, &play.fields, &drive);
            s.take_strikes()
        }
        Sim::Marbles(s) => {
            s.render(out, &play.fields, &drive);
            s.take_strikes()
        }
        Sim::Fill(s) => s.render(false, out, frame.shadow, backdrop, &drive, real_dt),
        Sim::Monsters(s) => s.render(true, out, frame.shadow, backdrop, &drive, real_dt),
    };
    strike(struck);
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::RoomTuning;
    use lumap_vision::shadowplay::{pool, MASK_DROP_HOLD_SECS};

    const DT: f64 = 1.0 / 30.0;

    fn luma(px: [u8; 4]) -> f64 {
        let a = f64::from(px[3]) / 255.0;
        (0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2])) * a
    }

    fn test_frame<'a>(effect: RoomEffect, tuning: &'a RoomTuning, shadow: &'a Gray) -> Frame<'a> {
        Frame {
            effect,
            color: [1.0, 0.5, 0.2, 1.0],
            speed: 1.0,
            text: "",
            tuning,
            shadow,
            dt: DT,
        }
    }

    fn assert_forbidden_not_brighter(
        out: &Rgba,
        forbidden: &Gray,
        expected_pool: Option<&Rgba>,
        label: &str,
    ) {
        let (w, h) = (out.width, out.height);
        for y in 0..h {
            for x in 0..w {
                if forbidden.get(x, y) == 0 {
                    continue;
                }
                let px = out.get(x, y);
                if let Some(base) = expected_pool {
                    let is = luma(px);
                    let allowed = luma(base.get(x, y)) + 0.5;
                    assert!(
                        is <= allowed,
                        "{label} pixel ({x}, {y}) brighter than backlight: {is} > {allowed} ({px:?})"
                    );
                } else {
                    assert_eq!(
                        px,
                        [0, 0, 0, 0],
                        "{label} pixel ({x}, {y}) lit with no backdrop"
                    );
                }
            }
        }
    }

    #[test]
    fn shadow_fill_and_monsters_stay_dark_inside_dilated_margin() {
        let size = (120u32, 80u32);
        let tuning = RoomTuning::default();
        let mask = Gray::from_fn(size.0, size.1, |x, y| {
            if (40..76).contains(&x) && (18..68).contains(&y) {
                255
            } else {
                0
            }
        });
        let mut forbidden = Gray::new(size.0, size.1);
        forbid_shadow_margin(&mask, shadow_margin_px(size.1), &mut forbidden);

        let full_bg = Gray::new(size.0, size.1);
        let small_bg = Gray::new(16, 9);
        let mut expected_pool = Rgba::default();
        pool(&mut expected_pool, &full_bg);

        for effect in [RoomEffect::ShadowFill, RoomEffect::ShadowMonsters] {
            for (name, bg) in [
                ("none", None),
                ("full", Some(Arc::new(full_bg.clone()))),
                ("downscaled", Some(Arc::new(small_bg.clone()))),
            ] {
                let inputs = Inputs {
                    backdrop: bg.clone(),
                    ..Inputs::default()
                };
                let mut slot = None;
                let mut out = Rgba::default();
                let frame = test_frame(effect, &tuning, &mask);
                for age in 0..30u32 {
                    render(&mut slot, &mut out, &inputs, &frame, None, size);
                    let expected = bg.as_ref().map(|_| &expected_pool);
                    let label = format!("{effect:?} bg={name} age={age}");
                    assert_forbidden_not_brighter(&out, &forbidden, expected, &label);
                }
            }
        }
    }

    #[test]
    fn sudden_mask_drop_holds_dilated_margin_dark_in_room_play() {
        let size = (120u32, 80u32);
        let tuning = RoomTuning::default();
        let bg = Gray::new(size.0, size.1);
        let mut expected_pool = Rgba::default();
        pool(&mut expected_pool, &bg);
        let inputs = Inputs {
            backdrop: Some(Arc::new(bg)),
            ..Inputs::default()
        };
        let person = Gray::from_fn(size.0, size.1, |x, y| {
            if (38..74).contains(&x) && (16..66).contains(&y) {
                255
            } else {
                0
            }
        });
        let empty = Gray::new(size.0, size.1);
        let mut forbidden = Gray::new(size.0, size.1);
        forbid_shadow_margin(&person, shadow_margin_px(size.1), &mut forbidden);

        for effect in [RoomEffect::ShadowFill, RoomEffect::ShadowMonsters] {
            let mut slot = None;
            let mut out = Rgba::default();
            // Establish the shadow mask for 10 frames.
            for _ in 0..10 {
                let frame = test_frame(effect, &tuning, &person);
                render(&mut slot, &mut out, &inputs, &frame, None, size);
            }
            // Suddenly drop the mask for 9 frames (0.3 s < MASK_DROP_HOLD_SECS).
            for drop_i in 0..9u32 {
                let frame = test_frame(effect, &tuning, &empty);
                render(&mut slot, &mut out, &inputs, &frame, None, size);
                let label = format!("{effect:?} drop={drop_i}");
                assert_forbidden_not_brighter(&out, &forbidden, Some(&expected_pool), &label);
            }
            // Keep dropping past MASK_DROP_HOLD_SECS and verify the guard clears cleanly.
            let frames_to_clear = (MASK_DROP_HOLD_SECS / DT as f32).ceil() as u32 + 2;
            for _ in 0..frames_to_clear {
                let frame = test_frame(effect, &tuning, &empty);
                render(&mut slot, &mut out, &inputs, &frame, None, size);
            }
            let active = match slot.as_ref().map(|p| &p.sim) {
                Some(Sim::Fill(s) | Sim::Monsters(s)) => s.guard.is_active(),
                _ => panic!("expected shadow state"),
            };
            assert!(
                !active,
                "{effect:?} guard must clear after sustained absence"
            );
        }
    }

    #[test]
    fn speed_zero_still_holds_and_releases_mask_in_real_time() {
        let size = (64u32, 48u32);
        let tuning = RoomTuning::default();
        let bg = Gray::new(size.0, size.1);
        let mut expected_pool = Rgba::default();
        pool(&mut expected_pool, &bg);
        let inputs = Inputs {
            backdrop: Some(Arc::new(bg)),
            ..Inputs::default()
        };
        let person = Gray::from_fn(size.0, size.1, |x, y| {
            if (20..40).contains(&x) && (10..38).contains(&y) {
                255
            } else {
                0
            }
        });
        let empty = Gray::new(size.0, size.1);
        let mut forbidden = Gray::new(size.0, size.1);
        forbid_shadow_margin(&person, shadow_margin_px(size.1), &mut forbidden);

        let mut slot = None;
        let mut out = Rgba::default();
        let seen = Frame {
            speed: 0.0,
            ..test_frame(RoomEffect::ShadowFill, &tuning, &person)
        };
        let gone = Frame {
            speed: 0.0,
            ..test_frame(RoomEffect::ShadowFill, &tuning, &empty)
        };
        render(&mut slot, &mut out, &inputs, &seen, None, size);
        for _ in 0..8 {
            render(&mut slot, &mut out, &inputs, &gone, None, size);
            assert_forbidden_not_brighter(&out, &forbidden, Some(&expected_pool), "paused hold");
        }
        let frames_to_clear = (MASK_DROP_HOLD_SECS / DT as f32).ceil() as u32 + 2;
        for _ in 0..frames_to_clear {
            render(&mut slot, &mut out, &inputs, &gone, None, size);
        }
        let active = match slot.as_ref().map(|p| &p.sim) {
            Some(Sim::Fill(s)) => s.guard.is_active(),
            _ => panic!("expected shadow fill state"),
        };
        assert!(!active, "paused guard still clears on real time");
    }

    #[test]
    fn play_effects_clamp_negative_and_nan_speed_never_running_backwards() {
        let size = (64u32, 48u32);
        let tuning = RoomTuning::default();
        let inputs = Inputs::default();
        let empty = Gray::new(size.0, size.1);
        for effect in [
            RoomEffect::Bounce,
            RoomEffect::MarbleRun,
            RoomEffect::ShadowFill,
            RoomEffect::ShadowMonsters,
        ] {
            let mut slot = None;
            let mut out = Rgba::default();
            for bad_speed in [-1.0_f32, 0.0, f32::NAN] {
                let frame = Frame {
                    speed: bad_speed,
                    ..test_frame(effect, &tuning, &empty)
                };
                render(&mut slot, &mut out, &inputs, &frame, None, size);
                let clock = slot.as_ref().map_or(-1.0, |p| p.clock);
                assert!(
                    clock.is_finite() && clock >= 0.0,
                    "{effect:?} speed={bad_speed}: clock={clock}"
                );
            }
        }
    }
}
