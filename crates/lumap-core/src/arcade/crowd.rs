//! Crowd participation for non-playing phones: 10-second two-choice voting rounds,
//! tie and no-vote fallback rules, cheer edge-glow accumulation, and wall overlay drawing.

use super::hud_font;
use serde::{Deserialize, Serialize};

/// Duration of each crowd voting round, in seconds.
pub const CROWD_ROUND_SECS: f32 = 10.0;

/// Minimum interval between cheers from the same phone, in seconds.
pub const CHEER_COOLDOWN_SECS: f64 = 1.0;

/// Default left-side choice colour (signal orange).
const DEFAULT_LEFT_RGB: [u8; 3] = [232, 111, 44];
/// Default right-side choice colour (sky blue).
const DEFAULT_RIGHT_RGB: [u8; 3] = [56, 189, 248];
/// Warm gold edge-glow colour when the crowd cheers.
const CHEER_GLOW_RGB: [u8; 3] = [250, 204, 21];

/// One of two rule-safe choices offered by the running game to the watching crowd.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    /// Stable choice key within the current prompt (e.g. `"heat:0"`, `"pace:fast"`).
    pub id: String,
    /// Short plain-English label shown on the phone button and on the wall bar.
    pub label: String,
    /// Optional `[r, g, b]` accent colour for the wall bar and phone button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rgb: Option<[u8; 3]>,
}

impl Choice {
    /// Creates a choice with an identifier and plain-English label.
    #[must_use]
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            rgb: None,
        }
    }

    /// Attaches an accent RGB colour to this choice.
    #[must_use]
    pub const fn with_rgb(mut self, rgb: [u8; 3]) -> Self {
        self.rgb = Some(rgb);
        self
    }
}

/// Active 10-second two-choice prompt presented to Crowd phones and shown on the wall.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CrowdPrompt {
    /// Monotonic round number (1-based while active).
    pub round_id: u64,
    /// Short plain-English heading for the current decision.
    pub prompt: String,
    /// The two rule-safe options offered by the game.
    pub choices: [Choice; 2],
    /// Remaining voting seconds in this round (`0.0..=10.0`).
    pub seconds_left: f32,
}

/// Outcome of resolving a [`CrowdVoteTally`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrowdDecision {
    /// Choice 0 received strictly more votes than Choice 1.
    First,
    /// Choice 1 received strictly more votes than Choice 0.
    Second,
    /// Both choices received the same non-zero vote count; the game decides.
    Tie,
    /// No votes were cast; the game decides.
    #[default]
    NoVotes,
}

impl CrowdDecision {
    /// Winning choice index (`Some(0)` or `Some(1)`), or `None` on tie / zero votes.
    #[must_use]
    pub const fn winner_index(self) -> Option<usize> {
        match self {
            Self::First => Some(0),
            Self::Second => Some(1),
            Self::Tie | Self::NoVotes => None,
        }
    }

    /// True when the game should fall back to its own decision (tie or zero votes).
    #[must_use]
    pub const fn is_fallback(self) -> bool {
        matches!(self, Self::Tie | Self::NoVotes)
    }
}

/// Aggregated vote and cheer counters for one voting round.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrowdVoteTally {
    /// Round identifier this tally belongs to.
    pub round_id: u64,
    /// Vote totals `[choice_0, choice_1]`.
    pub votes: [u32; 2],
    /// Cheers collected during the latest window.
    pub cheers: u32,
}

impl CrowdVoteTally {
    /// Total votes cast in this round.
    #[must_use]
    pub const fn total_votes(&self) -> u32 {
        self.votes[0].saturating_add(self.votes[1])
    }

    /// Normalised share (`0.0..=1.0`) for Choice 0; returns `0.5` when empty or tied.
    #[must_use]
    pub fn share_first(&self) -> f32 {
        let total = self.total_votes();
        if total == 0 {
            0.5
        } else {
            self.votes[0] as f32 / total as f32
        }
    }

