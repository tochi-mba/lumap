//! *The door is a loudspeaker*: a stack of speakers on black, their cones pushing in and out
//! with the bass. The shape of the place picks the cabinet: a big cone under two small ones on
//! a door, two side by side on a wide front, one on a square.
//!
//! A cone moves by its shading alone. It is lit from the upper left, so at rest the far wall of
//! its bowl is lit and the near wall is not; pushed out the bowl flattens, the dome in its
//! middle grows and rounds, and the ridges of the paper crowd towards the edge. The light only
//! moves about in the cone: its mean stays the same.
//!
//! Why no thump is a flash: a cone's brightness never leaves [`MID`] by more than [`DEPTH`],
//! and a ribbon is dimmer than a tenth of full light. No single place can change by a tenth of
//! full light, which is the least that counts as a flash, however fast the beats come. The
//! brighter rings and screws hold still, and the lamp breathes once in [`BREATH`] seconds.
//! Nor does a thump jump: a beat lands all at once in the pulse, and [`swell`] eases it.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};

/// The brightness of a cone, and the most its shading adds or takes away.
const MID: f64 = 0.345;
const DEPTH: f64 = 0.085;

/// The colours of the paper, and of the dome, the ring and the screws.
const GREY: [f64; 3] = [1.0, 0.93, 0.84];
const COPPER: [f64; 3] = [1.25, 0.8, 0.5];
/// The ribbons: under a tenth of full light, so one swinging past a place is no flash.
const RIBBON: [f64; 3] = [0.5, 0.27, 0.14];
const LAMP: [f64; 3] = [1.0, 0.62, 0.22];

/// Where things are in a speaker, from its middle, as shares of its size: the dome's edge at
/// rest and how much further it is pushed right out, the paper's edge, the rubber's, the
/// ring's, and as far as the table of [`profile`] goes.
const DOME: f64 = 0.28;
const DOME_GROWS: f64 = 0.1;
const PAPER: f64 = 0.86;
const RUBBER: f64 = 0.97;
const RING: f64 = 1.06;
const REACH: f64 = 1.1;
/// How far out the screws are, across and down alike, and how big.
const SCREW: f64 = 0.8;
const SCREW_SIZE: f64 = 0.035;
/// Half the room a speaker takes, with its screws, ribbons and lamp.
const ROOM: f64 = 1.2;
/// The ridges pressed into the paper.
const RIDGES: f64 = 5.0;
/// How long a ribbon is, and half its width.
const RIBBON_LONG: f64 = 0.34;
const RIBBON_HALF: f64 = 0.03;

/// The biggest a speaker gets, in the square measure, and a small one beside a big one.
const BIGGEST: f64 = 0.41;
const SMALL: f64 = 0.55;
/// A picture this many times as long as it is wide, or as wide as it is tall, is a door or a
/// wide front.
const LONG: f64 = 1.35;

/// How many entries the table of a cone has: under half a pixel apart on a full-size picture.
const STEPS: usize = 1024;

/// Seconds the lamp takes to breathe, and a ribbon to sway, at speed 1. A swaying ribbon passes
/// a place twice, so at speed 10 neither lights a place three times a second.
const BREATH: f64 = 8.0;
const SWAY: f64 = 9.0;
/// While nothing plays a cone gives one small jump in every stretch of this many seconds.
const JOLT_EVERY: f64 = 150.0;

/// How fast `AudioPulse::beat_hit` dies away, in seconds: as every ear that fills it does.
const BEAT_TAU: f64 = 0.15;
/// When a thump is furthest out and when it is back at rest, in seconds after its beat. Beats
/// are as a rule a third of a second apart or more, so each starts from rest. Music heard from
/// outside lumap can bring one sooner (`LiveEar`, finding its place in the song): the cone then
/// drops to rest at once, still by less than a flash, as nothing here relies on the gap for that.
const OUT: f64 = 0.1;
const BACK: f64 = 0.3;

/// One speaker: its middle and its size, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Speaker {
    at: (f64, f64),
    r: f64,
    /// It moves furthest with the bass and the beat; a small one less.
    big: bool,
}

/// A ribbon tied to a screw: where, which side it blows out to (-1 left, 1 right), and the size
/// of its speaker.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ribbon {
    at: (f64, f64),
    side: f64,
    r: f64,
}

/// What a cone looks like at one distance from its middle: its colour, how bright it is there,
/// and how much brighter on the side the light comes from.
#[derive(Debug, Clone, Copy)]
struct Shade {
    hue: [f64; 3],
    flat: f64,
    tilt: f64,
}

/// Draws the cabinet at `t` (seconds on the look's own clock) with its dial at `dial` (`None`:
/// its default).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    cabinet(t, c, color, pulse, travel(dial))
}

