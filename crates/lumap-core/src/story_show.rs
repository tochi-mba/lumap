//! Pure story-arc planner for music-driven shows.
//!
//! Plans a whole song before placing cues or flashes, applying seven deterministic rules:
//! 1. One scene idea per song-part group; each return adds one element.
//! 2. Three colours per song from curated palettes; consecutive songs use different palettes.
//! 3. A budget keeping at most two thirds active until the last or loudest big part.
//! 4. A hush (darkness for one beat, or a full bar before the last big part) before a drop.
//! 5. Hits only on big-part downbeats and measured accents, capped safely against flashing.
//! 6. Transitions start early so fades finish right on the beat, with smooth easing.
//! 7. Parts longer than 16 bars receive one small change half way through.
//!
//! Reuses [`crate::song_parts::SongPart`] directly and never mutates existing cue defaults.

use crate::song_parts::{PartKind, SongPart};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Plain-English notice shown when a song had no detected parts and fell back to 8-bar chunks.
pub const NO_PARTS_NOTICE: &str =
    "lumap could not hear this song's parts, so it changes every 8 bars.";

/// Bars per chunk when a song has no detected parts.
pub const FALLBACK_BARS_PER_PART: usize = 8;

/// Minimum spacing (bars) between consecutive hushes (never twice in 8 bars).
pub const MIN_HUSH_GAP_BARS: usize = 8;

/// Minimum spacing (bars) between whole-room hits outside the peak.
pub const MIN_WHOLE_ROOM_HIT_GAP_BARS: usize = 4;

/// Flash-safety minimum time (seconds) between any two hits (at most three per second).
pub const MIN_HIT_GAP_SECS: f64 = 1.0 / 3.0;

/// Peak brightness ceiling for hits so drops never flash full blinding white.
pub const MAX_HIT_LEVEL: f32 = 0.92;

/// Part length threshold (bars) above which a small mid-part change is scheduled.
pub const LONG_PART_MID_CHANGE_BARS: usize = 16;

/// How a fade curve interpolates from `0.0` to `1.0`.
///
/// Defaults to [`Self::Linear`] so shows saved without an easing field play identically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FadeEase {
    /// Straight line interpolation (legacy default).
    #[default]
    Linear,
    /// Smooth cubic ease-in-out curve that avoids a hard snap at the dark end.
    Smooth,
}

impl FadeEase {
    /// Evaluates the curve at normalized progress `t` (clamped to `0.0..=1.0`).
    #[must_use]
    pub fn eval(self, t: f64) -> f64 {
        let x = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => x,
            Self::Smooth => x * x * (3.0 - 2.0 * x),
        }
    }
}

/// Three owner-facing mood choices controlling budget, hit count, and movement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StoryMood {
    /// Lower budget, fewer hits, slower movement.
    Calm,
    /// Balanced default: two-thirds budget until peak, natural hits.
    #[default]
    Lively,
    /// More energetic hits and movement while still saving headroom for the peak.
    Wild,
}

impl StoryMood {
    /// All three moods in display order.
    pub const ALL: [Self; 3] = [Self::Calm, Self::Lively, Self::Wild];

    /// Plain-English label shown in the soundtrack card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Calm => "Calm",
            Self::Lively => "Lively",
            Self::Wild => "Wild",
        }
    }

    /// Fraction of surfaces/headroom allowed outside the peak (`<= 2/3` by design).
    #[must_use]
    pub const fn non_peak_budget(self) -> f32 {
        match self {
            Self::Calm => 0.45,
            Self::Lively | Self::Wild => 2.0 / 3.0,
        }
    }

    /// Accent threshold (`0..=1`) required to place a non-downbeat hit.
    #[must_use]
    pub const fn accent_threshold(self) -> f32 {
        match self {
            Self::Calm => 0.85,
            Self::Lively => 0.65,
            Self::Wild => 0.45,
        }
    }

    /// Relative movement intensity (`0..=1`).
    #[must_use]
    pub const fn movement_scale(self) -> f32 {
        match self {
            Self::Calm => 0.35,
            Self::Lively => 0.70,
            Self::Wild => 1.0,
        }
    }
}

/// RGB colour triple in linear `0..=1` range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StoryColor {
    /// Red channel (`0..=1`).
    pub r: f32,
    /// Green channel (`0..=1`).
    pub g: f32,
    /// Blue channel (`0..=1`).
    pub b: f32,
}

