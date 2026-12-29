//! *The sleeping door*: a warm wood surface with shallow-relief eyelids, brows and a soft
//! rounded mouth that breathes slowly every five seconds. In silence it sleeps (with one calm
//! peek every few minutes after the first two minutes). Music wakes it gently via
//! `AudioPulse::bass`: one eye opens, then the other, looking straight out so it meets every
//! viewer at once. The canvas shape picks the face: tall door, wide shelf back, or square panel.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};

/// Breathing period in seconds (12 calm breaths per minute).
const BREATH_SECONDS: f64 = 5.0;
/// Period of the quiet occasional peek (3 minutes).
const PEEK_PERIOD: f64 = 180.0;
/// Duration of one calm peek window inside `PEEK_PERIOD`.
const PEEK_WINDOW: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaceShape {
    /// Tall narrow door: two eyes at head height.
    Tall,
    /// Wide shelf back: two eyes spaced wider with a snoring mouth.
    Wide,
    /// Square or compact panel: one large friendly eye.
    Square,
}

impl FaceShape {
    fn of(c: Canvas) -> Self {
        let (w, h) = (f64::from(c.w), f64::from(c.h.max(1)));
        let ratio = w / h;
        if ratio < 0.80 {
            Self::Tall
        } else if ratio > 1.25 {
            Self::Wide
        } else {
            Self::Square
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct EyeSpec {
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    open: f64,
    brow_lift: f64,
}

/// Computes `(left_open, right_open)` in `0..=1` from bass, dial lightness, and quiet peek.
fn eyelid_openness(t: f64, pulse: AudioPulse, lightness: f64) -> (f64, f64) {
    let sens = 0.45 + 0.80 * lightness.clamp(0.0, 1.0);
    let wake = (f64::from(pulse.bass.clamp(0.0, 1.0)) * sens).clamp(0.0, 1.0);
    let mut left = smoothstep(0.15, 0.82, wake);
    let right = smoothstep(0.28, 0.94, wake);
    // In silence, stay asleep except for a calm half-open peek every few minutes after t = 120 s.
    if pulse.bass <= 1e-4 && t > 120.0 {
        let phase = (t - 120.0).rem_euclid(PEEK_PERIOD);
        if phase < PEEK_WINDOW {
            let p = (phase / PEEK_WINDOW * PI).sin();
            left = left.max(0.42 * p * p);
        }
    }
    (left, right)
}

fn draw_eye(dx: f64, dy: f64, eye: EyeSpec, px: f64, env: f64) -> (f64, f64, f64) {
    // Soft raised eyelid mound.
    let ex = dx / eye.rx;
    let ey = dy / eye.ry;
    let ell = ex.hypot(ey);
    let mound = (1.0 - smoothstep(0.75, 1.35, ell)) * (0.045 - 0.06 * ey.clamp(-1.0, 1.0));
    let mut light = mound;

    // Gentle brow arch above the eye, nodding subtly on beat.
    let brow_y = -eye.ry * (1.42 + eye.brow_lift) + eye.ry * 0.28 * (ex * ex).min(1.5);
    let brow_d = (dy - brow_y).abs();
    let brow_span = cover(1.15 - ex.abs(), px / eye.rx);
    let brow = cover(0.012 - brow_d, px) * brow_span;
    light -= brow * 0.14;

    // Closed-eye smile crease with tiny soft lashes when shut (charming, never sinister).
    let shut = 1.0 - eye.open;
    let crease_y = eye.ry * 0.18 * (1.0 - ex * ex).max(0.0);
    let crease_d = (dy - crease_y).abs();
    let crease = cover(0.011 - crease_d, px) * cover(0.95 - ex.abs(), px / eye.rx) * shut;
    light -= crease * 0.22;

    // Small outer lash ticks pointing softly down/out while closed.
    let lash = if ex.abs() > 0.65 && ex.abs() < 1.02 && dy > crease_y - 0.005 {
        let ld = (dy - (crease_y + (ex.abs() - 0.65) * eye.ry * 0.45)).abs();
        cover(0.006 - ld, px) * shut * 0.16
    } else {
        0.0
    };
    light -= lash;

    // Open eye geometry: warm cream sclera, soft amber iris, centred pupil + catchlight.
    let mut eye_mix = 0.0;
    let mut eye_val = 0.0;
    if eye.open > 0.02 {
        let open_ry = eye.ry * (0.12 + 0.88 * eye.open);
        let o_ell = ex.hypot(dy / open_ry);
        let aperture = cover(1.0 - o_ell, px / open_ry.max(px));
        if aperture > 0.0 {
            let sclera = 0.72 * (1.0 - 0.18 * o_ell * o_ell);
            let iris_r = eye.rx.min(eye.ry) * 0.56;
            let pd = dx.hypot(dy);
            let iris = cover(iris_r - pd, px);
            let pupil_r = iris_r * (0.58 - 0.18 * env.clamp(0.0, 1.0));
            let pupil = cover(pupil_r - pd, px);
            let catch = cover(
                pupil_r * 0.34 - (dx + iris_r * 0.26).hypot(dy + iris_r * 0.28),
                px,
            );
            let mut val = sclera;
            val = val * (1.0 - iris) + 0.36 * iris;
            val = val * (1.0 - pupil) + 0.05 * pupil;
            val = val.max(0.76 * catch);
            eye_mix = aperture;
            eye_val = val;
        }
    }
    (light, eye_mix, eye_val)
}

fn eyes_for(
    shape: FaceShape,
    left_open: f64,
    right_open: f64,
    brow_lift: f64,
) -> [Option<EyeSpec>; 2] {
    match shape {
        FaceShape::Tall => [
            Some(EyeSpec {
                cx: 0.33,
                cy: 0.35,
                rx: 0.115,
                ry: 0.062,
                open: left_open,
                brow_lift,
            }),
            Some(EyeSpec {
                cx: 0.67,
                cy: 0.35,
                rx: 0.115,
                ry: 0.062,
                open: right_open,
                brow_lift,
            }),
        ],
        FaceShape::Wide => [
            Some(EyeSpec {
                cx: 0.28,
                cy: 0.38,
                rx: 0.095,
                ry: 0.088,
                open: left_open,
                brow_lift,
            }),
            Some(EyeSpec {
                cx: 0.72,
                cy: 0.38,
                rx: 0.095,
                ry: 0.088,
                open: right_open,
                brow_lift,
            }),
        ],
        FaceShape::Square => [
            Some(EyeSpec {
                cx: 0.50,
                cy: 0.42,
                rx: 0.185,
                ry: 0.115,
                open: left_open,
                brow_lift,
            }),
            None,
        ],
    }
}

/// Renders *The sleeping door* at time `t`, tinted by `color`, reacting to `pulse`, with
/// optional dial `dial` (`0..=1`, default `0.5` = "How lightly it sleeps").
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let default_dial = GeneratorKind::TheSleepingDoor
        .dial()
        .map_or(0.5, |d| d.default);
    let lightness = f64::from(dial.unwrap_or(default_dial)).clamp(0.0, 1.0);
    let shape = FaceShape::of(c);
    let breath = (t * TAU / BREATH_SECONDS).sin();
    let (left_open, right_open) = eyelid_openness(t, pulse, lightness);
    let brow_lift = 0.28 * f64::from(pulse.beat_hit.clamp(0.0, 1.0));
    let env = f64::from(pulse.env.clamp(0.0, 1.0));
    let eyes = eyes_for(shape, left_open, right_open, brow_lift);
    let (mouth_y, mouth_w, mouth_h) = match shape {
        FaceShape::Tall => (0.56, 0.11, 0.018),
        FaceShape::Wide => (0.65, 0.15, 0.032 + 0.012 * (0.5 + 0.5 * breath)),
        FaceShape::Square => (0.69, 0.10, 0.020),
    };
    let px = c.du.max(c.dv);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let edge = u.min(1.0 - u).min(v).min(1.0 - v);
        let border = cover(edge - 1.5 * px, px);
        if border <= 0.0 {
            return [0.0, 0.0, 0.0];
        }
        // Subtle wood-grain panel base with slow 5 s breathing rim highlight.
        let grain = 0.018 * (u * 38.0 + (v * 6.0).sin() * 0.4).sin();
        let panel_inset = cover(u.min(1.0 - u) - 0.08, 0.015) * cover(v.min(1.0 - v) - 0.07, 0.015);
        let mound_d = ((u - 0.5) / 0.42).hypot((v - 0.52) / 0.36);
        let breath_band = (1.0 - smoothstep(0.35, 1.05, mound_d)) * 0.032 * breath;
        let mut shade = 0.45 + grain + 0.04 * panel_inset + breath_band;
        let mut eye_mix = 0.0;
        let mut eye_val = 0.0;
        for opt in eyes {
            if let Some(eye) = opt {
                let (l, m, ev) = draw_eye(u - eye.cx, v - eye.cy, eye, px, env);
                shade += l;
                if m > eye_mix {
                    eye_mix = m;
                    eye_val = ev;
                }
            }
        }
        // Soft rounded mouth (relaxed smile on tall/square, gentle snoring oval on wide).
        let mx = (u - 0.5) / mouth_w;
        let my = (v - mouth_y) / mouth_h;
        if shape == FaceShape::Wide {
            let oval = mx.hypot(my);
            let mouth = 1.0 - smoothstep(0.65, 1.15, oval);
            shade -= mouth * 0.16;
        } else {
            let smile_y = mouth_y + mouth_h * 0.65 * (1.0 - mx * mx).max(0.0);
            let md = (v - smile_y).abs();
            let mouth = cover(0.010 - md, px) * cover(1.0 - mx.abs(), px / mouth_w);
            shade -= mouth * 0.18;
        }
        let body = shade.clamp(0.04, 0.72);
        let final_v = (body * (1.0 - eye_mix) + eye_val * eye_mix).clamp(0.0, 0.78) * border;
        // Slight warm-cool tint separation keeps open eyes gentle and inviting.
        let r = final_v * (1.0 + 0.04 * (1.0 - eye_mix));
        let g = final_v;
        let b = final_v * (0.94 + 0.08 * eye_mix);
        [r.clamp(0.0, 0.80), g.clamp(0.0, 0.80), b.clamp(0.0, 0.80)]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const WARM: [f32; 4] = [0.95, 0.78, 0.58, 1.0];

    #[test]
    fn lids_stay_shut_in_silence_open_on_bass_and_never_hit_pure_white() {
        let (l_shut, r_shut) = eyelid_openness(1.0, AudioPulse::QUIET, 0.5);
        assert_eq!((l_shut, r_shut), (0.0, 0.0));
        // Quiet peek happens only after two minutes.
        let (l_peek, r_peek) = eyelid_openness(122.0, AudioPulse::QUIET, 0.5);
        assert!(l_peek > 0.3 && r_peek == 0.0, "peek=({l_peek}, {r_peek})");
        // Full bass opens both eyes, left slightly ahead of right at mid-bass.
        let mid = AudioPulse {
            bass: 0.45,
            env: 0.4,
            beat_phase: 0.2,
            beat_hit: 0.0,
        };
        let (l_mid, r_mid) = eyelid_openness(1.0, mid, 0.5);
        assert!(
            l_mid > r_mid,
            "left should open ahead of right: {l_mid} vs {r_mid}"
        );
        let loud = AudioPulse {
            bass: 1.0,
            env: 0.9,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let (l_open, r_open) = eyelid_openness(1.0, loud, 0.5);
        assert!(l_open > 0.95 && r_open > 0.80);

        let asleep = draw(
            0.0,
            Canvas::new(128, 256),
            WARM,
            AudioPulse::QUIET,
            Some(0.5),
        );
        let awake = draw(0.0, Canvas::new(128, 256), WARM, loud, Some(0.5));
        assert_ne!(asleep.rgba, awake.rgba);
        // Outer border is pure black and no pixel reaches pure white.
        assert_eq!(asleep.pixel(0, 0), [0, 0, 0, 255]);
        assert!(asleep
            .rgba
            .chunks_exact(4)
            .all(|p| p[0] < 210 && p[1] < 210 && p[2] < 210));
        assert!(awake
            .rgba
            .chunks_exact(4)
            .all(|p| p[0] < 210 && p[1] < 210 && p[2] < 210));
    }

    #[test]
    fn renders_all_three_shapes_smoothly_without_step_jumps() {
        for (w, h, want) in [
            (128, 256, FaceShape::Tall),
            (256, 128, FaceShape::Wide),
            (192, 192, FaceShape::Square),
        ] {
            let c = Canvas::new(w, h);
            assert_eq!(FaceShape::of(c), want);
            let f0 = draw(1.0, c, WARM, AudioPulse::QUIET, None);
            let f1 = draw(1.02, c, WARM, AudioPulse::QUIET, None);
            let max_step = f0
                .rgba
                .iter()
                .zip(&f1.rgba)
                .map(|(a, b)| a.abs_diff(*b))
                .max()
                .unwrap_or(0);
            assert!(max_step <= 4, "{want:?} jumped by {max_step}");
        }
    }
}
