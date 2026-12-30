//! Tests for per-pair sum-rule verification: clean studio runs, compact blob, 2 px camera
//! nudge at pair 12, sub-1 px carry-on, > 4 px restart, late frames, growing daylight drift,
//! repeat caps, one-third auto-disable, and closing white/black comparison.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_vision::framing;
use lumap_vision::graycode::{Axis, GrayCode, PatternFrame};
use lumap_vision::studio::{self, CameraModel, Room};

/// Renders a studio room for `(w, h)` camera using `code` and returns `(white, black, footprint, pairs)`.
fn shoot_studio_sequence(
    pw: u32,
    ph: u32,
    cw: u32,
    ch: u32,
    ambient: f64,
    seed: u64,
    albedo_scale: f64,
) -> (GrayCode, Gray, Gray, Gray, Vec<(Axis, u32, Gray, Gray)>) {
    let mut room = Room::box_on_wall(pw, ph, cw, ch);
    for face in &mut room.faces {
        face.albedo *= albedo_scale;
    }
    let cam = CameraModel {
        width: cw,
        height: ch,
        ambient,
        noise: 1.5,
        blur: 0.5,
        vignette: 0.12,
        seed,
        ..CameraModel::default()
    };
    let code = GrayCode::new(pw, ph);
    let shoot = |frame: &PatternFrame, num: u64| {
        Gray::from_rgba(&studio::photograph_numbered(
            &room,
            &code.render(frame),
            &cam,
            num,
        ))
    };
    let white = shoot(&PatternFrame::White, 0);
    let black = shoot(&PatternFrame::Black, 1);
    let footprint = framing::check(&white, &black).footprint;
    let frames = code.frames();
    let mut pairs = Vec::new();
    let mut idx = 2usize;
    while idx + 1 < frames.len() {
        if let PatternFrame::Bit {
            axis,
            bit,
            inverted: false,
        } = frames[idx]
        {
            let p = shoot(&frames[idx], idx as u64);
            let q = shoot(&frames[idx + 1], (idx + 1) as u64);
            pairs.push((axis, bit, p, q));
        }
        idx += 2;
    }
    (code, white, black, footprint, pairs)
}

#[allow(clippy::too_many_arguments)]
fn check_one(
    state: &mut VerifyState,
    axis: Axis,
    bit: u32,
    resume_frame: usize,
    contrast: f64,
    coarser: Option<f64>,
    p: &Gray,
    q: &Gray,
    w: &Gray,
    b: &Gray,
    fp: &Gray,
) -> Outcome {
    state.check_pair(&PairCheck {
        id: "p",
        axis,
        bit,
        balanced: true,
        resume_frame,
        contrast,
        coarser,
        pattern: p,
        inverse: q,
        white: w,
        black: b,
        footprint: fp,
        can_restart: true,
        max_pair_repeats: MAX_REPEATS_PER_PAIR,
    })
}

fn occlude_pair(p: &Gray, q: &Gray, x0: u32, y0: u32, x1: u32, y1: u32, level: u8) -> (Gray, Gray) {
    let paint = |img: &Gray| {
        Gray::from_fn(img.width, img.height, |x, y| {
            if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                level
            } else {
                img.get(x, y)
            }
        })
    };
    (paint(p), paint(q))
}

