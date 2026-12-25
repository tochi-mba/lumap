//! Ambient Light Bridge: choreographs a living orb of light that glides across a calibrated
//! projector onto the optically located `DualShock` 4 controller, dives into its physical lightbar,
//! shifts colour inside it, and launches back onto the room surfaces.

/// Phase of one 12-second Ambient Light Bridge loop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgePhase {
    /// Light orb travels along a curved arc from a room surface toward the controller.
    Approach,
    /// Light orb contracts into the controller spot while the physical lightbar wakes up.
    DiveIn,
    /// Light lives inside the controller's physical lightbar while transforming hue.
    InsidePad,
    /// Charged light bursts out of the controller back onto the room surfaces.
    LaunchOut,
}

impl BridgePhase {
    /// Machine-readable phase identifier for `/lab/state`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Approach => "approach",
            Self::DiveIn => "dive_in",
            Self::InsidePad => "inside_pad",
            Self::LaunchOut => "launch_out",
        }
    }

    /// Short human-readable status label shown in the Ambient card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Approach => "Approaching controller",
            Self::DiveIn => "Entering controller",
            Self::InsidePad => "Inside controller",
            Self::LaunchOut => "Launching to room",
        }
    }
}

/// Complete visual & physical state of Ambient Light Bridge at a single timestamp.
#[derive(Debug, Clone, PartialEq)]
pub struct LightBridgeState {
    /// Active phase of the 12 s loop.
    pub phase: BridgePhase,
    /// Target RGB colour for the controller's physical HID lightbar.
    pub lamp_rgb: [u8; 3],
    /// Projected orb position in normalised output coordinates (`None` while inside controller).
    pub orb_pos: Option<[f32; 2]>,
    /// Projected orb RGB colour.
    pub orb_rgb: [u8; 3],
    /// Relative orb radius (`0.0..=1.0`).
    pub orb_radius: f32,
    /// Orb opacity (`0.0..=1.0`).
    pub orb_alpha: f32,
    /// Recent orb positions `(xy, alpha)` forming a tapering comet tail.
    pub trail: Vec<([f32; 2], f32)>,
    /// Halo ring centre on the projector (locked to `pad_pos`).
    pub ring_pos: [f32; 2],
    /// Relative ring expansion (`0.0..=1.0`).
    pub ring_radius: f32,
    /// Halo ring opacity (`0.0..=1.0`).
    pub ring_alpha: f32,
}

/// How far the Light Bridge is from running: it needs a controller that is on, then its place
/// inside a projector's light.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeReadiness {
    /// No controller is connected.
    ControllerOff,
    /// The controller is on but has not been located with the camera.
    NotLocated,
    /// The controller was located, but outside every projector's light.
    OutsideBeam,
    /// Located inside this projector's light: the bridge runs.
    Ready {
        /// The projector whose light reaches the controller.
        projector: String,
    },
}

impl BridgeReadiness {
    /// Reads the readiness from whether a controller is connected and where it was located.
    #[must_use]
    pub fn of(connected: bool, location: Option<&crate::haptics::ControllerLocation>) -> Self {
        match location {
            Some(loc) => match (&loc.projector, loc.projector_pos) {
                (Some(projector), Some(_)) => Self::Ready {
                    projector: projector.clone(),
                },
                _ => Self::OutsideBeam,
            },
            None if connected => Self::NotLocated,
            None => Self::ControllerOff,
        }
    }

    /// True when the wall-to-controller animation may run.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        matches!(self, Self::Ready { .. })
    }

    /// The two-step readiness banner: `1. Controller ...  --  2. ...`.
    #[must_use]
    pub fn banner(&self) -> String {
        let (one, two) = match self {
            Self::ControllerOff => ("Turn the controller on", "Locate in beam"),
            Self::NotLocated => ("Controller OK", "Locate in beam"),
            Self::OutsideBeam => (
                "Controller OK",
                "Move it into a projector's light, locate again",
            ),
            Self::Ready { .. } => ("Controller OK", "In the beam"),
        };
        format!("1. {one} -- 2. {two}")
    }
}

/// The places the Light Bridge's light travels to and from on one projector: the centres of the
/// ambient pieces up right now (`piece_centres`) when there are any, otherwise every visible
/// surface's centre (`surface_centres`). A centre closer than `0.12` to the controller (`pad`)
/// is left out, so the light always travels. Empty means the bridge's scenic corners.
#[must_use]
pub fn bridge_anchors(
    pad: [f32; 2],
    piece_centres: &[[f32; 2]],
    surface_centres: &[[f32; 2]],
) -> Vec<[f32; 2]> {
    let away = |c: &&[f32; 2]| (c[0] - pad[0]).hypot(c[1] - pad[1]) >= 0.12;
    let pieces: Vec<[f32; 2]> = piece_centres.iter().filter(away).copied().collect();
    if pieces.is_empty() {
        surface_centres.iter().filter(away).copied().collect()
    } else {
        pieces
    }
}