impl StoryColor {
    /// Creates an RGB colour.
    #[must_use]
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }
}

/// Curated three-colour palette for one song.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoryPalette {
    /// Short human-readable palette name.
    pub name: &'static str,
    /// Primary, secondary, and accent colours.
    pub colors: [StoryColor; 3],
}

/// Small curated set of song palettes (each strictly three colours).
pub const PALETTES: [StoryPalette; 5] = [
    StoryPalette {
        name: "Ember & Slate",
        colors: [
            StoryColor::rgb(0.95, 0.38, 0.14),
            StoryColor::rgb(0.18, 0.25, 0.38),
            StoryColor::rgb(0.98, 0.82, 0.42),
        ],
    },
    StoryPalette {
        name: "Ocean & Coral",
        colors: [
            StoryColor::rgb(0.08, 0.56, 0.74),
            StoryColor::rgb(0.08, 0.18, 0.34),
            StoryColor::rgb(0.96, 0.44, 0.38),
        ],
    },
    StoryPalette {
        name: "Forest & Gold",
        colors: [
            StoryColor::rgb(0.14, 0.58, 0.36),
            StoryColor::rgb(0.10, 0.20, 0.16),
            StoryColor::rgb(0.94, 0.76, 0.24),
        ],
    },
    StoryPalette {
        name: "Plum & Ice",
        colors: [
            StoryColor::rgb(0.54, 0.22, 0.68),
            StoryColor::rgb(0.14, 0.12, 0.28),
            StoryColor::rgb(0.58, 0.88, 0.96),
        ],
    },
    StoryPalette {
        name: "Crimson & Silver",
        colors: [
            StoryColor::rgb(0.84, 0.18, 0.26),
            StoryColor::rgb(0.16, 0.16, 0.22),
            StoryColor::rgb(0.80, 0.84, 0.90),
        ],
    },
];

/// Selects a palette deterministically so consecutive songs never share the same palette.
#[must_use]
pub fn palette_for_song(song_index: usize, seed: u64) -> StoryPalette {
    let len = PALETTES.len();
    let base = (seed as usize).wrapping_rem(len);
    let idx = (base + song_index) % len;
    PALETTES[idx]
}

/// Derives the next seed for *Try another* deterministically.
#[must_use]
pub const fn next_seed(seed: u64) -> u64 {
    seed.wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407)
}

/// A brief window of darkness before a big part lands.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HushWindow {
    /// When darkness begins (seconds).
    pub start_secs: f64,
    /// When darkness ends and the big part hits (seconds).
    pub end_secs: f64,
    /// True when the hush spans a full bar (reserved for the last big part).
    pub full_bar: bool,
}

/// Planned transition timing ensuring fades finish right on the target beat.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FadeTiming {
    /// When the fade begins (seconds), pulled early by `fade_seconds`.
    pub start_secs: f64,
    /// When the fade finishes (seconds), matching the target beat.
    pub finish_secs: f64,
    /// Fade length in seconds (`0.0` for hard cuts).
    pub fade_seconds: f64,
    /// Interpolation curve ([`FadeEase::Linear`] for cuts and legacy cues).
    pub ease: FadeEase,
}

/// Computes early-start fade timing so a transition finishes exactly on `target_beat_secs`.
#[must_use]
pub fn plan_fade_on_beat(target_beat_secs: f64, fade_seconds: f64) -> FadeTiming {
    let target = if target_beat_secs.is_finite() {
        target_beat_secs.max(0.0)
    } else {
        0.0
    };
    let len = if fade_seconds.is_finite() {
        fade_seconds.max(0.0)
    } else {
        0.0
    };
    if len <= 1e-6 {
        return FadeTiming {
            start_secs: target,
            finish_secs: target,
            fade_seconds: 0.0,
            ease: FadeEase::Linear,
        };
    }
    FadeTiming {
        start_secs: (target - len).max(0.0),
        finish_secs: target,
        fade_seconds: len,
        ease: FadeEase::Smooth,
    }
}