fn shift_image(src: &Gray, dx: f64, dy: f64) -> Gray {
    // Moves features from (x, y) to (x + dx, y + dy).
    Gray::from_fn(src.width, src.height, |x, y| {
        src.sample(f64::from(x) + 0.5 - dx, f64::from(y) + 0.5 - dy)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

#[test]
fn twenty_clean_studio_runs_raise_no_false_alarm() {
    for run in 0u64..20 {
        let ambient = if run % 2 == 0 { 26.0 } else { 12.0 };
        let albedo_scale = if run % 3 == 0 { 0.85 } else { 0.95 };
        let (_, white, black, fp, pairs) =
            shoot_studio_sequence(64, 36, 320, 180, ambient, 100 + run, albedo_scale);
        let mut state = VerifyState::default();
        state.set_initial_wb(&white, &black, &fp);
        let mut coarser = [None; 2];
        for (idx, (axis, bit, p, q)) in pairs.iter().enumerate() {
            let c = sync::pair_contrast(p, q, &white, &black, &fp).unwrap();
            let ax = usize::from(*axis == Axis::Y);
            let out = check_one(
                &mut state,
                *axis,
                *bit,
                2 + idx * 2,
                c,
                coarser[ax],
                p,
                q,
                &white,
                &black,
                &fp,
            );
            assert_eq!(out, Outcome::Accept, "run {run} pair {idx} alarmed");
            coarser[ax] = Some(c);
        }
        assert!(state.suspect_pairs.is_empty(), "run {run} suspect");
        assert!(!state.disabled, "run {run} disabled");
        assert_eq!(state.total_repeats, 0, "run {run} repeats");
        assert!(
            state.check_closing("p", &white, &black).is_none(),
            "run {run} closing check alarmed"
        );
    }
}

#[test]
fn compact_blob_in_one_pair_is_found_named_and_repeated() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 7, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    // Accept two clean pairs first.
    let mut coarser = None;
    for (idx, (axis, bit, p, q)) in pairs.iter().take(2).enumerate() {
        let c = sync::pair_contrast(p, q, &white, &black, &fp).unwrap();
        let out = check_one(
            &mut state,
            *axis,
            *bit,
            2 + idx * 2,
            c,
            coarser,
            p,
            q,
            &white,
            &black,
            &fp,
        );
        assert_eq!(out, Outcome::Accept);
        coarser = Some(c);
    }
    // Pair 2: a person/hand blocks a compact patch inside the lit view.
    let (axis, bit, p, q) = &pairs[2];
    let (blob_p, blob_q) = occlude_pair(p, q, 110, 50, 175, 115, 60);
    let c_bad = sync::pair_contrast(&blob_p, &blob_q, &white, &black, &fp).unwrap();
    let out = check_one(
        &mut state, *axis, *bit, 6, c_bad, coarser, &blob_p, &blob_q, &white, &black, &fp,
    );
    assert_eq!(
        out,
        Outcome::Repeat {
            reason: RepeatReason::MovedObject,
            wait_longer: false
        }
    );
    // Clean retry accepts and keeps the reason.
    let c_ok = sync::pair_contrast(p, q, &white, &black, &fp).unwrap();
    let retry = check_one(
        &mut state, *axis, *bit, 6, c_ok, coarser, p, q, &white, &black, &fp,
    );
    assert_eq!(retry, Outcome::Accept);
    assert_eq!(state.current_pair_reason, Some(RepeatReason::MovedObject));
    assert_eq!(state.current_pair_repeats, 1);
    assert!(state.suspect_pairs.is_empty());
}

#[test]
fn two_px_nudge_at_pair_twelve_is_found_measured_and_corrected() {
    // 128x72 projector yields 13 stripe pairs (7 X + 6 Y), so pair 12 (0-based 11) exists.
    let (_, white, black, fp, pairs) = shoot_studio_sequence(128, 72, 320, 180, 26.0, 19, 0.9);
    assert!(pairs.len() >= 13, "got {} pairs", pairs.len());
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let mut coarser = [None; 2];
    for (idx, (axis, bit, p, q)) in pairs.iter().take(11).enumerate() {
        let c = sync::pair_contrast(p, q, &white, &black, &fp).unwrap();
        let ax = usize::from(*axis == Axis::Y);
        let out = check_one(
            &mut state,
            *axis,
            *bit,
            2 + idx * 2,
            c,
            coarser[ax],
            p,
            q,
            &white,
            &black,
            &fp,
        );
        assert_eq!(out, Outcome::Accept, "pair {idx} alarmed early");
        coarser[ax] = Some(c);
    }
    // Pair 12 (index 11): camera nudged by (2.0, 0.0) px.
    let (axis, bit, p, q) = &pairs[11];
    let p_nudged = shift_image(p, 2.0, 0.0);
    let q_nudged = shift_image(q, 2.0, 0.0);
    let ax = usize::from(*axis == Axis::Y);
    let c_nudge = sync::pair_contrast(&p_nudged, &q_nudged, &white, &black, &fp).unwrap();
    let out = check_one(
        &mut state,
        *axis,
        *bit,
        24,
        c_nudge,
        coarser[ax],
        &p_nudged,
        &q_nudged,
        &white,
        &black,
        &fp,
    );
    match out {
        Outcome::RepeatShifted { dx, dy } => {
            assert!((dx - 2.0).abs() < 0.75, "dx={dx}");
            assert!(dy.abs() < 0.75, "dy={dy}");
        }
        other => panic!("expected RepeatShifted, got {other:?}"),
    }
    assert!(state.has_shift());
    // Applying the recorded shift correction lets the retried pair pass cleanly.
    let (sdx, sdy) = state.camera_shift;
    let p_corr = shift_back(&p_nudged, sdx, sdy);
    let q_corr = shift_back(&q_nudged, sdx, sdy);
    let c_corr = sync::pair_contrast(&p_corr, &q_corr, &white, &black, &fp).unwrap();
    let retry = check_one(
        &mut state,
        *axis,
        *bit,
        24,
        c_corr,
        coarser[ax],
        &p_corr,
        &q_corr,
        &white,
        &black,
        &fp,
    );
    assert_eq!(retry, Outcome::Accept);
    assert_eq!(state.current_pair_reason, Some(RepeatReason::CameraMoved));
    // Closing white/black shifted relative to the first baseline reports CameraMoved.
    let w_shifted = shift_image(&white, 2.0, 0.0);
    let b_shifted = shift_image(&black, 2.0, 0.0);
    assert_eq!(
        state.check_closing("p", &w_shifted, &b_shifted),
        Some(RepeatReason::CameraMoved)
    );
}

#[test]
fn large_shift_restarts_stripes() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 23, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let (axis, bit, p, q) = &pairs[0];
    let p_far = shift_image(p, 7.0, 0.0);
    let q_far = shift_image(q, 7.0, 0.0);
    let c = sync::pair_contrast(&p_far, &q_far, &white, &black, &fp).unwrap();
    let out = check_one(
        &mut state, *axis, *bit, 2, c, None, &p_far, &q_far, &white, &black, &fp,
    );
    assert!(
        matches!(out, Outcome::RestartStripes { dist } if dist > 4.0),
        "got {out:?}"
    );
}

#[test]
fn late_photo_is_found_named_and_bumps_wait_multiplier() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 5, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    assert_eq!(state.wait_multiplier(), 1);
    let (ax0, bit0, p0, q0) = &pairs[0];
    let c0 = sync::pair_contrast(p0, q0, &white, &black, &fp).unwrap();
    assert_eq!(
        check_one(&mut state, *ax0, *bit0, 2, c0, None, p0, q0, &white, &black, &fp),
        Outcome::Accept
    );
    // Pair 1 pattern photo was late and still showed pair 0's pattern.
    let (ax1, bit1, p1, q1) = &pairs[1];
    let c_late = sync::pair_contrast(p0, q1, &white, &black, &fp).unwrap();
    let out = check_one(
        &mut state,
        *ax1,
        *bit1,
        4,
        c_late,
        Some(c0),
        p0,
        q1,
        &white,
        &black,
        &fp,
    );
    assert_eq!(
        out,
        Outcome::Repeat {
            reason: RepeatReason::Late,
            wait_longer: true
        }
    );
    assert_eq!(state.wait_multiplier(), 2);
    // Also check collapsed inverse (Q == P) on pair 1 retry.
    let c_coll = sync::pair_contrast(p1, p1, &white, &black, &fp).unwrap();
    let out2 = check_one(
        &mut state,
        *ax1,
        *bit1,
        4,
        c_coll,
        Some(c0),
        p1,
        p1,
        &white,
        &black,
        &fp,
    );
    assert_eq!(
        out2,
        Outcome::Repeat {
            reason: RepeatReason::Late,
            wait_longer: true
        }
    );
    assert_eq!(state.wait_multiplier(), 4);
}