    /// Resolves the round's tally using strict majority; ties and zero votes fall back.
    #[must_use]
    pub const fn resolve(&self) -> CrowdDecision {
        let [a, b] = self.votes;
        if a == 0 && b == 0 {
            CrowdDecision::NoVotes
        } else if a == b {
            CrowdDecision::Tie
        } else if a > b {
            CrowdDecision::First
        } else {
            CrowdDecision::Second
        }
    }
}

/// Smoothly decaying edge-glow accumulator driven by crowd cheers.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CheerGlow {
    /// Current glow intensity (`0.0..=1.0`).
    pub intensity: f32,
    /// Cumulative cheers seen during the active game.
    pub total_cheers: u64,
    /// Phase clock in seconds for subtle edge shimmer.
    pub phase: f32,
}

impl CheerGlow {
    /// Adds `cheers` new cheer events into the accumulator with bounded saturation.
    pub fn push_cheers(&mut self, cheers: u32) {
        if cheers == 0 {
            return;
        }
        let boost = (cheers as f32 * 0.22).min(0.75);
        self.intensity = (self.intensity + boost).clamp(0.0, 1.0);
        self.total_cheers = self.total_cheers.saturating_add(u64::from(cheers));
    }

    /// Decays the edge-glow intensity smoothly over `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.phase = (self.phase + dt * 5.0) % std::f32::consts::TAU;
        self.intensity = (self.intensity - dt * 1.15).max(0.0);
    }

    /// True while the edge glow is visible.
    #[must_use]
    pub fn is_active(&self) -> bool {
        self.intensity > 0.01
    }

    /// Clears glow intensity and cheer totals for a fresh game.
    pub fn reset(&mut self) {
        self.intensity = 0.0;
        self.total_cheers = 0;
        self.phase = 0.0;
    }
}

/// Live state for rendering the two-choice voting bar and cheering edge glow onto the wall.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WallCrowdOverlay {
    /// Active choices when a voting round is open.
    pub choices: Option<[Choice; 2]>,
    /// Vote totals `[choice_0, choice_1]`.
    pub votes: [u32; 2],
    /// Smoothly interpolated bar split (`0.0..=1.0`, `0.5` = even).
    pub bar_share: f32,
    /// Remaining seconds in the voting round.
    pub seconds_left: f32,
    /// Current edge-glow strength (`0.0..=1.0`) from crowd cheers.
    pub cheer_intensity: f32,
    /// Animation phase for edge shimmer.
    pub cheer_phase: f32,
}

/// Draws the crowd's moving two-choice wall bar and cheering edge glow onto an RGBA8 frame.
pub fn draw_crowd_overlay(width: u32, height: u32, out: &mut [u8], overlay: &WallCrowdOverlay) {
    let needed = (width as usize)
        .saturating_mul(height as usize)
        .saturating_mul(4);
    if width == 0 || height == 0 || out.len() < needed {
        return;
    }
    if overlay.cheer_intensity > 0.01 {
        draw_edge_glow(
            width,
            height,
            out,
            overlay.cheer_intensity,
            overlay.cheer_phase,
        );
    }
    if let Some(choices) = &overlay.choices {
        draw_choice_bar(width, height, out, choices, overlay);
    }
}

fn draw_edge_glow(width: u32, height: u32, out: &mut [u8], intensity: f32, phase: f32) {
    let w = width as usize;
    let h = height as usize;
    let pulse = 0.8 + 0.2 * phase.sin();
    let strength = (intensity * pulse).clamp(0.0, 1.0);
    let band = ((height as f32 * 0.032).round() as usize).clamp(2, 24);
    for y in 0..h {
        let dy = y.min(h.saturating_sub(1).saturating_sub(y));
        for x in 0..w {
            let dx = x.min(w.saturating_sub(1).saturating_sub(x));
            let d = dx.min(dy);
            if d >= band {
                continue;
            }
            let falloff = 1.0 - (d as f32 / band as f32);
            let gain = falloff * falloff * strength * 0.72;
            let idx = (y * w + x) * 4;
            for (c, glow_c) in CHEER_GLOW_RGB.into_iter().enumerate() {
                let sum = f32::from(out[idx + c]) + f32::from(glow_c) * gain;
                out[idx + c] = sum.round().min(255.0) as u8;
            }
        }
    }
}

