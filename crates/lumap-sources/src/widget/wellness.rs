//! The Breath pacer: where in a breathing rhythm a moment is, and a petal sculpture that opens
//! as the breath comes in and closes as it goes out.
//!
//! The rhythm itself is `lumap_core::haptics::breath`, the one breathing clock the room lamp's
//! *Paced breath* and the breath rumble read too, so wall, lamp and controller turn together.

use super::draw::Ctx;
use crate::status::canvas::Ink;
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

/// The pacer's still part: the ring round the petals, the rhythm's name, the note and the
/// line the breath fills.
pub(crate) fn breath_pacer_still(c: &mut Ctx<'_, '_>) {
    let (gx, gy, side) = c.graphic();
    let s = c.look.stroke;
    let col = c.column();
    let (x, w) = (col.x, col.w);
    let small = (col.h * 0.09).clamp(8.0, 16.0);
    let label = lumap_core::project::mode_label(c.cfg.mode_name());
    c.line(label, (x, col.y(0.62)), small, w, 0.0, c.soft_ink(0.8));
    let text = c.cfg.text.clone();
    let area = (x, col.y(0.72), w, col.h * 0.28);
    c.block(&text, area, (small, 8.0), c.soft_ink(0.85));
    if c.look.fine {
        c.canvas.ring(gx, gy, side * 0.46, s, c.soft_ink(0.16));
        let y = col.bottom() - 2.0;
        c.canvas.line((x, y), (x + w, y), s, c.soft_ink(0.2));
    }
}

/// Six petals breathing round a still centre, the stage's words and the seconds left.
pub(crate) fn breath_pacer(c: &mut Ctx<'_, '_>) {
    let mode = c.cfg.mode_name();
    let b = breath_at(mode, c.time.elapsed);
    let (gx, gy, side) = c.graphic();
    let r = side * 0.46;
    let s = c.look.stroke;
    let len = r * (0.32 + 0.68 * b.size);
    let turn = b.phase * TAU / 6.0;
    let fill = c.accent_ink(0.10 + 0.16 * b.size).glow(0.25, 6.0);
    let edge = c.accent_ink(0.55 + 0.35 * b.size);
    for k in 0..6 {
        let a = turn + k as f32 * TAU / 6.0;
        let pts = petal(gx, gy, a, len, len * 0.42);
        c.canvas.polygon(&pts, fill);
        for w in pts.windows(2) {
            c.canvas.line(w[0], w[1], 1.2 * s, edge);
        }
    }
    c.canvas
        .disc(gx, gy, r * 0.07 + 2.0, c.accent_ink(0.9).glow(0.4, 6.0));
    let col = c.column();
    let (x, w) = (col.x, col.w);
    let big = (col.h * 0.22).clamp(12.0, 44.0);
    c.line(
        b.stage.words(),
        (x, col.y(0.2)),
        big,
        w,
        0.0,
        c.text_ink(0.95),
    );
    let secs = format!("{}", b.left.ceil().max(1.0) as u32);
    let mid = (col.h * 0.18).clamp(10.0, 36.0);
    c.line(&secs, (x, col.y(0.45)), mid, w, 0.0, c.accent_ink(0.9));
    // The breath as a line filling under the words.
    if c.look.fine {
        let y = col.bottom() - 2.0;
        c.canvas.line(
            (x, y),
            (x + w * b.phase, y),
            2.0 * s,
            Ink::new(c.look.accent, 0.7),
        );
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
