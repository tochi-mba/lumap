//! The Breath pacer: where in a breathing rhythm a moment is, and a petal sculpture that opens
//! as the breath comes in and closes as it goes out.
//!
//! The rhythm itself is `lumap_core::haptics::breath`, the one breathing clock the room lamp's
//! *Paced breath* and the breath rumble read too, so wall, lamp and controller turn together.

use super::ctx::{Ctx, LEAST, MAIN, SECOND, SMALL};
use lumap_core::haptics::breath::paced_breath;
pub use lumap_core::haptics::breath::{Breath, BreathPace, BreathStage as Stage};
use std::f32::consts::{PI, TAU};

/// The stages of a rhythm and their seconds: `box` 4-4-4-4, `478` (in 4, hold 7, out 8) and
/// `coherent` (5.5 in, 5.5 out); anything else is box.
#[must_use]
pub fn pattern(mode: &str) -> &'static [(Stage, f64)] {
    BreathPace::from_mode(mode).stages()
}

/// The breath `t` seconds into the rhythm `mode` (see [`pattern`]).
#[must_use]
pub fn breath_at(mode: &str, t: f64) -> Breath {
    paced_breath(BreathPace::from_mode(mode), t)
}

/// A leaf from `(cx, cy)` out along `angle`, `len` long and `width` wide at its widest.
fn petal(cx: f32, cy: f32, angle: f32, len: f32, width: f32) -> Vec<(f32, f32)> {
    const STEPS: usize = 8;
    let (ux, uy) = (angle.cos(), angle.sin());
    let (nx, ny) = (-uy, ux);
    let side = |sign: f32, s: usize| {
        let k = s as f32 / STEPS as f32;
        let along = len * k;
        let half = width * 0.5 * (PI * k).sin() * sign;
        (cx + ux * along + nx * half, cy + uy * along + ny * half)
    };
    let mut pts: Vec<(f32, f32)> = (0..=STEPS).map(|s| side(1.0, s)).collect();
    pts.extend((1..STEPS).rev().map(|s| side(-1.0, s)));
    pts
}

/// Six petals breathing round a still centre, the stage's words and the seconds left.
pub(crate) fn breath_pacer(c: &mut Ctx<'_, '_>) {
    let mode = c.cfg.mode_name();
    let b = breath_at(mode, c.time.elapsed);
    let at = c.parts();
    let (gx, gy) = at.graphic.at(0.5, 0.5);
    let r = at.graphic.w * 0.48;
    let s = c.look.stroke;
    if c.look.fine {
        c.canvas.ring(gx, gy, r, s, c.soft_ink(0.16));
    }
    let len = r * (0.32 + 0.68 * b.size);
    let turn = b.phase * TAU / 6.0;
    let fill = c.accent_ink(0.10 + 0.16 * b.size).glow(0.25, 6.0);
    let edge = c.accent_ink(0.55 + 0.35 * b.size);
    for k in 0..6 {
        let a = turn + k as f32 * TAU / 6.0;
        let pts = petal(gx, gy, a, len, len * 0.42);
        c.canvas.polygon(&pts, fill);
        for w in pts.windows(2) {
            c.canvas.line(w[0], w[1], 1.8 * s, edge);
        }
    }
    c.canvas
        .disc(gx, gy, r * 0.07 + 2.0, c.accent_ink(0.9).glow(0.4, 6.0));
    let ink = c.text_ink(0.96);
    let words = b.stage.words();
    c.words("stage", words, at.main, (MAIN * 0.72, LEAST), at.align, ink);
    let text = c.cfg.text.trim().to_string();
    let share = if text.is_empty() { 1.0 } else { 0.5 };
    let (top, under) = at.second.split_down(share, 2.0);
    let secs = format!("{}", b.left.ceil().max(1.0) as u32);
    let ink = c.accent_ink(0.95);
    c.value("left", &secs, top, SECOND * 1.8, at.align, ink);
    if !text.is_empty() {
        let ink = c.soft_ink(0.95);
        c.words("text", &text, under, (SMALL, LEAST), at.align, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_breathing_goes_in_hold_out_rest_every_sixteen_seconds() {
        let b = breath_at("box", 2.0);
        assert_eq!(b.stage, Stage::In);
        assert!((b.share - 0.5).abs() < 1e-6 && (b.size - 0.5).abs() < 1e-6);
        assert!((b.left - 2.0).abs() < 1e-9 && (b.cycle - 16.0).abs() < 1e-9);
        assert_eq!(breath_at("box", 5.0).stage, Stage::Hold);
        assert!((breath_at("box", 5.0).size - 1.0).abs() < 1e-6);
        let out = breath_at("box", 9.0);
        assert_eq!(out.stage, Stage::Out);
        assert!(out.size > 0.8 && out.size < 1.0, "{}", out.size);
        assert_eq!(breath_at("box", 13.0).stage, Stage::Rest);
        assert!(breath_at("box", 13.0).size.abs() < 1e-6);
        // It repeats, and an unknown rhythm is box.
        assert_eq!(breath_at("box", 18.0), breath_at("box", 2.0));
        assert_eq!(breath_at("nonsense", 2.0), breath_at("box", 2.0));
        assert!((breath_at("box", 4.0).phase - 0.25).abs() < 1e-6);
    }

    #[test]
    fn four_seven_eight_and_coherent_breathing_keep_their_counts() {
        let b = breath_at("478", 10.0);
        assert_eq!(b.stage, Stage::Hold);
        assert!((b.left - 1.0).abs() < 1e-9 && (b.cycle - 19.0).abs() < 1e-9);
        assert_eq!(breath_at("478", 12.0).stage, Stage::Out);
        let c = breath_at("coherent", 8.25);
        assert_eq!(c.stage, Stage::Out);
        assert!((c.share - 0.5).abs() < 1e-6 && (c.size - 0.5).abs() < 1e-6);
        assert!((c.glow() - 0.575).abs() < 1e-6);
        assert_eq!(breath_at("coherent", f64::NAN).stage, Stage::In);
        assert_eq!(Stage::Rest.words(), "Rest");
        assert_eq!(pattern("coherent").len(), 2);
        // A petal closes on its root.
        let p = petal(0.0, 0.0, 0.0, 10.0, 4.0);
        assert_eq!(p.len(), 16);
        assert!(p[0].0.abs() < 1e-6 && (p[8].0 - 10.0).abs() < 1e-5);
    }
}