const CYCLE_SECONDS: f64 = 12.0;
const PALETTE: [[u8; 3]; 6] = [
    [255, 168, 72],  // Warm amber
    [72, 208, 255],  // Soft cyan
    [255, 112, 138], // Rose coral
    [88, 232, 172],  // Aurora mint
    [176, 128, 255], // Violet dusk
    [255, 208, 86],  // Golden hour
];
const FALLBACK_ANCHORS: [[f32; 2]; 4] = [[0.14, 0.22], [0.86, 0.24], [0.84, 0.78], [0.16, 0.76]];

/// Evaluates the synchronized projector + `DualShock` 4 Light Bridge state at `time_s`.
///
/// `pad_pos` is the controller's normalised `[x, y]` inside its projector (`0.0..=1.0`).
/// `anchors` are normalised surface centres on that projector away from the controller; scenic
/// perimeter waypoints are used when `anchors` is empty.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn eval_light_bridge(time_s: f64, pad_pos: [f32; 2], anchors: &[[f32; 2]]) -> LightBridgeState {
    let safe_t = if time_s.is_finite() && time_s >= 0.0 {
        time_s
    } else {
        0.0
    };
    let cycle = (safe_t / CYCLE_SECONDS).floor() as usize;
    let u = ((safe_t % CYCLE_SECONDS) / CYCLE_SECONDS).clamp(0.0, 1.0) as f32;

    let c_in = PALETTE[cycle % PALETTE.len()];
    let c_out = PALETTE[(cycle + 1) % PALETTE.len()];

    let pool: &[[f32; 2]] = if anchors.is_empty() {
        &FALLBACK_ANCHORS
    } else {
        anchors
    };
    let start_anchor = clamp_pt(pool[cycle % pool.len()]);
    let end_anchor = clamp_pt(pool[(cycle + 1) % pool.len()]);
    let pad = clamp_pt(pad_pos);
    let bow_in = if cycle.is_multiple_of(2) { 0.14 } else { -0.14 };
    let bow_out = -bow_in;

    if u < 0.34 {
        let k = (u / 0.34).clamp(0.0, 1.0);
        let ek = ease_in_out(k);
        let pos = quad_bezier(start_anchor, pad, bow_in, ek);
        let trail = build_trail(start_anchor, pad, bow_in, ek, 1.0);
        let lamp_glow = 0.14 + 0.10 * k * k;
        return LightBridgeState {
            phase: BridgePhase::Approach,
            lamp_rgb: scale_rgb(c_in, lamp_glow),
            orb_pos: Some(pos),
            orb_rgb: c_in,
            orb_radius: 0.78 + 0.22 * k,
            orb_alpha: smooth_step(0.0, 0.14, k),
            trail,
            ring_pos: pad,
            ring_radius: 0.36 + 0.24 * (1.0 - k),
            ring_alpha: 0.22 * smooth_step(0.45, 1.0, k),
        };
    }

    if u < 0.44 {
        let k = ((u - 0.34) / 0.10).clamp(0.0, 1.0);
        let sk = smooth_step(0.0, 1.0, k);
        return LightBridgeState {
            phase: BridgePhase::DiveIn,
            lamp_rgb: scale_rgb(c_in, 0.24 + 0.76 * sk),
            orb_pos: Some(pad),
            orb_rgb: c_in,
            orb_radius: (1.0 - sk).max(0.05),
            orb_alpha: 1.0 - sk,
            trail: Vec::new(),
            ring_pos: pad,
            ring_radius: (0.45 * (1.0 - sk)).max(0.06),
            ring_alpha: 0.65 * (1.0 - 0.5 * sk),
        };
    }

    if u < 0.68 {
        let k = ((u - 0.44) / 0.24).clamp(0.0, 1.0);
        let hue = lerp_rgb(c_in, c_out, smooth_step(0.15, 0.85, k));
        let breath = 0.82 + 0.18 * (k * std::f32::consts::PI * 2.0).sin().abs();
        let aura = 0.5 + 0.5 * (k * std::f32::consts::TAU).sin();
        return LightBridgeState {
            phase: BridgePhase::InsidePad,
            lamp_rgb: scale_rgb(hue, breath),
            orb_pos: None,
            orb_rgb: hue,
            orb_radius: 0.0,
            orb_alpha: 0.0,
            trail: Vec::new(),
            ring_pos: pad,
            ring_radius: 0.24 + 0.14 * aura,
            ring_alpha: 0.18 + 0.16 * aura,
        };
    }

    let k = ((u - 0.68) / 0.32).clamp(0.0, 1.0);
    let ek = ease_out_cubic(k);
    let pos = quad_bezier(pad, end_anchor, bow_out, ek);
    let fade_out = 1.0 - smooth_step(0.70, 1.0, k);
    let trail = build_trail(pad, end_anchor, bow_out, ek, fade_out);
    let lamp_drain = 1.0 - 0.86 * smooth_step(0.0, 0.55, k);
    let wave = ((u - 0.68) / 0.14).clamp(0.0, 1.0);
    let wave_alpha = if u < 0.82 { 0.85 * (1.0 - wave) } else { 0.0 };

    LightBridgeState {
        phase: BridgePhase::LaunchOut,
        lamp_rgb: scale_rgb(c_out, lamp_drain),
        orb_pos: Some(pos),
        orb_rgb: c_out,
        orb_radius: (0.45 + 0.55 * (1.0 - 0.35 * k)) * fade_out.max(0.25),
        orb_alpha: fade_out,
        trail,
        ring_pos: pad,
        ring_radius: 0.18 + 0.82 * ease_out_cubic(wave),
        ring_alpha: wave_alpha,
    }
}