/// How far the cones move, 0 to 1, with the look's dial at `dial` (`None`: its default).
fn travel(dial: Option<f32>) -> f64 {
    GeneratorKind::LoudspeakerDoor
        .dial()
        .map_or(0.0, |d| d.value(dial))
}

/// How far a beat pushes a cone, 0 to 1, when `hit` of it is left (1 on the beat, dying away):
/// nothing on the beat itself, eased out by [`OUT`] and back to rest by [`BACK`].
fn swell(hit: f64) -> f64 {
    let since = -BEAT_TAU * hit.max(1e-9).ln();
    smoothstep(0.0, OUT, since) * (1.0 - smoothstep(OUT, BACK, since))
}

/// The speakers that fit canvas `c`, top to bottom or left to right.
fn speakers(c: &Canvas) -> Vec<Speaker> {
    if c.ay >= LONG {
        let r = BIGGEST.min(c.ay / (2.0 * ROOM * (1.0 + 2.0 * SMALL)));
        let sizes = [SMALL * r, SMALL * r, r];
        let gap = (c.ay - 2.0 * ROOM * sizes.iter().sum::<f64>()) / 3.0;
        let mut top = -0.5 * c.ay;
        return sizes
            .iter()
            .enumerate()
            .map(|(i, &r)| {
                let tall = 2.0 * ROOM * r + gap;
                let y = top + 0.5 * tall;
                top += tall;
                Speaker {
                    at: (0.0, y),
                    r,
                    big: i == 2,
                }
            })
            .collect();
    }
    let one = |x: f64, r: f64| Speaker {
        at: (x, 0.0),
        r,
        big: true,
    };
    if c.ax >= LONG {
        let r = BIGGEST.min(c.ax / (4.0 * ROOM));
        vec![one(-0.25 * c.ax, r), one(0.25 * c.ax, r)]
    } else {
        vec![one(0.0, BIGGEST)]
    }
}

/// The two ribbons: on the outer lower screws of the big speakers.
fn ribbons(all: &[Speaker]) -> Vec<Ribbon> {
    let tie = |s: &Speaker, side: f64| Ribbon {
        at: (s.at.0 + side * SCREW * s.r, s.at.1 + SCREW * s.r),
        side,
        r: s.r,
    };
    let first = all.iter().find(|s| s.big);
    let last = all.iter().rfind(|s| s.big);
    first
        .map(|s| tie(s, -1.0))
        .into_iter()
        .chain(last.map(|s| tie(s, 1.0)))
        .collect()
}

/// The small jump of a cone while nothing plays, as if somebody plugged something in: which of
/// `count` speakers it is at `t`, and how far it is pushed. Eased out and back.
fn jolt(t: f64, count: usize) -> (usize, f64) {
    let slot = (t / JOLT_EVERY).floor();
    let nth = slot as i64;
    let since = t - JOLT_EVERY * (slot + 0.25 + 0.5 * hash(nth, 131, 7));
    let which = (hash(nth, 137, 11) * count as f64) as usize;
    let push = 0.5 * smoothstep(0.0, 0.15, since) * (1.0 - smoothstep(0.15, 0.9, since));
    (which, push)
}

/// A cone pushed out by `push` (0 at rest, 1 as far as it goes), from its middle to [`REACH`]:
/// `px` is one pixel as a share of the speaker's size.
fn profile(push: f64, px: f64) -> Vec<Shade> {
    let mix = |a: f64, b: f64, k: f64| a + (b - a) * k;
    let dome = DOME + DOME_GROWS * push;
    let apart = (PAPER - dome) / RIDGES;
    // Ridges finer than the pixels can show are left out rather than drawn as noise.
    let ridged = 0.4 * smoothstep(1.5 * px, 3.0 * px, apart);
    let crease = 0.02_f64.max(0.7 * px);
    (0..STEPS)
        .map(|i| {
            let d = REACH * i as f64 / (STEPS - 1) as f64;
            // The moving part, in -1..1 of the shading's depth: the bowl of paper, darker on
            // the side the light comes from, the dome, lighter there, and a dark crease where
            // they meet. Each is a mix of the others, so it never leaves the range.
            let in_dome = cover(dome - d, px);
            let folded = (-((d - dome) / crease).powi(2)).exp();
            let ridge = ridged * (TAU * (d - dome) / apart).cos();
            let flat = mix(mix(ridge, 0.0, in_dome), -0.9, folded);
            let bowl = -0.6 * (1.0 - 0.8 * push);
            let round = (0.25 + 0.65 * push) * (d / dome).min(1.0);
            let tilt = mix(mix(bowl, round, in_dome), 0.0, folded);
            // Then what holds still: the rubber round the paper, and the ring.
            let rubber = cover(d - PAPER, px);
            let across = ((d - PAPER) / (RUBBER - PAPER)).clamp(0.0, 1.0);
            let ring = cover(d - RUBBER, px);
            let kept = cover(RING - d, px);
            let copper = in_dome.max(ring);
            let still = |moving: f64, rubbery: f64, metal: f64| {
                mix(mix(moving, rubbery, rubber), metal, ring) * kept
            };
            Shade {
                hue: std::array::from_fn(|k| mix(GREY[k], COPPER[k], copper)),
                flat: still(MID + DEPTH * flat, 0.16 + 0.12 * (PI * across).sin(), 0.5),
                tilt: still(DEPTH * tilt, 0.05, 0.1),
            }
        })
        .collect()
}

