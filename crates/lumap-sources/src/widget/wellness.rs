//! The Breath pacer: where in a breathing rhythm a moment is, and a petal sculpture that opens
//! as the breath comes in and closes as it goes out.
//!
//! [`breath_at`] is pure, so anything else that wants to breathe with the wall (a gamepad's
//! light bar, a rumble) can take the same `(phase, stage)` from it.

use super::draw::Ctx;
use crate::status::canvas::Ink;
use std::f32::consts::{PI, TAU};

/// A part of a breath.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    /// Breathing in.
    In,
    /// Holding, full.
    Hold,
    /// Breathing out.
    Out,
    /// Holding, empty.
    Rest,
}

impl Stage {
    /// What the wall says during it.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::In => "Breathe in",
            Self::Hold => "Hold",
            Self::Out => "Breathe out",
            Self::Rest => "Rest",
        }
    }
}

/// The stages of a rhythm and their seconds: `box` 4-4-4-4, `478` (in 4, hold 7, out 8) and
/// `coherent` (5.5 in, 5.5 out); anything else is box.
#[must_use]
pub fn pattern(mode: &str) -> &'static [(Stage, f64)] {
    match mode {
        "478" => &[(Stage::In, 4.0), (Stage::Hold, 7.0), (Stage::Out, 8.0)],
        "coherent" => &[(Stage::In, 5.5), (Stage::Out, 5.5)],
        _ => &[
            (Stage::In, 4.0),
            (Stage::Hold, 4.0),
            (Stage::Out, 4.0),
            (Stage::Rest, 4.0),
        ],
    }
}

/// Where a breath is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Breath {
    /// The stage.
    pub stage: Stage,
    /// Seconds left in it.
    pub left: f64,
    /// How far through the stage, 0 to 1.
    pub share: f32,
    /// How full the lungs are, 0 (empty) to 1 (full), eased.
    pub size: f32,
    /// How far through the whole breath, 0 to 1.
    pub phase: f32,
    /// Seconds one whole breath takes.
    pub cycle: f64,
}

impl Breath {
    /// A light level for anything breathing along (a light bar): dim when empty, full when
    /// full, never quite dark.
    #[must_use]
    pub fn glow(&self) -> f32 {
        0.15 + 0.85 * self.size
    }
}

/// Eases `0..1` in and out.
fn ease(s: f32) -> f32 {
    let s = s.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// The breath `t` seconds into the rhythm `mode` (see [`pattern`]).
#[must_use]
pub fn breath_at(mode: &str, t: f64) -> Breath {
    let stages = pattern(mode);
    let cycle: f64 = stages.iter().map(|(_, s)| s).sum();
    let t = if t.is_finite() { t } else { 0.0 };
    let pos = t.rem_euclid(cycle);
    let mut start = 0.0;
    for &(stage, secs) in stages {
        if pos < start + secs {
            let share = ((pos - start) / secs) as f32;
            let size = match stage {
                Stage::In => ease(share),
                Stage::Hold => 1.0,
                Stage::Out => 1.0 - ease(share),
                Stage::Rest => 0.0,
            };
            return Breath {
                stage,
                left: start + secs - pos,
                share,
                size,
                phase: (pos / cycle) as f32,
                cycle,
            };
        }
        start += secs;
    }
    Breath {
        stage: Stage::Rest,
        left: 0.0,
        share: 1.0,
        size: 0.0,
        phase: 0.0,
        cycle,
    }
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
    let (gx, gy, side) = c.graphic();
    let r = side * 0.46;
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
            c.canvas.line(w[0], w[1], 1.2 * s, edge);
        }
    }
    c.canvas
        .disc(gx, gy, r * 0.07 + 2.0, c.accent_ink(0.9).glow(0.4, 6.0));
    let (x, w) = c.column();
    let big = (c.b.body_h() * 0.22).clamp(12.0, 44.0);
    c.line(
        b.stage.words(),
        (x, c.y(0.2)),
        big,
        w,
        0.0,
        c.text_ink(0.95),
    );
    let secs = format!("{}", b.left.ceil().max(1.0) as u32);
    let mid = (c.b.body_h() * 0.18).clamp(10.0, 36.0);
    c.line(&secs, (x, c.y(0.45)), mid, w, 0.0, c.accent_ink(0.9));
    let small = (c.b.body_h() * 0.09).clamp(8.0, 16.0);
    let label = lumap_core::project::mode_label(mode);
    c.line(label, (x, c.y(0.62)), small, w, 0.0, c.soft_ink(0.8));
    let text = c.cfg.text.clone();
    let h = c.b.body[3] - c.y(0.72);
    c.block(&text, (x, c.y(0.72), w, h), (small, 8.0), c.soft_ink(0.85));
    // The breath as a line filling under the words.
    if c.look.fine {
        let y = c.b.body[3] - 2.0;
        c.canvas.line((x, y), (x + w, y), s, c.soft_ink(0.2));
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
        // A petal closes on its root.
        let p = petal(0.0, 0.0, 0.0, 10.0, 4.0);
        assert_eq!(p.len(), 16);
        assert!(p[0].0.abs() < 1e-6 && (p[8].0 - 10.0).abs() < 1e-5);
    }
}
