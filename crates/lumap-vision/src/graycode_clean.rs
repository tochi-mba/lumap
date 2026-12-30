//! Response-curve fitting, two-round per-pair camera-slide correction, and clean linear-light
//! RGB photo accumulation for [`super::Decoder`], plus direct-light axis decoding moved out of
//! `graycode.rs` to stay below the file-size cap.

use super::{balance, direct, gray_to_bin, Axis, AxisReading, GrayCode};
use crate::exposure::clean::{CleanPhotoBuilder, CleanResult};
use crate::exposure::response::{fit_response_with_noise, CameraResponse};
use crate::shift::steady::{
    evidence_a_from_pair, evidence_b_from_pair, evidence_b_split_pair, fit_and_validate_pair,
    jump_clearance_mask, should_split_pair, NodeObservation, SlideField, SteadyOutcome,
    StripePairRef, MIN_JUMP_CLEARANCE_PX, NODE_SPACING_PX, STEADY_COPY, UNSAFE_COPY,
};
use crate::{Gray, Rgba};

/// Minimum shift difference (camera px) required for Round 2 Evidence A+B to trigger a re-decode.
const ROUND2_MIN_DELTA_PX: f64 = 0.02;
/// Maximum plausible slide gap accepted from one stripe edge crossing (camera px).
const MAX_EDGE_GAP_PX: f64 = 2.5;

/// Outcome classification for per-pair camera slide correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteadyStatus {
    /// Camera was steady; no correction needed.
    Steady,
    /// At least one stripe pair slide was measured and safely undone.
    Corrected,
    /// Slide was detected, but held-out validation did not improve enough to trust it.
    Unsafe,
}

/// Summary of per-pair picture-steadying performed during [`super::Decoder::finish`].
#[derive(Debug, Clone, PartialEq)]
pub struct SteadySummary {
    /// Overall steadying verdict.
    pub status: SteadyStatus,
    /// Number of stripe pairs checked.
    pub pairs_checked: usize,
    /// Number of stripe pairs corrected with a validated slide field.
    pub pairs_corrected: usize,
    /// Number of stripe pairs split into separate pattern and inverse fields (> 0.2 px apart).
    pub pairs_split: usize,
    /// Number of decode rounds run (`1` when Round 2 was not needed, `2` when re-decoded).
    pub rounds: usize,
    /// Total Evidence A stripe-edge observations gathered in Round 2.
    pub evidence_a_edges: usize,
    /// Largest node shift magnitude across corrected pairs (camera pixels).
    pub max_shift_px: f64,
    /// Mean held-out RMS error before correction (camera pixels).
    pub rms_before_px: f64,
    /// Mean held-out RMS error after correction (camera pixels).
    pub rms_after_px: f64,
    /// Accepted field size (max node shift, camera px) for each checked pair in projection order.
    pub pair_shifts_px: Vec<f64>,
    /// Plain detail line when not corrected ([`STEADY_COPY`] or [`UNSAFE_COPY`]).
    pub detail: Option<&'static str>,
}

/// Accepted slide field(s) for one stripe pair.
#[derive(Debug, Clone)]
pub(super) enum PairField {
    /// Pair was steady or rejected safely; photos left untouched.
    None,
    /// Both pattern and inverse share one smooth field.
    Single(SlideField),
    /// Pattern and inverse diverged by over 0.2 px and use separate smooth fields.
    Split {
        pattern: SlideField,
        inverse: SlideField,
    },
}

impl PairField {
    fn is_applied(&self) -> bool {
        !matches!(self, Self::None)
    }

    fn is_split(&self) -> bool {
        matches!(self, Self::Split { .. })
    }