/// How much of a ribbon covers the point `(dx, dy)` from where it is tied: it hangs down,
/// swings out by `blow` (0 to 1), more at its loose end, and sways a little by itself.
fn ribbon_at(tied: Ribbon, dx: f64, dy: f64, blow: f64, t: f64, px: f64) -> f64 {
    let long = RIBBON_LONG * tied.r;
    let along = dx.hypot(dy);
    if along > long + px {
        return 0.0;
    }
    let share = along / long;
    let sway = (TAU * t / SWAY - 2.0 * share + tied.side).sin();
    let bend = 0.05 + blow * (0.35 + 0.6 * share) + 0.1 * share * sway;
    let off = along * ((tied.side * dx).atan2(dy) - bend).abs();
    cover(RIBBON_HALF * tied.r - off, px) * cover(long - along, px)
}

/// Draws the cabinet with its cones moving `travel` of the way (0 to 1) they can.
fn cabinet(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse, travel: f64) -> Frame {
    let pulse = pulse.clamped();
    // The level (`env`) is the bare meter, which jumps from one frame to the next: left out.
    let (bass, beat) = (f64::from(pulse.bass), swell(f64::from(pulse.beat_hit)));
    let all = speakers(&c);
    let tied = ribbons(&all);
    let blow = 0.3 * bass + 0.7 * beat;
    let silent = 1.0 - smoothstep(0.0, 0.15, bass);
    let (jumps, jump) = jolt(t, all.len());
    // The lamp sits beside the upper right screw of the first big speaker.
    let lamp = all
        .iter()
        .find(|s| s.big)
        .map(|s| (s.at.0 + 1.08 * s.r, s.at.1 - 1.08 * s.r, 0.1 * s.r));
    let glow = 0.55 + 0.12 * (TAU * t / BREATH).sin();
    let cones: Vec<(Speaker, Vec<Shade>)> = all
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let music = if s.big {
                0.55 * bass + 0.45 * beat
            } else {
                0.5 * bass + 0.3 * beat
            };
            let alone = if i == jumps { jump * silent } else { 0.0 };
            let push = (music + alone).min(1.0) * travel.clamp(0.0, 1.0);
            (s, profile(push, c.px / s.r))
        })
        .collect();
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let mut lit = [0.0_f64; 3];
        // One thing over another shows the brighter of the two.
        let mut add = |hue: [f64; 3], gain: f64| {
            for (l, h) in lit.iter_mut().zip(hue) {
                *l = l.max(h * gain);
            }
        };
        for (s, shades) in &cones {
            let (dx, dy) = (px - s.at.0, py - s.at.1);
            if dx.abs().max(dy.abs()) > ROOM * s.r {
                continue;
            }
            let from = dx.hypot(dy);
            let d = from / s.r;
            if d <= REACH {
                let shade = shades[(d / REACH * (STEPS - 1) as f64).round() as usize];
                // 1 on the side the light comes from (the upper left), -1 on the far side.
                let facing = -(dx + dy) * std::f64::consts::FRAC_1_SQRT_2 / from.max(1e-9);
                add(shade.hue, shade.flat + shade.tilt * facing);
            }
            let screw = (dx.abs() - SCREW * s.r).hypot(dy.abs() - SCREW * s.r);
            add(COPPER, 0.5 * cover(SCREW_SIZE * s.r - screw, c.px));
        }
        for r in &tied {
            add(
                RIBBON,
                ribbon_at(*r, px - r.at.0, py - r.at.1, blow, t, c.px),
            );
        }
        if let Some((lx, ly, wide)) = lamp {
            let near = 1.0 - smoothstep(0.0, wide, (px - lx).hypot(py - ly));
            add(LAMP, glow * near);
        }
        lit
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "loudspeaker_door_tests.rs"]
mod tests;