fn build_trail(
    a: [f32; 2],
    b: [f32; 2],
    bow: f32,
    t: f32,
    head_alpha: f32,
) -> Vec<([f32; 2], f32)> {
    const STEPS: usize = 10;
    let mut out = Vec::with_capacity(STEPS);
    for i in 1..=STEPS {
        let back = (i as f32) * 0.022;
        let sample_t = (t - back).max(0.0);
        let alpha = (1.0 - (i as f32) / ((STEPS + 1) as f32)) * 0.62 * head_alpha;
        if alpha > 0.01 && sample_t < t {
            out.push((quad_bezier(a, b, bow, sample_t), alpha));
        }
    }
    out
}

fn quad_bezier(a: [f32; 2], b: [f32; 2], bow: f32, t: f32) -> [f32; 2] {
    let t = t.clamp(0.0, 1.0);
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = (dx * dx + dy * dy).sqrt().max(1e-4);
    let nx = -dy / len;
    let ny = dx / len;
    let ctrl = clamp_pt([
        0.5 * (a[0] + b[0]) + nx * bow,
        0.5 * (a[1] + b[1]) + ny * bow,
    ]);
    let inv = 1.0 - t;
    let x = inv * inv * a[0] + 2.0 * inv * t * ctrl[0] + t * t * b[0];
    let y = inv * inv * a[1] + 2.0 * inv * t * ctrl[1] + t * t * b[1];
    clamp_pt([x, y])
}

fn clamp_pt(p: [f32; 2]) -> [f32; 2] {
    [p[0].clamp(0.04, 0.96), p[1].clamp(0.04, 0.96)]
}

fn ease_in_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