fn draw_choice_bar(
    width: u32,
    height: u32,
    out: &mut [u8],
    choices: &[Choice; 2],
    overlay: &WallCrowdOverlay,
) {
    let w = width as i32;
    let h = height as i32;
    let bar_w = ((w as f32 * 0.36).round() as i32).clamp(80, w.saturating_sub(16).max(80));
    let bar_h = ((h as f32 * 0.022).round() as i32).clamp(4, 14);
    let x0 = (w - bar_w) / 2;
    let x1 = (x0 + bar_w).min(w);
    let y1 = (h - (h / 36).max(6)).max(bar_h + 2);
    let y0 = (y1 - bar_h).max(0);

    let left_rgb = choices[0].rgb.unwrap_or(DEFAULT_LEFT_RGB);
    let right_rgb = choices[1].rgb.unwrap_or(DEFAULT_RIGHT_RGB);
    let share = overlay.bar_share.clamp(0.05, 0.95);
    let split = x0 + ((x1 - x0) as f32 * share).round() as i32;

    // Dark backing plate behind bar and labels for legibility over lit surfaces.
    let plate_y0 = (y0 - (bar_h + 10)).max(0);
    fill_rect(
        width,
        height,
        out,
        x0 - 4,
        plate_y0,
        x1 + 4,
        y1 + 3,
        [0, 0, 0],
        0.78,
    );
    fill_rect(width, height, out, x0, y0, split, y1, left_rgb, 0.9);
    fill_rect(width, height, out, split, y0, x1, y1, right_rgb, 0.9);
    fill_rect(
        width,
        height,
        out,
        (split - 1).max(x0),
        y0 - 1,
        (split + 1).min(x1),
        y1 + 1,
        [255, 255, 255],
        0.95,
    );

    let scale = (height / 270).clamp(1, 3) as i32;
    let text_y = (y0 - (hud_font::ROWS as i32 * scale) - 3).max(2);
    let left_units = hud_font::layout(&choices[0].label).1;
    let right_units = hud_font::layout(&choices[1].label).1;
    let sec_txt = format!("{}s", overlay.seconds_left.max(0.0).ceil() as u32);
    let sec_units = hud_font::layout(&sec_txt).1;
    let mid_x = (x0 + x1 - sec_units * scale) / 2;
    let left_end = x0 + left_units * scale + 2 * scale;
    let right_x = (x1 - right_units * scale).max(left_end);
    draw_hud_text(
        width,
        height,
        out,
        x0,
        text_y,
        scale,
        &choices[0].label,
        left_rgb,
    );
    if mid_x >= left_end && mid_x + sec_units * scale + 2 * scale <= right_x {
        draw_hud_text(
            width,
            height,
            out,
            mid_x,
            text_y,
            scale,
            &sec_txt,
            [215, 225, 218],
        );
    }
    draw_hud_text(
        width,
        height,
        out,
        right_x,
        text_y,
        scale,
        &choices[1].label,
        right_rgb,
    );
}