/// One planned chapter in a [`StoryPlan`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterPlan {
    /// Sequential chapter index in the song.
    pub index: usize,
    /// Chapter start time (seconds).
    pub from: f64,
    /// Chapter end time (seconds).
    pub to: f64,
    /// First bar index overlapping this chapter.
    pub start_bar: usize,
    /// Exclusive last bar index overlapping this chapter.
    pub end_bar: usize,
    /// Musical character of the part.
    pub kind: PartKind,
    /// Group number shared by parts that sound alike.
    pub group: u16,
    /// Zero-based count of how many times this group has already appeared before.
    pub return_index: usize,
    /// Stable scene identifier shared by every part in `group`.
    pub scene_id: String,
    /// Song's three-colour palette (tinted across looks).
    pub colors: [StoryColor; 3],
    /// Maximum fraction of surfaces active during this chapter (`0..=1`).
    pub surface_budget: f32,
    /// Extra layers/elements added on returns of the same group.
    pub layers_added: usize,
    /// Relative movement strength (`0..=1`).
    pub movement: f32,
    /// True for the final or loudest big part (allowed to use the full budget).
    pub is_peak: bool,
    /// Optional darkness window immediately preceding this chapter.
    pub hush: Option<HushWindow>,
    /// Optional mid-chapter change bar when the chapter exceeds 16 bars.
    pub midpoint_bar: Option<usize>,
    /// Transition timing finishing on the chapter's first beat.
    pub transition: FadeTiming,
    /// When true, re-planning preserves this chapter's choices.
    pub locked: bool,
}

/// One scheduled hit of light on a big-part downbeat or measured accent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StoryHit {
    /// Time in seconds when the hit fires.
    pub time_secs: f64,
    /// Nearest bar index for strip display.
    pub bar_index: usize,
    /// Brightness multiplier capped at [`MAX_HIT_LEVEL`] (never full white).
    pub level: f32,
    /// True when the hit covers the whole room (rate-limited outside the peak).
    pub whole_room: bool,
    /// True when this hit lands directly out of a [`HushWindow`].
    pub after_hush: bool,
}

/// Input song description for [`plan_story_show`].
#[derive(Debug, Clone, PartialEq)]
pub struct StoryScore {
    /// Song index in the setlist (ensures adjacent songs pick different palettes).
    pub song_index: usize,
    /// Tempo in beats per minute (`0` defaults to `120` when computing beat length).
    pub bpm: f64,
    /// Beats per bar (usually `3` or `4`).
    pub beats_per_bar: f64,
    /// Song end time in seconds.
    pub song_end_secs: f64,
    /// Bar start timestamps in seconds (ascending).
    pub bars: Vec<f64>,
    /// Measured loudness/energy (`0..=1`) per bar.
    pub energy: Vec<f64>,
    /// Detected parts of the song; empty triggers the 8-bar fallback.
    pub parts: Vec<SongPart>,
    /// Optional measured accent timestamps and strengths (`0..=1`).
    pub accents: Vec<(f64, f32)>,
}

/// Complete deterministic plan produced for one song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryPlan {
    /// Seed used to build this plan.
    pub seed: u64,
    /// Owner mood used to shape budget, hits, and movement.
    pub mood: StoryMood,
    /// Selected three-colour palette name for the song.
    pub palette_name: String,
    /// Selected three-colour palette values for the song.
    pub palette_colors: [StoryColor; 3],
    /// True when no song parts were available and 8-bar fallback chunks were used.
    pub used_fallback_parts: bool,
    /// Optional plain-English note for the soundtrack card.
    pub notice: Option<String>,
    /// Ordered chapter entries.
    pub chapters: Vec<ChapterPlan>,
    /// Flash-safe scheduled hits.
    pub hits: Vec<StoryHit>,
}

/// Builds 8-bar fallback parts when a song has no detected structure.
#[must_use]
pub fn fallback_parts_every_8_bars(bars: &[f64], song_end_secs: f64) -> Vec<SongPart> {
    if bars.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut i = 0;
    let mut group: u16 = 0;
    while i < bars.len() {
        let from = bars[i].max(0.0);
        let next_i = (i + FALLBACK_BARS_PER_PART).min(bars.len());
        let to = if next_i < bars.len() {
            bars[next_i].max(from + 0.1)
        } else {
            song_end_secs.max(from + 0.1)
        };
        out.push(SongPart {
            from,
            to,
            group,
            kind: PartKind::Steady,
            sure: 0.0,
        });
        i = next_i;
        group = group.saturating_add(1);
    }
    out
}