    fn max_shift(&self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Single(f) => f.max_shift(),
            Self::Split { pattern, inverse } => pattern.max_shift().max(inverse.max_shift()),
        }
    }

    fn max_delta_from(&self, other: &SlideField) -> f64 {
        match self {
            Self::None => other.max_shift(),
            Self::Single(prev) => field_max_delta(prev, other),
            Self::Split { .. } => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PairMeta {
    slot: usize,
    axis: u8,
    bit: u32,
    axis_size: u32,
    balance_fold: Option<u32>,
}

#[derive(Debug, Clone, Copy, Default)]
struct PairOutcomeStats {
    checked: bool,
    corrected: bool,
    unsafe_pair: bool,
    rms_before: f64,
    rms_after: f64,
    ev_a_edges: usize,
}

/// Tracks lazy unwarped originals, cached Evidence B observations, and validated per-pair slide
/// fields across the two-round steadying loop tied to the white photo frame.
pub(super) struct SteadyState<'a> {
    cw: u32,
    ch: u32,
    white_f32: &'a [f32],
    black_f32: &'a [f32],
    pairs: Vec<PairMeta>,
    ev_b_cache: Vec<Vec<NodeObservation>>,
    orig_frames: Vec<(Option<Vec<f32>>, Option<Vec<f32>>)>,
    fields: Vec<PairField>,
    stats: Vec<PairOutcomeStats>,
}

impl<'a> SteadyState<'a> {
    pub(super) fn new(
        code: &GrayCode,
        cw: u32,
        ch: u32,
        white_f32: &'a [f32],
        black_f32: &'a [f32],
    ) -> Self {
        let n = (cw as usize).saturating_mul(ch as usize);
        let pairs = if cw < 12 || ch < 12 || white_f32.len() != n || black_f32.len() != n {
            Vec::new()
        } else {
            pair_metas(code)
        };
        let count = pairs.len();
        Self {
            cw,
            ch,
            white_f32,
            black_f32,
            pairs,
            ev_b_cache: vec![Vec::new(); count],
            orig_frames: vec![(None, None); count],
            fields: vec![PairField::None; count],
            stats: vec![PairOutcomeStats::default(); count],
        }
    }

    /// Round 1: Evidence B (room texture in `P_k/g + Q_k/h` vs `white + black`) plus mid-pair
    /// split check (> 0.2 px) before the first decode pass.
    pub(super) fn round_b(&mut self, photos_f32: &mut [Option<Vec<f32>>]) {
        if self.pairs.is_empty() {
            return;
        }
        let n = self.cw as usize * self.ch as usize;
        let reference: Vec<f32> = self
            .white_f32
            .iter()
            .zip(self.black_f32)
            .map(|(&w, &b)| w + b)
            .collect();
        let mut sum_pq = vec![0.0_f32; n];
        for idx in 0..self.pairs.len() {
            let meta = self.pairs[idx];
            let (Some(p), Some(q)) = (
                photos_f32.get(meta.slot).and_then(Option::as_ref),
                photos_f32.get(meta.slot + 1).and_then(Option::as_ref),
            ) else {
                continue;
            };
            if p.len() != n || q.len() != n {
                continue;
            }
            for i in 0..n {
                sum_pq[i] = p[i] + q[i];
            }
            let ev_b = evidence_b_from_pair(&sum_pq, &reference, self.cw, self.ch, NODE_SPACING_PX);
            self.ev_b_cache[idx] = ev_b;
            if self.try_split_pair(idx, meta, photos_f32) {
                continue;
            }
            if self.ev_b_cache[idx].is_empty() {
                continue;
            }
            let outcome = fit_and_validate_pair(self.cw, self.ch, &[], &self.ev_b_cache[idx]);
            self.apply_single_outcome(idx, meta.slot, photos_f32, outcome, 0);
        }
    }

    /// Round 2: Evidence A (stripe zero-crossings >= 8 camera px from depth jumps, leave-one-pair-
    /// out plane) solved jointly with cached Evidence B on the unwarped original frames.
    /// Returns `true` when any pair's accepted field changed enough to warrant a second decode.
    pub(super) fn round_ab(
        &mut self,
        photos_f32: &mut [Option<Vec<f32>>],
        proj: &[[f32; 2]],
        noise: f32,
    ) -> bool {
        if self.pairs.is_empty() || proj.len() != self.cw as usize * self.ch as usize {
            return false;
        }
        let clear = jump_clearance_mask(proj, self.cw, self.ch, MIN_JUMP_CLEARANCE_PX);
        let min_diff = (4.0 * noise).max(6.0);
        let mut changed = false;
        for idx in 0..self.pairs.len() {
            let meta = self.pairs[idx];
            if meta.bit == 0 {
                continue;
            }
            let ev_a = self.extract_ev_a(idx, meta, photos_f32, proj, &clear, min_diff);
            if ev_a.is_empty() {
                continue;
            }
            self.stats[idx].ev_a_edges = ev_a.len();
            if self.fields[idx].is_split() {
                continue;
            }
            let outcome = fit_and_validate_pair(self.cw, self.ch, &ev_a, &self.ev_b_cache[idx]);
            let delta = match &outcome {
                SteadyOutcome::Corrected { field, .. } => self.fields[idx].max_delta_from(field),
                SteadyOutcome::Steady { .. } | SteadyOutcome::Unsafe { .. } => 0.0,
            };
            if self.fields[idx].is_applied() && delta <= ROUND2_MIN_DELTA_PX {
                continue;
            }
            if self.apply_single_outcome(idx, meta.slot, photos_f32, outcome, ev_a.len())
                && delta > ROUND2_MIN_DELTA_PX
            {
                changed = true;
            }
        }
        changed
    }

    pub(super) fn field_for_slot(&self, slot: usize) -> Option<&PairField> {
        let pos = self.pairs.iter().position(|m| m.slot == slot)?;
        let f = &self.fields[pos];
        f.is_applied().then_some(f)
    }

    pub(super) fn summary(&self, rounds: usize) -> Option<SteadySummary> {
        let (mut checked, mut corrected, mut split, mut unsafe_pairs) = (0usize, 0, 0, 0);
        let (mut max_shift, mut before_sum, mut after_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
        let mut ev_a_edges = 0usize;
        let mut pair_shifts_px = Vec::new();
        for (st, field) in self.stats.iter().zip(&self.fields) {
            if !st.checked {
                continue;
            }
            checked += 1;
            before_sum += st.rms_before;
            after_sum += st.rms_after;
            ev_a_edges += st.ev_a_edges;
            let shift = field.max_shift();
            pair_shifts_px.push(shift);
            max_shift = max_shift.max(shift);
            if st.corrected {
                corrected += 1;
            } else if st.unsafe_pair {
                unsafe_pairs += 1;
            }
            if field.is_split() {
                split += 1;
            }
        }
        if checked == 0 {
            return None;
        }
        let (status, detail) = if corrected > 0 {
            (SteadyStatus::Corrected, None)
        } else if unsafe_pairs > 0 {
            (SteadyStatus::Unsafe, Some(UNSAFE_COPY))
        } else {
            (SteadyStatus::Steady, Some(STEADY_COPY))
        };
        Some(SteadySummary {
            status,
            pairs_checked: checked,
            pairs_corrected: corrected,
            pairs_split: split,
            rounds,
            evidence_a_edges: ev_a_edges,
            max_shift_px: max_shift,
            rms_before_px: before_sum / checked as f64,
            rms_after_px: after_sum / checked as f64,
            pair_shifts_px,
            detail,
        })
    }

    fn try_split_pair(
        &mut self,
        idx: usize,
        meta: PairMeta,
        photos_f32: &mut [Option<Vec<f32>>],
    ) -> bool {
        if meta.bit < 2 {
            return false;
        }
        let (Some(p), Some(q)) = (
            photos_f32.get(meta.slot).and_then(Option::as_ref),
            photos_f32.get(meta.slot + 1).and_then(Option::as_ref),
        ) else {
            return false;
        };
        let (ev_p, ev_q) = evidence_b_split_pair(
            p,
            q,
            self.white_f32,
            self.black_f32,
            self.cw,
            self.ch,
            NODE_SPACING_PX,
        );
        if !should_split_pair(&ev_p, &ev_q) {
            return false;
        }
        let out_p = fit_and_validate_pair(self.cw, self.ch, &[], &ev_p);
        let out_q = fit_and_validate_pair(self.cw, self.ch, &[], &ev_q);
        if !out_p.applied() && !out_q.applied() {
            return false;
        }
        let (fp, fq) = (out_p.field().clone(), out_q.field().clone());
        let (bp, ap) = outcome_rms(&out_p);
        let (bq, aq) = outcome_rms(&out_q);
        self.stash_orig(idx, meta.slot, photos_f32);
        if out_p.applied() {
            if let (Some(op), Some(dst)) = (
                self.orig_frames[idx].0.as_deref(),
                photos_f32.get_mut(meta.slot),
            ) {
                *dst = Some(fp.warp_f32(op));
            }
        }
        if out_q.applied() {
            if let (Some(oq), Some(dst)) = (
                self.orig_frames[idx].1.as_deref(),
                photos_f32.get_mut(meta.slot + 1),
            ) {
                *dst = Some(fq.warp_f32(oq));
            }
        }
        self.fields[idx] = PairField::Split {
            pattern: fp,
            inverse: fq,
        };
        self.stats[idx] = PairOutcomeStats {
            checked: true,
            corrected: true,
            unsafe_pair: false,
            rms_before: 0.5 * (bp + bq),
            rms_after: 0.5 * (ap + aq),
            ev_a_edges: 0,
        };
        true
    }

    fn apply_single_outcome(
        &mut self,
        idx: usize,
        slot: usize,
        photos_f32: &mut [Option<Vec<f32>>],
        outcome: SteadyOutcome,
        ev_a_edges: usize,
    ) -> bool {
        match outcome {
            SteadyOutcome::Steady { rms_before, .. } => {
                if !self.fields[idx].is_applied() {
                    self.stats[idx] = PairOutcomeStats {
                        checked: true,
                        corrected: false,
                        unsafe_pair: false,
                        rms_before,
                        rms_after: rms_before,
                        ev_a_edges,
                    };
                }
                false
            }
            SteadyOutcome::Corrected {
                field,
                rms_before,
                rms_after,
                ..
            } => {
                self.stash_orig(idx, slot, photos_f32);
                if let (Some(op), Some(dst)) =
                    (self.orig_frames[idx].0.as_deref(), photos_f32.get_mut(slot))
                {
                    *dst = Some(field.warp_f32(op));
                }
                if let (Some(oq), Some(dst)) = (
                    self.orig_frames[idx].1.as_deref(),
                    photos_f32.get_mut(slot + 1),
                ) {
                    *dst = Some(field.warp_f32(oq));
                }
                self.fields[idx] = PairField::Single(field);
                self.stats[idx] = PairOutcomeStats {
                    checked: true,
                    corrected: true,
                    unsafe_pair: false,
                    rms_before,
                    rms_after,
                    ev_a_edges,
                };
                true
            }
            SteadyOutcome::Unsafe {
                rms_before,
                rms_after,
                ..
            } => {
                if !self.fields[idx].is_applied() {
                    self.stats[idx] = PairOutcomeStats {
                        checked: true,
                        corrected: false,
                        unsafe_pair: true,
                        rms_before,
                        rms_after,
                        ev_a_edges,
                    };
                }
                false
            }
        }
    }

    fn extract_ev_a(
        &self,
        idx: usize,
        meta: PairMeta,
        photos_f32: &[Option<Vec<f32>>],
        proj: &[[f32; 2]],
        clear: &[bool],
        min_diff: f32,
    ) -> Vec<crate::shift::steady::EdgeEvidence> {
        let p = self.orig_frames[idx]
            .0
            .as_deref()
            .or_else(|| photos_f32.get(meta.slot).and_then(Option::as_deref));
        let q = self.orig_frames[idx]
            .1
            .as_deref()
            .or_else(|| photos_f32.get(meta.slot + 1).and_then(Option::as_deref));
        let (Some(p), Some(q)) = (p, q) else {
            return Vec::new();
        };
        let pair_ref = StripePairRef {
            p,
            q,
            axis: meta.axis,
            bit: meta.bit,
            axis_size: meta.axis_size,
            balance_fold: meta.balance_fold,
            min_diff,
            max_gap_px: MAX_EDGE_GAP_PX,
        };
        evidence_a_from_pair(&pair_ref, proj, clear, self.cw, self.ch)
    }

    fn stash_orig(&mut self, idx: usize, slot: usize, photos_f32: &[Option<Vec<f32>>]) {
        if self.orig_frames[idx].0.is_none() {
            self.orig_frames[idx].0 = photos_f32.get(slot).and_then(Clone::clone);
        }
        if self.orig_frames[idx].1.is_none() {
            self.orig_frames[idx].1 = photos_f32.get(slot + 1).and_then(Clone::clone);
        }
    }
}

/// Convenience entry point running Round 1 (Evidence B) slide estimation and warping in place.
#[cfg(test)]
pub(super) fn steady_and_warp(
    code: &GrayCode,
    cw: u32,
    ch: u32,
    photos_f32: &mut [Option<Vec<f32>>],
    white_f32: &[f32],
    black_f32: &[f32],
) -> Option<SteadySummary> {
    let mut state = SteadyState::new(code, cw, ch, white_f32, black_f32);
    state.round_b(photos_f32);
    state.summary(1)
}

/// Fits the camera response curve from the scan's photos and, when colour stripe frames were
/// supplied via [`super::Decoder::add_color`], accumulates one clean linear-light 16-bit RGB photo
/// aligned by the accepted slide fields.
pub(super) fn compute(
    code: &GrayCode,
    cw: u32,
    ch: u32,
    photos: &[Option<Gray>],
    color_photos: &[Option<Rgba>],
    gains: &[f64],
    steady: Option<&SteadyState<'_>>,
    noise: f32,
) -> (Option<CameraResponse>, Option<CleanResult>) {
    let (Some(white), Some(black)) = (
        photos.first().and_then(Option::as_ref),
        photos.get(1).and_then(Option::as_ref),
    ) else {
        return (None, None);
    };
    let pairs = stripe_pairs(code);
    if pairs.is_empty() {
        return (None, None);
    }
    let Some((resp_slot, _)) = pick_response_pair(&pairs, photos) else {
        return (None, None);
    };
    let (Some(p_gray), Some(q_gray)) = (
        photos.get(resp_slot).and_then(Option::as_ref),
        photos.get(resp_slot + 1).and_then(Option::as_ref),
    ) else {
        return (None, None);
    };
    let g_at = |slot: usize| gains.get(slot).copied().unwrap_or(1.0);
    let response = fit_response_with_noise(
        p_gray,
        q_gray,
        white,
        black,
        (g_at(resp_slot), g_at(resp_slot + 1), g_at(0), g_at(1)),
        noise,
    );
    let has_color_pair = pairs.iter().any(|&(slot, _)| {
        color_photos.get(slot).and_then(Option::as_ref).is_some()
            && color_photos
                .get(slot + 1)
                .and_then(Option::as_ref)
                .is_some()
    });
    if !has_color_pair {
        return (Some(response), None);
    }
    let mut builder = CleanPhotoBuilder::new(cw, ch);
    for (slot, stripe_px) in pairs {
        let (Some(p_rgb), Some(q_rgb)) = (
            color_photos.get(slot).and_then(Option::as_ref),
            color_photos.get(slot + 1).and_then(Option::as_ref),
        ) else {
            continue;
        };
        let (wp, wq) = match steady.and_then(|s| s.field_for_slot(slot)) {
            Some(PairField::Single(f)) => (Some(warp_rgba(p_rgb, f)), Some(warp_rgba(q_rgb, f))),
            Some(PairField::Split { pattern, inverse }) => (
                Some(warp_rgba(p_rgb, pattern)),
                Some(warp_rgba(q_rgb, inverse)),
            ),
            Some(PairField::None) | None => (None, None),
        };
        let _ = builder.push_pair(
            wp.as_ref().unwrap_or(p_rgb),
            wq.as_ref().unwrap_or(q_rgb),
            g_at(slot),
            g_at(slot + 1),
            stripe_px,
            &response,
            None,
        );
    }
    (Some(response), Some(builder.finish()))
}

fn warp_rgba(src: &Rgba, field: &SlideField) -> Rgba {
    let (w, h) = (src.width, src.height);
    if w == 0 || h == 0 || w != field.width || h != field.height || !src.is_consistent() {
        return src.clone();
    }
    let max_x = f64::from(w - 1);
    let max_y = f64::from(h - 1);
    let wu = w as usize;
    Rgba::from_fn(w, h, |x, y| {
        let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
        let d = field.at(fx, fy);
        let sx = (fx + d.x - 0.5).clamp(0.0, max_x);
        let sy = (fy + d.y - 0.5).clamp(0.0, max_y);
        let (x0, y0) = (sx.floor() as usize, sy.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(wu - 1), (y0 + 1).min(h as usize - 1));
        let (tx, ty) = (sx - x0 as f64, sy - y0 as f64);
        let mut out = [255u8; 4];
        for (c, output) in out[..3].iter_mut().enumerate() {
            let p00 = f64::from(src.data[(y0 * wu + x0) * 4 + c]);
            let p10 = f64::from(src.data[(y0 * wu + x1) * 4 + c]);
            let p01 = f64::from(src.data[(y1 * wu + x0) * 4 + c]);
            let p11 = f64::from(src.data[(y1 * wu + x1) * 4 + c]);
            let top = p00 * (1.0 - tx) + p10 * tx;
            let bot = p01 * (1.0 - tx) + p11 * tx;
            *output = (top * (1.0 - ty) + bot * ty).round().clamp(0.0, 255.0) as u8;
        }
        out
    })
}

fn outcome_rms(o: &SteadyOutcome) -> (f64, f64) {
    match *o {
        SteadyOutcome::Steady { rms_before, .. } => (rms_before, rms_before),
        SteadyOutcome::Corrected {
            rms_before,
            rms_after,
            ..
        }
        | SteadyOutcome::Unsafe {
            rms_before,
            rms_after,
            ..
        } => (rms_before, rms_after),
    }
}

fn field_max_delta(a: &SlideField, b: &SlideField) -> f64 {
    a.dx.iter()
        .zip(&a.dy)
        .zip(b.dx.iter().zip(&b.dy))
        .map(|((ax, ay), (bx, by))| (ax - bx).hypot(ay - by))
        .fold(0.0_f64, f64::max)
}

fn pair_metas(code: &GrayCode) -> Vec<PairMeta> {
    let mut out = Vec::with_capacity((code.bx + code.by) as usize);
    let mut slot = 2usize;
    for (axis_idx, axis_kind, count, start, axis_size) in [
        (0u8, Axis::X, code.bx, code.sx, code.w),
        (1u8, Axis::Y, code.by, code.sy, code.h),
    ] {
        for bit in (start..start + count).rev() {
            out.push(PairMeta {
                slot,
                axis: axis_idx,
                bit,
                axis_size,
                balance_fold: code.balance_for(axis_kind, bit),
            });
            slot += 2;
        }
    }
    out
}

/// Lists `(normal_slot, stripe_width_px)` for every stripe pair in projection order.
fn stripe_pairs(code: &GrayCode) -> Vec<(usize, u32)> {
    let mut out = Vec::with_capacity((code.bx + code.by) as usize);
    let mut slot = 2usize;
    for (count, start) in [(code.bx, code.sx), (code.by, code.sy)] {
        for bit in (start..start + count).rev() {
            let width = 1u32.checked_shl(bit).unwrap_or(u32::MAX);
            out.push((slot, width));
            slot += 2;
        }
    }
    out
}

/// Prefers a complete mid-width stripe pair (`16..=64 px`) for fitting the response curve,
/// falling back to the first complete stripe pair.
fn pick_response_pair(pairs: &[(usize, u32)], photos: &[Option<Gray>]) -> Option<(usize, u32)> {
    let complete = |slot: usize| {
        photos.get(slot).and_then(Option::as_ref).is_some()
            && photos.get(slot + 1).and_then(Option::as_ref).is_some()
    };
    pairs
        .iter()
        .copied()
        .find(|&(slot, w)| (16..=64).contains(&w) && complete(slot))
        .or_else(|| pairs.iter().copied().find(|&(slot, _)| complete(slot)))
}

/// Decodes one axis using direct-light voting and Gray-code transition recovery.
#[allow(clippy::too_many_arguments)]
pub(super) fn decode_axis_direct(
    axis: direct::AxisLayout,
    photos_f32: &[Option<Vec<f32>>],
    px: usize,
    black: f32,
    direct_l: f32,
    indirect_l: f32,
    need: f32,
    noise: f32,
    balance_top: Option<(u32, u32)>,
) -> AxisReading {
    if let Some(bal) = balance_top {
        return balance::decode_axis_balanced(
            axis, photos_f32, px, black, direct_l, indirect_l, need, noise, bal,
        );
    }
    let mut g = 0u32;
    let top = axis.start + axis.count;
    let vote = |step: usize| {
        let (a, b) = direct::pair_at(photos_f32, axis.slot(step), px);
        direct::vote_bit(a, b, black, direct_l, indirect_l, need, noise)
    };
    for step in 0..axis.count as usize {
        let bit = top - 1 - step as u32;
        match vote(step) {
            direct::BitVote::On => g |= 1 << bit,
            direct::BitVote::Off => {}
            direct::BitVote::Undecided => {
                if direct_l > indirect_l
                    && bit > axis.start
                    && vote(step + 1) == direct::BitVote::On
                {
                    let mut edge_unknown = axis.start;
                    let mut blur_hit = false;
                    let mut contradicted = false;
                    for finer in (step + 2)..axis.count as usize {
                        let j = top - 1 - finer as u32;
                        match vote(finer) {
                            direct::BitVote::On => {
                                contradicted = true;
                                break;
                            }
                            direct::BitVote::Off => {}
                            direct::BitVote::Undecided => {
                                if !blur_hit {
                                    edge_unknown = j + 1;
                                    blur_hit = true;
                                }
                            }
                        }
                    }
                    if !contradicted {
                        let bin = gray_to_bin(g);
                        let base = bin & !((1u32 << (bit + 1)) - 1);
                        return AxisReading {
                            value: base + (1u32 << bit),
                            unknown: edge_unknown,
                            on_edge: true,
                        };
                    }
                }
                return AxisReading {
                    value: gray_to_bin(g),
                    unknown: bit + 1,
                    on_edge: false,
                };
            }
        }
    }
    AxisReading {
        value: gray_to_bin(g),
        unknown: axis.start,
        on_edge: false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::softread::periodic_wave;
    use super::super::{DecodeSettings, Decoder, GrayCode, PatternFrame};
    use crate::features::prepared::Prepared;
    use crate::{Gray, Rgba};

    #[test]
    fn decoder_add_color_builds_clean_photo_and_response() {
        let code = GrayCode::new(64, 16);
        let mut dec = Decoder::new(&code, 64, 16);
        for (i, frame) in code.frames().iter().enumerate() {
            let pat = code.render(frame);
            let rgba = Rgba::from_fn(64, 16, |x, y| {
                let v = (24.0 + f64::from(pat.get(x, y)) * 0.75) as u8;
                [v, v, v, 255]
            });
            dec.add(i, &Gray::from_rgba(&rgba));
            dec.add_color(i, &rgba);
        }
        let scan = dec.finish(&DecodeSettings::default());
        assert!(scan.response.is_some());
        let clean = scan.clean.unwrap();
        assert_eq!((clean.width, clean.height), (64, 16));
        assert!(clean.pairs_used >= 8);
    }

    #[test]
    fn decoder_without_color_keeps_clean_none() {
        let code = GrayCode::new(32, 16);
        let mut dec = Decoder::new(&code, 32, 16);
        for (i, frame) in code.frames().iter().enumerate() {
            let pat = code.render(frame);
            dec.add(i, &pat);
        }
        let scan = dec.finish(&DecodeSettings::default());
        assert!(scan.response.is_some());
        assert!(scan.clean.is_none());
    }

    #[test]
    fn prepared_from_rgb16_preserves_sub_integer_gradient_and_zeroes_clipped() {
        let (w, h) = (16usize, 8usize);
        let mut rgb16 = vec![0u16; w * h * 3];
        let mut clipped = vec![0u16; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                let v = (10_000 + x * 90) as u16;
                rgb16[i * 3] = v;
                rgb16[i * 3 + 1] = v;
                rgb16[i * 3 + 2] = v;
            }
        }
        let clip_idx = 4 * w + 8;
        clipped[clip_idx] = 2;
        let prep = Prepared::from_rgb16(w, h, &rgb16, &clipped);
        assert!(prep.gx[4 * w + 5] > 0.0);
        assert!(prep.gx[clip_idx].abs() < 1e-6);
        assert!(prep.gy[clip_idx].abs() < 1e-6);
    }

    #[test]
    fn steady_and_warp_keeps_still_scan_steady_and_warps_shifted_pair() {
        let code = GrayCode::new(256, 128);
        let (cw, ch) = (256u32, 128u32);
        let tex = |x: f64, y: f64| -> f32 {
            (110.0 + 45.0 * (x * 0.14).sin() * (y * 0.12).cos() + 30.0 * ((x + y) * 0.09).cos())
                as f32
        };
        let white_f32: Vec<f32> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| (x, y)))
            .map(|(x, y)| tex(f64::from(x) + 0.5, f64::from(y) + 0.5))
            .collect();
        let black_f32 = vec![20.0_f32; (cw * ch) as usize];
        let mut photos: Vec<Option<Vec<f32>>> = vec![None; code.frames().len()];
        photos[0] = Some(white_f32.clone());
        photos[1] = Some(black_f32.clone());
        for s in (2..photos.len()).step_by(2) {
            photos[s] = Some(white_f32.iter().map(|v| v * 0.6).collect());
            photos[s + 1] = Some(
                white_f32
                    .iter()
                    .zip(&black_f32)
                    .map(|(w, b)| w * 0.4 + b)
                    .collect(),
            );
        }
        let still =
            super::steady_and_warp(&code, cw, ch, &mut photos, &white_f32, &black_f32).unwrap();
        assert_eq!(still.status, super::SteadyStatus::Steady);
        assert_eq!(still.pairs_corrected, 0);
        assert_eq!(still.detail, Some(crate::shift::steady::STEADY_COPY));

        let shifted_sum: Vec<f32> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| (x, y)))
            .map(|(x, y)| tex(f64::from(x) + 0.5 - 0.6, f64::from(y) + 0.5 - 0.4) + 20.0)
            .collect();
        photos[2] = Some(shifted_sum.iter().map(|v| v * 0.5).collect());
        photos[3] = Some(shifted_sum.iter().map(|v| v * 0.5).collect());
        let moved =
            super::steady_and_warp(&code, cw, ch, &mut photos, &white_f32, &black_f32).unwrap();
        assert_eq!(moved.status, super::SteadyStatus::Corrected);
        assert!(moved.pairs_corrected >= 1);
        assert!(moved.rms_after_px < moved.rms_before_px);
    }

    #[test]
    fn decoder_two_round_evidence_a_recovers_blank_wall_slide() {
        let (w, h) = (256u32, 96u32);
        let code = GrayCode::new(w, h);
        let mut dec = Decoder::new(&code, w, h);
        let slide = |x: f64, y: f64| {
            0.45 * (std::f64::consts::PI * x / f64::from(w)).sin()
                * (0.6 + 0.4 * (std::f64::consts::PI * y / f64::from(h)).sin())
        };
        for (k, frame) in code.frames().iter().enumerate() {
            let photo = Gray::from_fn(w, h, |x, y| {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let v = match *frame {
                    PatternFrame::White => 150.0,
                    PatternFrame::Black => 20.0,
                    PatternFrame::Bit {
                        axis,
                        bit,
                        inverted,
                    } => {
                        let dx = if axis == super::Axis::X && bit == 4 {
                            slide(fx, fy)
                        } else {
                            0.0
                        };
                        let p = if axis == super::Axis::X { fx - dx } else { fy };
                        let mut m = periodic_wave(p, bit, 1.5, 1.0);
                        if inverted {
                            m = -m;
                        }
                        20.0 + 65.0 * (1.0 + m)
                    }
                };
                v.round().clamp(0.0, 255.0) as u8
            });
            dec.add(k, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        let st = scan.steady.unwrap_or_else(|| panic!("steady summary"));
        assert_eq!(st.status, super::SteadyStatus::Corrected);
        assert!(st.rounds >= 2, "expected round 2 Evidence A pass");
        assert!(st.evidence_a_edges >= 100);
        assert!(st.pairs_corrected >= 1);
        assert!(
            st.max_shift_px > 0.25 && st.max_shift_px < 0.65,
            "unexpected max_shift_px: {:.3}",
            st.max_shift_px
        );
        assert!(
            st.rms_after_px < 0.15,
            "rms_after_px: {:.4}",
            st.rms_after_px
        );
    }

    #[test]
    fn decoder_steady_blank_wall_leaves_readings_unchanged() {
        let (w, h) = (192u32, 96u32);
        let code = GrayCode::new(w, h);
        let mut dec = Decoder::new(&code, w, h);
        for (k, frame) in code.frames().iter().enumerate() {
            let photo = Gray::from_fn(w, h, |x, y| {
                let (fx, fy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let v = match *frame {
                    PatternFrame::White => 150.0,
                    PatternFrame::Black => 20.0,
                    PatternFrame::Bit {
                        axis,
                        bit,
                        inverted,
                    } => {
                        let p = if axis == super::Axis::X { fx } else { fy };
                        let mut m = periodic_wave(p, bit, 1.5, 1.0);
                        if inverted {
                            m = -m;
                        }
                        20.0 + 65.0 * (1.0 + m)
                    }
                };
                v.round().clamp(0.0, 255.0) as u8
            });
            dec.add(k, &photo);
        }
        let scan = dec.finish(&DecodeSettings::default());
        let st = scan.steady.unwrap_or_else(|| panic!("steady summary"));
        assert_eq!(st.status, super::SteadyStatus::Steady);
        assert_eq!(st.pairs_corrected, 0);
        assert!(st.max_shift_px < 0.02);
        assert_eq!(st.detail, Some(crate::shift::steady::STEADY_COPY));
    }
}