#[allow(clippy::too_many_arguments)]
fn fill_rect(
    width: u32,
    height: u32,
    out: &mut [u8],
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    rgb: [u8; 3],
    alpha: f32,
) {
    let x0 = x0.clamp(0, width as i32);
    let x1 = x1.clamp(x0, width as i32);
    let y0 = y0.clamp(0, height as i32);
    let y1 = y1.clamp(y0, height as i32);
    let w = width as usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = (y as usize * w + x as usize) * 4;
            for (c, val) in rgb.into_iter().enumerate() {
                let old = f32::from(out[idx + c]);
                out[idx + c] = (old + (f32::from(val) - old) * alpha).round() as u8;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_hud_text(
    width: u32,
    height: u32,
    out: &mut [u8],
    left: i32,
    top: i32,
    scale: i32,
    text: &str,
    rgb: [u8; 3],
) {
    let (letters, _) = hud_font::layout(text);
    for (glyph, first, at) in letters {
        let gx = left + (at - first) * scale;
        for (row, &bits) in glyph.iter().enumerate() {
            for col in 0..hud_font::COLS {
                if bits & (1 << (4 - col)) != 0 {
                    let px = gx + col * scale;
                    let py = top + row as i32 * scale;
                    fill_rect(width, height, out, px, py, px + scale, py + scale, rgb, 1.0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tally_resolves_majority_tie_and_no_vote_fallbacks() {
        let empty = CrowdVoteTally {
            round_id: 1,
            votes: [0, 0],
            cheers: 0,
        };
        assert_eq!(empty.resolve(), CrowdDecision::NoVotes);
        assert_eq!(empty.resolve().winner_index(), None);
        assert!(empty.resolve().is_fallback());
        assert!((empty.share_first() - 0.5).abs() < 1e-6);

        let tie = CrowdVoteTally {
            round_id: 2,
            votes: [5, 5],
            cheers: 3,
        };
        assert_eq!(tie.resolve(), CrowdDecision::Tie);
        assert_eq!(tie.resolve().winner_index(), None);
        assert!(tie.resolve().is_fallback());
        assert!((tie.share_first() - 0.5).abs() < 1e-6);

        let first = CrowdVoteTally {
            round_id: 3,
            votes: [9, 3],
            cheers: 1,
        };
        assert_eq!(first.resolve(), CrowdDecision::First);
        assert_eq!(first.resolve().winner_index(), Some(0));
        assert!(!first.resolve().is_fallback());
        assert!((first.share_first() - 0.75).abs() < 1e-6);

        let second = CrowdVoteTally {
            round_id: 4,
            votes: [2, 8],
            cheers: 0,
        };
        assert_eq!(second.resolve(), CrowdDecision::Second);
        assert_eq!(second.resolve().winner_index(), Some(1));
    }

    #[test]
    fn cheer_glow_accumulates_clamps_and_decays_to_zero() {
        let mut glow = CheerGlow::default();
        assert!(!glow.is_active());
        glow.push_cheers(2);
        assert!(glow.is_active());
        assert_eq!(glow.total_cheers, 2);
        glow.push_cheers(50);
        assert!(glow.intensity <= 1.0);
        for _ in 0..40 {
            glow.step(0.05);
        }
        assert!(!glow.is_active());
        assert!(glow.intensity.abs() < 1e-6);
        glow.reset();
        assert_eq!(glow.total_cheers, 0);
    }

    #[test]
    fn overlay_draws_moving_bar_and_edge_glow_over_frame() {
        let mut buf = vec![0u8; 320 * 180 * 4];
        for px in buf.chunks_exact_mut(4) {
            px[3] = 255;
        }
        let overlay = WallCrowdOverlay {
            choices: Some([
                Choice::new("a", "FAST").with_rgb([232, 111, 44]),
                Choice::new("b", "SLOW").with_rgb([56, 189, 248]),
            ]),
            votes: [3, 1],
            bar_share: 0.75,
            seconds_left: 6.0,
            cheer_intensity: 0.9,
            cheer_phase: 1.0,
        };
        draw_crowd_overlay(320, 180, &mut buf, &overlay);
        // Top-left border pixel should glow warm gold from cheers.
        assert!(buf[0] > 40 && buf[1] > 30);
        // Bottom-center bar area should be lit by the bar.
        let bar_y = 180 - 6 - 2;
        let bar_idx = (bar_y * 320 + 160) * 4;
        assert!(buf[bar_idx] > 50 || buf[bar_idx + 2] > 50);
    }
}