/// Plans an entire song into chapters and flash-safe hits according to all seven rules.
#[must_use]
pub fn plan_story_show(score: &StoryScore, mood: StoryMood, seed: u64) -> StoryPlan {
    let used_fallback_parts = score.parts.is_empty();
    let parts = if used_fallback_parts {
        fallback_parts_every_8_bars(&score.bars, score.song_end_secs)
    } else {
        score.parts.clone()
    };
    let palette = palette_for_song(score.song_index, seed);
    let notice = used_fallback_parts.then(|| NO_PARTS_NOTICE.to_string());
    let (peak_idx, last_big_idx) = find_peak_and_last_big(&parts, &score.bars, &score.energy);
    let chapters = build_chapters(&parts, score, mood, palette, peak_idx, last_big_idx);
    let hits = build_hits(&chapters, score, mood);
    StoryPlan {
        seed,
        mood,
        palette_name: palette.name.to_string(),
        palette_colors: palette.colors,
        used_fallback_parts,
        notice,
        chapters,
        hits,
    }
}

fn find_peak_and_last_big(
    parts: &[SongPart],
    bars: &[f64],
    energy: &[f64],
) -> (Option<usize>, Option<usize>) {
    let mut last_big = None;
    let mut loudest_big = None;
    let mut best_energy = -1.0_f64;
    for (idx, part) in parts.iter().enumerate() {
        if part.kind != PartKind::Big {
            continue;
        }
        last_big = Some(idx);
        let (s, e) = bar_range(bars, part.from, part.to);
        let mean = mean_energy(energy, s, e);
        if mean >= best_energy {
            best_energy = mean;
            loudest_big = Some(idx);
        }
    }
    (last_big.or(loudest_big), last_big)
}

fn build_chapters(
    parts: &[SongPart],
    score: &StoryScore,
    mood: StoryMood,
    palette: StoryPalette,
    peak_idx: Option<usize>,
    last_big_idx: Option<usize>,
) -> Vec<ChapterPlan> {
    let mut seen_groups: BTreeMap<u16, usize> = BTreeMap::new();
    let mut last_hush_bar: Option<usize> = None;
    let bpm = if score.bpm.is_finite() && score.bpm > 10.0 {
        score.bpm
    } else {
        120.0
    };
    let beat_secs = 60.0 / bpm;
    let bar_secs = beat_secs * score.beats_per_bar.clamp(2.0, 8.0);
    let mut chapters = Vec::with_capacity(parts.len());

    for (idx, part) in parts.iter().enumerate() {
        let return_index = *seen_groups.get(&part.group).unwrap_or(&0);
        seen_groups.insert(part.group, return_index + 1);
        let (start_bar, end_bar) = bar_range(&score.bars, part.from, part.to);
        let bar_count = end_bar.saturating_sub(start_bar);
        let is_peak = peak_idx == Some(idx);
        let surface_budget = chapter_budget(part.kind, mood, is_peak, return_index);
        let movement = chapter_movement(part.kind, mood, is_peak);
        let hush = maybe_hush(
            parts,
            idx,
            start_bar,
            last_big_idx == Some(idx),
            beat_secs,
            bar_secs,
            &mut last_hush_bar,
        );
        let fade_len = chapter_fade_secs(part.kind, hush.is_some(), beat_secs);
        let midpoint_bar =
            (bar_count > LONG_PART_MID_CHANGE_BARS).then_some(start_bar + bar_count / 2);

        chapters.push(ChapterPlan {
            index: idx,
            from: part.from,
            to: part.to,
            start_bar,
            end_bar,
            kind: part.kind,
            group: part.group,
            return_index,
            scene_id: format!("scene-group-{}", part.group),
            colors: palette.colors,
            surface_budget,
            layers_added: return_index,
            movement,
            is_peak,
            hush,
            midpoint_bar,
            transition: plan_fade_on_beat(part.from, fade_len),
            locked: false,
        });
    }
    chapters
}

fn chapter_budget(kind: PartKind, mood: StoryMood, is_peak: bool, return_index: usize) -> f32 {
    if is_peak {
        return 1.0;
    }
    let cap = mood.non_peak_budget().min(2.0 / 3.0);
    let base = match kind {
        PartKind::Start | PartKind::End => 0.30,
        PartKind::Quiet | PartKind::Break => 0.35,
        PartKind::Steady => 0.50,
        PartKind::Rising => 0.58,
        PartKind::Big => cap,
    };
    let bump = (return_index.min(3) as f32) * 0.05;
    (base + bump).min(cap)
}

