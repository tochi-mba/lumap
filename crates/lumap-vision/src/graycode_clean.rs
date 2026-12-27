//! Response-curve fitting and clean linear-light RGB photo accumulation for [`super::Decoder`],
//! plus direct-light axis decoding moved out of `graycode.rs` to stay below the file-size cap.

use super::{balance, direct, gray_to_bin, AxisReading, GrayCode};
use crate::exposure::clean::{CleanPhotoBuilder, CleanResult};
use crate::exposure::response::{fit_response, CameraResponse};
use crate::shift::steady::{
    evidence_b_from_pair, fit_and_validate_pair, SteadyOutcome, NODE_SPACING_PX, STEADY_COPY,
    UNSAFE_COPY,
};
use crate::{Gray, Rgba};

/// Maximum stripe pairs inspected by per-pair slide estimation (keeps scan latency low).
const MAX_STEADY_PAIRS: usize = 6;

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
    /// Largest node shift magnitude across corrected pairs (camera pixels).
    pub max_shift_px: f64,
    /// Mean held-out RMS error before correction (camera pixels).
    pub rms_before_px: f64,
    /// Mean held-out RMS error after correction (camera pixels).
    pub rms_after_px: f64,
    /// Plain detail line when not corrected ([`STEADY_COPY`] or [`UNSAFE_COPY`]).
    pub detail: Option<&'static str>,
}

/// Measures smooth per-pair camera slide against `white + black` and warps corrected stripe
/// pair buffers in place before decoding. Leaves steady or unsafe pairs completely untouched.
pub(super) fn steady_and_warp(
    code: &GrayCode,
    cw: u32,
    ch: u32,
    photos_f32: &mut [Option<Vec<f32>>],
    white_f32: &[f32],
    black_f32: &[f32],
) -> Option<SteadySummary> {
    let n = (cw as usize).saturating_mul(ch as usize);
    if cw < 12 || ch < 12 || white_f32.len() != n || black_f32.len() != n {
        return None;
    }
    let pairs = stripe_pairs(code);
    if pairs.is_empty() {
        return None;
    }
    let reference: Vec<f32> = white_f32
        .iter()
        .zip(black_f32)
        .map(|(&w, &b)| w + b)
        .collect();
    let mut sum_pq = vec![0.0_f32; n];
    let (mut checked, mut corrected, mut unsafe_pairs) = (0usize, 0usize, 0usize);
    let (mut max_shift, mut before_sum, mut after_sum) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (slot, _) in pairs.into_iter().take(MAX_STEADY_PAIRS) {
        let (Some(p), Some(q)) = (
            photos_f32.get(slot).and_then(Option::as_ref),
            photos_f32.get(slot + 1).and_then(Option::as_ref),
        ) else {
            continue;
        };
        if p.len() != n || q.len() != n {
            continue;
        }
        for i in 0..n {
            sum_pq[i] = p[i] + q[i];
        }
        let ev_b = evidence_b_from_pair(&sum_pq, &reference, cw, ch, NODE_SPACING_PX);
        if ev_b.is_empty() {
            continue;
        }
        checked += 1;
        match fit_and_validate_pair(cw, ch, &[], &ev_b) {
            SteadyOutcome::Steady { rms_before, .. } => {
                before_sum += rms_before;
                after_sum += rms_before;
            }
            SteadyOutcome::Corrected {
                field,
                rms_before,
                rms_after,
                ..
            } => {
                corrected += 1;
                max_shift = max_shift.max(field.max_shift());
                before_sum += rms_before;
                after_sum += rms_after;
                let wp = field.warp_f32(p);
                let wq = field.warp_f32(q);
                photos_f32[slot] = Some(wp);
                photos_f32[slot + 1] = Some(wq);
            }
            SteadyOutcome::Unsafe {
                rms_before,
                rms_after,
                ..
            } => {
                unsafe_pairs += 1;
                before_sum += rms_before;
                after_sum += rms_after;
            }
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
        max_shift_px: max_shift,
        rms_before_px: before_sum / checked as f64,
        rms_after_px: after_sum / checked as f64,
        detail,
    })
}

/// Fits the camera response curve from the scan's photos and, when colour stripe frames were
/// supplied via [`super::Decoder::add_color`], accumulates one clean linear-light 16-bit RGB photo.
pub(super) fn compute(
    code: &GrayCode,
    cw: u32,
    ch: u32,
    photos: &[Option<Gray>],
    color_photos: &[Option<Rgba>],
    gains: &[f64],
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
    let response = fit_response(
        p_gray,
        q_gray,
        white,
        black,
        (g_at(resp_slot), g_at(resp_slot + 1), g_at(0), g_at(1)),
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
        let _ = builder.push_pair(
            p_rgb,
            q_rgb,
            g_at(slot),
            g_at(slot + 1),
            stripe_px,
            &response,
            None,
        );
    }
    (Some(response), Some(builder.finish()))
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
                // Only attempt Gray-code transition recovery when direct light dominates so
                // bounced light cannot masquerade as a sharp stripe seam.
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
    use super::super::{DecodeSettings, Decoder, GrayCode};
    use crate::features::prepared::Prepared;
    use crate::Rgba;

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
            dec.add(i, &crate::Gray::from_rgba(&rgba));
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
                // Gentle linear ramp ~0.35 grey levels per pixel (would vanish if rounded to u8).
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

        // Shift pair 0 by 0.6 px in x and 0.4 px in y -> steady_and_warp corrects it.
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
}