#[test]
fn growing_daylight_retakes_white_and_black_and_keeps_first_baseline() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 31, 0.72);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let add_light = |img: &Gray, delta: i32| {
        Gray::from_fn(img.width, img.height, |x, y| {
            (i32::from(img.get(x, y)) + delta).clamp(0, 255) as u8
        })
    };
    let mut coarser = None;
    let mut retook = false;
    for (idx, delta) in [(0, 2), (1, 4), (2, 8)] {
        let (axis, bit, p, q) = &pairs[idx];
        let pd = add_light(p, delta);
        let qd = add_light(q, delta);
        let c = sync::pair_contrast(&pd, &qd, &white, &black, &fp).unwrap();
        let out = check_one(
            &mut state,
            *axis,
            *bit,
            2 + idx * 2,
            c,
            coarser,
            &pd,
            &qd,
            &white,
            &black,
            &fp,
        );
        if matches!(out, Outcome::RetakeWhiteBlack { .. }) {
            retook = true;
            let w_new = add_light(&white, delta);
            let b_new = add_light(&black, delta);
            state.install_fresh_wb(&w_new, &b_new, 2 + idx * 2, &fp);
            assert_eq!(state.baselines.len(), 2);
            // Closing white/black is still compared with the FIRST baseline.
            assert_eq!(
                state.check_closing("p", &w_new, &b_new),
                Some(RepeatReason::Daylight)
            );
            break;
        }
        coarser = Some(c);
    }
    assert!(retook, "expected daylight retake over growing ramp");
}