fn chapter_movement(kind: PartKind, mood: StoryMood, is_peak: bool) -> f32 {
    let base = match kind {
        PartKind::Start | PartKind::End => 0.25,
        PartKind::Quiet | PartKind::Break => 0.35,
        PartKind::Steady => 0.55,
        PartKind::Rising => 0.78,
        PartKind::Big if is_peak => 1.0,
        PartKind::Big => 0.85,
    };
    (base * mood.movement_scale()).clamp(0.0, 1.0)
}

fn chapter_fade_secs(kind: PartKind, has_hush: bool, beat_secs: f64) -> f64 {
    if has_hush {
        return 0.0;
    }
    match kind {
        PartKind::Big => 0.0,
        PartKind::Rising => beat_secs,
        PartKind::Start | PartKind::Quiet | PartKind::Break => beat_secs * 4.0,
        PartKind::Steady | PartKind::End => beat_secs * 2.0,
    }
}

fn maybe_hush(
    parts: &[SongPart],
    idx: usize,
    start_bar: usize,
    is_last_big: bool,
    beat_secs: f64,
    bar_secs: f64,
    last_hush_bar: &mut Option<usize>,
) -> Option<HushWindow> {
    if idx == 0 || parts[idx].kind != PartKind::Big {
        return None;
    }
    let follows_rise = parts[idx - 1].kind == PartKind::Rising;
    if !follows_rise && !is_last_big {
        return None;
    }
    if let Some(prev) = *last_hush_bar {
        if start_bar.saturating_sub(prev) < MIN_HUSH_GAP_BARS {
            return None;
        }
    }
    let dur = if is_last_big { bar_secs } else { beat_secs };
    let end_secs = parts[idx].from.max(0.0);
    let start_secs = (end_secs - dur).max(0.0);
    if end_secs - start_secs <= 1e-6 {
        return None;
    }
    *last_hush_bar = Some(start_bar);
    Some(HushWindow {
        start_secs,
        end_secs,
        full_bar: is_last_big,
    })
}

fn build_hits(chapters: &[ChapterPlan], score: &StoryScore, mood: StoryMood) -> Vec<StoryHit> {
    let mut candidates: Vec<StoryHit> = Vec::new();
    for ch in chapters {
        if ch.kind == PartKind::Big {
            let level = if ch.is_peak {
                MAX_HIT_LEVEL
            } else {
                0.78_f32.min(MAX_HIT_LEVEL)
            };
            candidates.push(StoryHit {
                time_secs: ch.from,
                bar_index: ch.start_bar,
                level,
                whole_room: true,
                after_hush: ch.hush.is_some(),
            });
        }
    }
    let thresh = mood.accent_threshold();
    for &(time_secs, strength) in &score.accents {
        if !time_secs.is_finite() || !strength.is_finite() || strength < thresh {
            continue;
        }
        let ch = chapter_at(chapters, time_secs);
        let in_hush = ch
            .and_then(|c| c.hush)
            .is_some_and(|h| time_secs >= h.start_secs - 1e-6 && time_secs < h.end_secs - 1e-6);
        if in_hush {
            continue;
        }
        let is_peak = ch.is_some_and(|c| c.is_peak);
        candidates.push(StoryHit {
            time_secs: time_secs.max(0.0),
            bar_index: nearest_bar(&score.bars, time_secs),
            level: (strength * MAX_HIT_LEVEL).clamp(0.15, MAX_HIT_LEVEL),
            whole_room: is_peak && strength >= 0.8,
            after_hush: false,
        });
    }
    candidates.sort_by(|a, b| a.time_secs.total_cmp(&b.time_secs));
    filter_hits_safe(candidates, chapters)
}

fn filter_hits_safe(candidates: Vec<StoryHit>, chapters: &[ChapterPlan]) -> Vec<StoryHit> {
    let mut out: Vec<StoryHit> = Vec::new();
    let mut last_whole_room_bar: Option<usize> = None;
    for hit in candidates {
        if let Some(prev) = out.last() {
            if hit.time_secs - prev.time_secs < MIN_HIT_GAP_SECS - 1e-6 {
                continue;
            }
        }
        let in_peak = chapter_at(chapters, hit.time_secs).is_some_and(|c| c.is_peak);
        if hit.whole_room && !in_peak {
            if let Some(prev_bar) = last_whole_room_bar {
                if hit.bar_index.saturating_sub(prev_bar) < MIN_WHOLE_ROOM_HIT_GAP_BARS {
                    continue;
                }
            }
            last_whole_room_bar = Some(hit.bar_index);
        }
        out.push(hit);
    }
    out
}