fn ease_out_cubic(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

fn smooth_step(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn lerp_rgb(a: [u8; 3], b: [u8; 3], t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| {
        (f32::from(a[i]) + (f32::from(b[i]) - f32::from(a[i])) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn scale_rgb(rgb: [u8; 3], factor: f32) -> [u8; 3] {
    let k = factor.clamp(0.0, 1.0);
    rgb.map(|c| (f32::from(c) * k).round().clamp(0.0, 255.0) as u8)
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::expect_used)]
mod tests {
    use super::*;

    fn luma(rgb: [u8; 3]) -> u16 {
        u16::from(rgb[0]) + u16::from(rgb[1]) + u16::from(rgb[2])
    }

    #[test]
    fn cycles_across_all_four_phases_and_hands_off_light() {
        let pad = [0.52, 0.72];
        let anchors = [[0.20, 0.25], [0.80, 0.30]];

        // Phase 1: Approach converges toward pad.
        let s_start = eval_light_bridge(0.6, pad, &anchors);
        let s_near = eval_light_bridge(3.8, pad, &anchors);
        assert_eq!(s_start.phase, BridgePhase::Approach);
        assert_eq!(s_near.phase, BridgePhase::Approach);
        let p0 = s_start.orb_pos.expect("orb visible on approach");
        let p1 = s_near.orb_pos.expect("orb visible near pad");
        let d0 = (p0[0] - pad[0]).hypot(p0[1] - pad[1]);
        let d1 = (p1[0] - pad[0]).hypot(p1[1] - pad[1]);
        assert!(d1 < d0, "orb must move closer to pad during approach");

        // Phase 2: DiveIn contracts orb and brightens controller lamp.
        let dive = eval_light_bridge(4.6, pad, &anchors);
        assert_eq!(dive.phase, BridgePhase::DiveIn);
        assert!(luma(dive.lamp_rgb) > luma(s_start.lamp_rgb));

        // Phase 3: InsidePad removes wall orb and holds bright light inside controller.
        let inside_a = eval_light_bridge(5.5, pad, &anchors);
        let inside_b = eval_light_bridge(7.8, pad, &anchors);
        assert_eq!(inside_a.phase, BridgePhase::InsidePad);
        assert!(inside_a.orb_pos.is_none());
        assert!(inside_a.trail.is_empty());
        assert!(luma(inside_a.lamp_rgb) > 250);
        assert_ne!(inside_a.lamp_rgb, inside_b.lamp_rgb);

        // Phase 4: LaunchOut emits next colour away from pad with shockwave ring.
        let launch_early = eval_light_bridge(8.4, pad, &anchors);
        let launch_mid = eval_light_bridge(10.0, pad, &anchors);
        assert_eq!(launch_early.phase, BridgePhase::LaunchOut);
        assert_eq!(launch_early.orb_rgb, PALETTE[1]);
        let lp0 = launch_early.orb_pos.expect("orb launches out");
        let lp1 = launch_mid.orb_pos.expect("orb travels to anchor");
        let ld0 = (lp0[0] - pad[0]).hypot(lp0[1] - pad[1]);
        let ld1 = (lp1[0] - pad[0]).hypot(lp1[1] - pad[1]);
        assert!(ld1 > ld0, "orb must launch away from pad");
        assert!(launch_early.ring_alpha > 0.0);
    }

    #[test]
    fn ambient_pieces_are_the_anchors_when_any_are_up() {
        let pad = [0.5, 0.5];
        let pieces = [[0.2, 0.2], [0.55, 0.5]];
        let surfaces = [[0.9, 0.9], [0.1, 0.8]];
        // The piece right on the controller is dropped; the far piece is the only anchor.
        assert_eq!(bridge_anchors(pad, &pieces, &surfaces), vec![[0.2, 0.2]]);
        // No piece up (or only one under the controller): the visible surfaces are used.
        assert_eq!(bridge_anchors(pad, &[], &surfaces), surfaces.to_vec());
        assert_eq!(
            bridge_anchors(pad, &[[0.5, 0.52]], &surfaces),
            surfaces.to_vec()
        );
        assert!(bridge_anchors(pad, &[], &[]).is_empty());
        // The orb leaves from and returns to the piece.
        let s = eval_light_bridge(0.0, pad, &bridge_anchors(pad, &pieces, &surfaces));
        let p = s.orb_pos.expect("orb visible at the start of the approach");
        assert!(
            (p[0] - 0.2).abs() < 0.02 && (p[1] - 0.2).abs() < 0.02,
            "{p:?}"
        );
    }

    #[test]
    fn readiness_walks_from_controller_to_beam() {
        use crate::haptics::ControllerLocation;
        let mut loc = ControllerLocation {
            camera_pos: [0.5, 0.5],
            projector: None,
            projector_pos: None,
            stage_pos: [0.5, 0.5],
            surface_id: None,
            confidence: 0.9,
            by_hand: false,
        };
        assert_eq!(
            BridgeReadiness::of(false, None),
            BridgeReadiness::ControllerOff
        );
        let not_located = BridgeReadiness::of(true, None);
        assert_eq!(not_located, BridgeReadiness::NotLocated);
        assert_eq!(
            not_located.banner(),
            "1. Controller OK -- 2. Locate in beam"
        );
        assert!(!not_located.is_ready());
        assert_eq!(
            BridgeReadiness::of(true, Some(&loc)),
            BridgeReadiness::OutsideBeam
        );
        loc.projector = Some("left".into());
        loc.projector_pos = Some([0.4, 0.6]);
        let ready = BridgeReadiness::of(false, Some(&loc));
        assert!(ready.is_ready());
        assert_eq!(
            ready,
            BridgeReadiness::Ready {
                projector: "left".into()
            }
        );
        assert!(ready.banner().starts_with("1. Controller OK"));
    }

    #[test]
    fn invalid_and_negative_times_do_not_panic() {
        for bad in [f64::NAN, f64::INFINITY, -5.0] {
            let s = eval_light_bridge(bad, [0.5, 0.5], &[]);
            assert_eq!(s.phase, BridgePhase::Approach);
        }
    }
}