#[test]
fn repeat_caps_and_auto_disable_work_as_specified() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 41, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    // Single pair caps at 2 repeats and lands in suspect_pairs.
    let (axis, bit, p, q) = &pairs[0];
    let (bad_p, bad_q) = occlude_pair(p, q, 110, 50, 175, 115, 60);
    let c = sync::pair_contrast(&bad_p, &bad_q, &white, &black, &fp).unwrap();
    assert!(matches!(
        check_one(&mut state, *axis, *bit, 2, c, None, &bad_p, &bad_q, &white, &black, &fp),
        Outcome::Repeat { .. }
    ));
    assert!(matches!(
        check_one(&mut state, *axis, *bit, 2, c, None, &bad_p, &bad_q, &white, &black, &fp),
        Outcome::Repeat { .. }
    ));
    assert_eq!(
        check_one(&mut state, *axis, *bit, 2, c, None, &bad_p, &bad_q, &white, &black, &fp),
        Outcome::Accept
    );
    assert_eq!(state.suspect_pairs.len(), 1);
    assert_eq!(state.suspect_pairs[0].repeats, 2);

    // Over one third failing after 6 pairs disables verification.
    let mut s2 = VerifyState::default();
    s2.set_initial_wb(&white, &black, &fp);
    for (idx, (ax, bt, pp, qq)) in pairs.iter().take(6).enumerate() {
        let (p_use, q_use) = if idx % 2 == 1 {
            occlude_pair(pp, qq, 110, 50, 175, 115, 60)
        } else {
            (pp.clone(), qq.clone())
        };
        let cc = sync::pair_contrast(&p_use, &q_use, &white, &black, &fp).unwrap();
        let _ = check_one(
            &mut s2,
            *ax,
            *bt,
            2 + idx * 2,
            cc,
            None,
            &p_use,
            &q_use,
            &white,
            &black,
            &fp,
        );
    }
    assert!(s2.disabled, "3/6 failing pairs should disable verification");
    let (ax, bt, pp, qq) = &pairs[6];
    let (bad6_p, bad6_q) = occlude_pair(pp, qq, 110, 50, 175, 115, 60);
    let c6 = sync::pair_contrast(&bad6_p, &bad6_q, &white, &black, &fp).unwrap();
    assert_eq!(
        check_one(&mut s2, *ax, *bt, 14, c6, None, &bad6_p, &bad6_q, &white, &black, &fp),
        Outcome::Accept
    );
}