fn chapter_at(chapters: &[ChapterPlan], time_secs: f64) -> Option<&ChapterPlan> {
    chapters
        .iter()
        .find(|c| time_secs >= c.from - 1e-6 && time_secs < c.to - 1e-6)
}

fn bar_range(bars: &[f64], from: f64, to: f64) -> (usize, usize) {
    if bars.is_empty() {
        return (0, 0);
    }
    let start = bars.partition_point(|&b| b < from - 1e-3);
    let end = bars.partition_point(|&b| b < to - 1e-3).max(start);
    (start.min(bars.len() - 1), end.min(bars.len()))
}

fn nearest_bar(bars: &[f64], time_secs: f64) -> usize {
    if bars.is_empty() {
        return 0;
    }
    let idx = bars.partition_point(|&b| b < time_secs);
    if idx == 0 {
        0
    } else if idx >= bars.len() {
        bars.len() - 1
    } else if (bars[idx] - time_secs).abs() < (time_secs - bars[idx - 1]).abs() {
        idx
    } else {
        idx - 1
    }
}

fn mean_energy(energy: &[f64], start: usize, end: usize) -> f64 {
    if energy.is_empty() || start >= energy.len() {
        return 0.0;
    }
    let stop = end.min(energy.len()).max(start + 1);
    let slice = &energy[start..stop];
    let sum: f64 = slice.iter().copied().filter(|v| v.is_finite()).sum();
    sum / (slice.len() as f64)
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    fn made_bars(count: usize, bpm: f64) -> Vec<f64> {
        let bar_secs = 4.0 * 60.0 / bpm;
        (0..count).map(|i| (i as f64) * bar_secs).collect()
    }

    fn made_score() -> StoryScore {
        let bpm = 120.0;
        let bar_secs = 2.0;
        let bars = made_bars(48, bpm);
        let energy = vec![0.5; 48];
        let parts = vec![
            SongPart {
                from: 0.0,
                to: 16.0 * bar_secs,
                group: 0,
                kind: PartKind::Quiet,
                sure: 0.9,
            },
            SongPart {
                from: 16.0 * bar_secs,
                to: 20.0 * bar_secs,
                group: 1,
                kind: PartKind::Rising,
                sure: 0.9,
            },
            SongPart {
                from: 20.0 * bar_secs,
                to: 28.0 * bar_secs,
                group: 2,
                kind: PartKind::Big,
                sure: 0.95,
            },
            SongPart {
                from: 28.0 * bar_secs,
                to: 32.0 * bar_secs,
                group: 0,
                kind: PartKind::Quiet,
                sure: 0.8,
            },
            SongPart {
                from: 32.0 * bar_secs,
                to: 36.0 * bar_secs,
                group: 1,
                kind: PartKind::Rising,
                sure: 0.9,
            },
            SongPart {
                from: 36.0 * bar_secs,
                to: 48.0 * bar_secs,
                group: 2,
                kind: PartKind::Big,
                sure: 0.95,
            },
        ];
        StoryScore {
            song_index: 0,
            bpm,
            beats_per_bar: 4.0,
            song_end_secs: 48.0 * bar_secs,
            bars,
            energy,
            parts,
            accents: vec![
                (40.1, 0.9),
                (40.2, 0.9), // too close to 40.1 (flash safety)
                (50.0, 0.5),
                (60.0, 0.72),
                (80.0, 0.92),
            ],
        }
    }

    #[test]
    fn rule1_same_group_shares_scene_and_adds_element_on_return() {
        let plan = plan_story_show(&made_score(), StoryMood::Lively, 42);
        assert_eq!(plan.chapters[0].scene_id, plan.chapters[3].scene_id);
        assert_eq!(plan.chapters[2].scene_id, plan.chapters[5].scene_id);
        assert_eq!(plan.chapters[0].layers_added, 0);
        assert_eq!(plan.chapters[3].layers_added, 1);
        assert_eq!(plan.chapters[2].layers_added, 0);
        assert_eq!(plan.chapters[5].layers_added, 1);
    }

    #[test]
    fn rule2_three_colours_and_next_song_picks_different_palette() {
        let p0 = palette_for_song(0, 7);
        let p1 = palette_for_song(1, 7);
        assert_eq!(p0.colors.len(), 3);
        assert_ne!(p0.name, p1.name);
        let plan = plan_story_show(&made_score(), StoryMood::Lively, 7);
        for ch in &plan.chapters {
            assert_eq!(ch.colors, plan.palette_colors);
        }
    }

    #[test]
    fn rule3_budget_capped_at_two_thirds_until_peak() {
        let plan = plan_story_show(&made_score(), StoryMood::Lively, 1);
        for ch in &plan.chapters {
            if ch.is_peak {
                assert_eq!(ch.surface_budget, 1.0);
            } else {
                assert!(
                    ch.surface_budget <= 2.0 / 3.0 + 1e-6,
                    "budget too high: {}",
                    ch.surface_budget
                );
            }
        }
    }

    #[test]
    fn rule4_hush_precedes_big_parts_with_full_bar_on_last() {
        let plan = plan_story_show(&made_score(), StoryMood::Lively, 1);
        let first_big = &plan.chapters[2];
        let last_big = &plan.chapters[5];
        let h1 = first_big.hush;
        let h2 = last_big.hush;
        assert!(h1.is_some());
        assert!(h2.is_some());
        if let Some(h) = h1 {
            assert!(!h.full_bar);
            assert!((h.end_secs - h.start_secs - 0.5).abs() < 1e-6);
        }
        if let Some(h) = h2 {
            assert!(h.full_bar);
            assert!((h.end_secs - h.start_secs - 2.0).abs() < 1e-6);
        }
    }

    #[test]
    fn rule5_hits_never_full_white_and_respect_flash_gap_at_180_bpm() {
        let mut score = made_score();
        score.bpm = 180.0;
        score.bars = made_bars(48, 180.0);
        let plan = plan_story_show(&score, StoryMood::Wild, 9);
        assert!(!plan.hits.is_empty());
        for h in &plan.hits {
            assert!(h.level <= MAX_HIT_LEVEL);
            assert!(h.level < 1.0);
        }
        for pair in plan.hits.windows(2) {
            assert!(
                pair[1].time_secs - pair[0].time_secs >= MIN_HIT_GAP_SECS - 1e-6,
                "hits too close: {:?} vs {:?}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn rule6_fades_finish_on_the_beat_and_linear_default_unchanged() {
        let timing = plan_fade_on_beat(16.0, 2.0);
        assert_eq!(timing.start_secs, 14.0);
        assert_eq!(timing.finish_secs, 16.0);
        assert_eq!(timing.ease, FadeEase::Smooth);

        let cut = plan_fade_on_beat(16.0, 0.0);
        assert_eq!(cut.start_secs, 16.0);
        assert_eq!(cut.ease, FadeEase::Linear);

        assert_eq!(FadeEase::default(), FadeEase::Linear);
        assert!((FadeEase::Linear.eval(0.25) - 0.25).abs() < 1e-9);
        assert!(FadeEase::Smooth.eval(0.25) < 0.25);
        assert!((FadeEase::Smooth.eval(0.5) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn rule7_long_part_midpoint_moods_and_seed_determinism() {
        let mut long_score = made_score();
        long_score.parts[0].to = 40.0; // 20 bars (> 16)
        let calm = plan_story_show(&long_score, StoryMood::Calm, 55);
        let wild = plan_story_show(&long_score, StoryMood::Wild, 55);
        let wild_again = plan_story_show(&long_score, StoryMood::Wild, 55);
        let wild_other = plan_story_show(&long_score, StoryMood::Wild, next_seed(55));

        assert!(calm.chapters[0].midpoint_bar.is_some());
        assert_eq!(wild, wild_again);
        assert_ne!(wild.seed, wild_other.seed);
        assert!(wild.hits.len() >= calm.hits.len());
    }

    #[test]
    fn missing_parts_falls_back_to_eight_bar_chunks_with_exact_notice() {
        let mut score = made_score();
        score.parts.clear();
        let plan = plan_story_show(&score, StoryMood::Lively, 3);
        assert!(plan.used_fallback_parts);
        assert_eq!(
            plan.notice.as_deref(),
            Some("lumap could not hear this song's parts, so it changes every 8 bars.")
        );
        assert_eq!(plan.chapters.len(), 6);
    }
}
