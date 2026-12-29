//! Tests for *Unzipped*: teeth joined below / parted above pull, stuck-halfway moment,
//! closed-to-closed loop continuity, sideways orientation on wide surfaces, and inside dial.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::generator::render_live;
use lumap_core::project::GeneratorKind;

const DENIM: [f32; 4] = [0.22, 0.34, 0.54, 1.0];

#[test]
fn unzipped_teeth_are_joined_below_pull_and_parted_above_pull() {
    let calm = AudioPulse::default();
    let p_open = pull_position(6.5, calm);
    assert!(p_open > 0.6 && p_open < 0.95, "pull={p_open}");
    // Above the pull the opening gap is wide; below the pull the gap is strictly zero.
    assert!(opening_half_gap(0.2, p_open) > 0.15);
    assert!(opening_half_gap(p_open + 0.05, p_open).abs() < f64::EPSILON);

    let frame = draw(6.5, Canvas::new(160, 240), DENIM, calm, Some(0.0));
    // Sample centre pixel above pull (sky) vs below pull (denim/teeth seam).
    let above = frame.pixel(80, 48);
    let below = frame.pixel(80, 220);
    assert!(
        above[2] > 200 && above[1] > 160,
        "expected sky above pull: {above:?}"
    );
    assert!(
        below[2] < above[2] - 40,
        "expected joined cloth/teeth below pull: {below:?}"
    );
}

#[test]
fn unzipped_renders_four_key_moments_including_stuck_halfway() {
    let calm = AudioPulse::default();
    let closed_start = draw(0.0, Canvas::new(120, 200), DENIM, calm, None);
    let stuck = draw(4.1, Canvas::new(120, 200), DENIM, calm, None);
    let open = draw(9.0, Canvas::new(120, 200), DENIM, calm, None);
    let closing = draw(14.5, Canvas::new(120, 200), DENIM, calm, None);
    let closed_end = draw(LOOP_SECS, Canvas::new(120, 200), DENIM, calm, None);

    // Loop ends match exactly (zero jump when coming round).
    assert_eq!(closed_start.rgba, closed_end.rgba);
    // All four moments are visibly distinct.
    assert_ne!(closed_start.rgba, stuck.rgba);
    assert_ne!(stuck.rgba, open.rgba);
    assert_ne!(open.rgba, closing.rgba);

    // Confirm the stuck jiggle actually backs up slightly after t=3.2.
    let at_3_2 = pull_position(3.2, calm);
    let at_4_1 = pull_position(4.1, calm);
    assert!(
        at_4_1 < at_3_2,
        "expected brief backup while stuck: {at_3_2} -> {at_4_1}"
    );
}

#[test]
fn unzipped_runs_sideways_on_wide_canvas_and_respects_inside_dial() {
    let calm = AudioPulse::default();
    // Wide canvas: zip runs left -> right, so left middle is sky and right middle is cloth.
    let wide = draw(7.0, Canvas::new(240, 120), DENIM, calm, Some(0.0));
    let left_mid = wide.pixel(30, 60);
    let right_mid = wide.pixel(225, 60);
    assert!(
        left_mid[2] > 200 && left_mid[1] > 160,
        "expected sky left: {left_mid:?}"
    );
    assert!(
        right_mid[2] < left_mid[2] - 40,
        "expected cloth right: {right_mid:?}"
    );

    // Gold inside (`dial = 0.5` -> 1).
    let gold = draw(9.0, Canvas::new(120, 200), DENIM, calm, Some(0.5));
    let gold_px = gold.pixel(60, 40);
    assert!(
        gold_px[0] > gold_px[2] + 60,
        "expected warm gold inside: {gold_px:?}"
    );

    // Clear inside (`dial = 1.0` -> 2): alpha = 0 inside the opening.
    let clear = draw(9.0, Canvas::new(120, 200), DENIM, calm, Some(1.0));
    assert_eq!(clear.pixel(60, 40)[3], 0, "expected transparent opening");

    // Works through `render_live` dispatch.
    let via_dispatch = render_live(GeneratorKind::Unzipped, 9.0, DENIM, 120, 200, calm);
    assert_eq!((via_dispatch.width, via_dispatch.height), (120, 200));
}