#[test]
fn shift_back_aligns_shifted_image_without_black_borders() {
    let src = Gray::from_fn(40, 20, |x, _| (40 + x * 4) as u8);
    let shifted = shift_image(&src, 2.0, 0.0);
    let restored = shift_back(&shifted, 2.0, 0.0);
    for x in 4..36 {
        let diff = restored.get(x, 10).abs_diff(src.get(x, 10));
        assert!(diff <= 2, "x={x} diff={diff}");
    }
    assert!(restored.get(0, 10) >= 35, "left edge clamped, not zero");
    assert!(restored.get(39, 10) >= 150, "right edge clamped, not zero");
}

#[test]
fn every_retake_outcome_names_its_reason_and_accept_names_none() {
    assert_eq!(Outcome::Accept.reason(), None);
    assert_eq!(
        Outcome::Repeat {
            reason: RepeatReason::MovedObject,
            wait_longer: false
        }
        .reason(),
        Some(RepeatReason::MovedObject)
    );
    assert_eq!(
        Outcome::RepeatShifted { dx: 2.0, dy: 0.0 }.reason(),
        Some(RepeatReason::CameraMoved)
    );
    assert_eq!(
        Outcome::RestartStripes { dist: 7.0 }.reason(),
        Some(RepeatReason::CameraMoved)
    );
    assert_eq!(
        Outcome::RetakeWhiteBlack { resume_frame: 6 }.reason(),
        Some(RepeatReason::Daylight)
    );
}

#[test]
fn one_spoiled_pair_is_retaken_and_decoded_map_stays_clean() {
    use lumap_vision::graycode::{DecodeSettings, Decoder};

    let (pw, ph, cw, ch) = (64_u32, 36_u32, 320_u32, 180_u32);
    let (code, white, black, fp, pairs) = shoot_studio_sequence(pw, ph, cw, ch, 26.0, 17, 0.9);
    let decode = |chosen: &[(Axis, u32, Gray, Gray)]| {
        let mut dec = Decoder::new(&code, cw, ch);
        dec.add(0, &white);
        dec.add(1, &black);
        for (idx, (_, _, p, q)) in chosen.iter().enumerate() {
            dec.add(2 + idx * 2, p);
            dec.add(3 + idx * 2, q);
        }
        dec.finish(&DecodeSettings::default()).correspondence
    };
    let clean_corr = decode(&pairs);

    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let mut coarser = [None; 2];
    let mut accepted = Vec::with_capacity(pairs.len());
    let mut repeated = 0usize;
    for (idx, (axis, bit, p, q)) in pairs.iter().enumerate() {
        let ax = usize::from(*axis == Axis::Y);
        let (p_first, q_first) = if idx == 2 {
            occlude_pair(p, q, 110, 50, 175, 115, 50)
        } else {
            (p.clone(), q.clone())
        };
        let c = sync::pair_contrast(&p_first, &q_first, &white, &black, &fp).unwrap();
        let out = check_one(
            &mut state,
            *axis,
            *bit,
            2 + idx * 2,
            c,
            coarser[ax],
            &p_first,
            &q_first,
            &white,
            &black,
            &fp,
        );
        if idx == 2 {
            assert_eq!(
                out,
                Outcome::Repeat {
                    reason: RepeatReason::MovedObject,
                    wait_longer: false
                }
            );
            repeated += 1;
            let c_ok = sync::pair_contrast(p, q, &white, &black, &fp).unwrap();
            assert_eq!(
                check_one(
                    &mut state,
                    *axis,
                    *bit,
                    2 + idx * 2,
                    c_ok,
                    coarser[ax],
                    p,
                    q,
                    &white,
                    &black,
                    &fp,
                ),
                Outcome::Accept
            );
            coarser[ax] = Some(c_ok);
        } else {
            assert_eq!(out, Outcome::Accept, "pair {idx}");
            coarser[ax] = Some(c);
        }
        accepted.push((*axis, *bit, p.clone(), q.clone()));
    }
    assert_eq!(repeated, 1);
    assert_eq!(state.total_repeats, 1);
    assert!(state.suspect_pairs.is_empty());

    let retaken_corr = decode(&accepted);
    let (mut same, mut total) = (0usize, 0usize);
    for y in 0..ch {
        for x in 0..cw {
            if let (Some(a), Some(b)) = (clean_corr.get(x, y), retaken_corr.get(x, y)) {
                total += 1;
                if a.distance(b) < 0.01 {
                    same += 1;
                }
            }
        }
    }
    assert!(total > 0 && same == total, "same={same}/{total}");
}

#[test]
fn ninth_spoiled_pair_is_not_retaken_due_to_scan_cap_of_eight() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 29, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    // Count 24 clean pairs first so the 1/3 auto-disable guard does not trip before the 8-repeat cap.
    state.pairs_checked = 24;
    let (axis, bit, p, q) = &pairs[0];
    let (bad_p, bad_q) = occlude_pair(p, q, 110, 50, 175, 115, 60);
    let c = sync::pair_contrast(&bad_p, &bad_q, &white, &black, &fp).unwrap();
    for i in 0..MAX_REPEATS_PER_SCAN {
        let fake_axis = if i % 2 == 0 { Axis::X } else { Axis::Y };
        let fake_bit = 10 + i;
        let out = state.check_pair(&PairCheck {
            id: "p",
            axis: fake_axis,
            bit: fake_bit,
            balanced: true,
            resume_frame: 2 + i as usize * 2,
            contrast: c,
            coarser: None,
            pattern: &bad_p,
            inverse: &bad_q,
            white: &white,
            black: &black,
            footprint: &fp,
            can_restart: true,
            max_pair_repeats: 1,
        });
        assert!(
            matches!(out, Outcome::Repeat { .. }),
            "repeat {i} should fire, got {out:?}"
        );
    }
    assert_eq!(state.total_repeats, MAX_REPEATS_PER_SCAN);

    // The 9th spoiled pair hits the 8-per-scan cap and is accepted as suspect without retaking.
    let out_ninth = state.check_pair(&PairCheck {
        id: "p",
        axis: *axis,
        bit: *bit + 50,
        balanced: true,
        resume_frame: 20,
        contrast: c,
        coarser: None,
        pattern: &bad_p,
        inverse: &bad_q,
        white: &white,
        black: &black,
        footprint: &fp,
        can_restart: true,
        max_pair_repeats: 1,
    });
    assert_eq!(out_ninth, Outcome::Accept);
    assert_eq!(state.total_repeats, MAX_REPEATS_PER_SCAN);
    assert_eq!(state.suspect_pairs.len(), 1);
    assert_eq!(state.suspect_pairs[0].repeats, 0);
}

#[test]
fn sub_one_pixel_shift_carries_on_without_retake_or_correction() {
    let (_, white, black, fp, pairs) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 37, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let (axis, bit, p, q) = &pairs[0];
    let p_small = shift_image(p, 0.4, 0.3);
    let q_small = shift_image(q, 0.4, 0.3);
    let c = sync::pair_contrast(&p_small, &q_small, &white, &black, &fp).unwrap();
    let out = check_one(
        &mut state, *axis, *bit, 2, c, None, &p_small, &q_small, &white, &black, &fp,
    );
    assert_eq!(out, Outcome::Accept);
    assert_eq!(state.total_repeats, 0);
    assert_eq!(state.camera_shift, (0.0, 0.0));
    assert!(state.suspect_pairs.is_empty());
}

#[test]
fn closing_white_and_black_spoil_flags_closing_check_and_clean_clears_it() {
    let (_, white, black, fp, _) = shoot_studio_sequence(64, 36, 320, 180, 26.0, 43, 0.9);
    let mut state = VerifyState::default();
    state.set_initial_wb(&white, &black, &fp);
    let (w_bad, b_bad) = occlude_pair(&white, &black, 110, 50, 175, 115, 60);
    assert_eq!(
        state.check_closing("p", &w_bad, &b_bad),
        Some(RepeatReason::MovedObject)
    );
    assert_eq!(state.closing_check, Some(RepeatReason::MovedObject));
    // Clean closing photos clear the flag.
    assert_eq!(state.check_closing("p", &white, &black), None);
    assert_eq!(state.closing_check, None);
}
