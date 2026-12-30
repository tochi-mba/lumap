use super::*;
use lumap_core::companion::{CompanionConfig, DeadZone, DeadZoneReason, SafeMap};
use lumap_vision::Gray;

fn open_safe_map() -> SafeMap {
    SafeMap::build(&CompanionConfig::default(), &[], None, None)
}

fn blocked_everywhere_map() -> SafeMap {
    let mut cfg = CompanionConfig::default();
    cfg.dead_zones.push(DeadZone {
        id: "all".into(),
        label: "All".into(),
        rect: [0.0, 0.0, 1.0, 1.0],
        reason: DeadZoneReason::UserBlocked,
        outline: Vec::new(),
    });
    SafeMap::build(&cfg, &[], None, None)
}

#[allow(
    clippy::too_many_arguments,
    reason = "test helper mirrors PieceAsideState::step"
)]
fn step_range(
    st: &mut PieceAsideState,
    t_start: f64,
    steps: usize,
    dt: f64,
    blocked: Option<f32>,
    enabled: bool,
    allow_in_show: bool,
    is_message: bool,
    map: Option<&SafeMap>,
) {
    for i in 0..steps {
        let t = t_start + f64::from(i as u32) * dt;
        let _ = st.step(
            t,
            dt as f32,
            blocked,
            enabled,
            allow_in_show,
            is_message,
            map,
        );
    }
}

#[test]
fn thirty_percent_block_for_three_seconds_moves_once_and_returns_after_ten_seconds() {
    let map = open_safe_map();
    let mut st = PieceAsideState::at_home([0.5, 0.45]);
    assert_eq!(st.status_text(), None);

    // 30 % blocked for 3 s (0.25 s steps): fades out over 0.5 s, moves once.
    step_range(
        &mut st,
        0.0,
        13,
        0.25,
        Some(0.30),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(st.move_count, 1);
    assert!(st.is_aside());
    assert_eq!(st.status_text(), Some(SHOWING_BESIDE_MSG));
    // Finish fade-out + fade-in (>= 0.4 s fade rule).
    step_range(
        &mut st,
        3.25,
        6,
        0.25,
        Some(0.30),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(st.phase, AsidePhase::Aside);
    assert!(
        (st.position[0] - st.home[0]).abs() > 1e-6 || (st.position[1] - st.home[1]).abs() > 1e-6
    );
    assert!(st.effective_opacity(0.8, false) <= 0.8 + 1e-6);
    assert!(st.effective_opacity(0.8, true).abs() < 1e-6);

    // Home clears for 10.5 s + fade back: returns home once.
    step_range(
        &mut st,
        4.75,
        50,
        0.25,
        Some(0.0),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(st.phase, AsidePhase::Home);
    assert!(
        (st.position[0] - st.home[0]).abs() < 1e-6 && (st.position[1] - st.home[1]).abs() < 1e-6
    );
    assert_eq!(st.return_count, 1);
    assert_eq!(st.status_text(), None);
}

#[test]
fn passer_by_and_camera_gap_and_live_show_cause_no_move() {
    let map = open_safe_map();
    // Passer-by (0.8 s blocked < 2.0 s window).
    let mut passer = PieceAsideState::at_home([0.5, 0.45]);
    step_range(
        &mut passer,
        0.0,
        4,
        0.2,
        Some(0.40),
        true,
        true,
        false,
        Some(&map),
    );
    step_range(
        &mut passer,
        0.8,
        10,
        0.2,
        Some(0.0),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(passer.move_count, 0);

    // Camera gap (None frame): no move.
    let mut gap = PieceAsideState::at_home([0.5, 0.45]);
    step_range(&mut gap, 0.0, 20, 0.25, None, true, true, false, Some(&map));
    assert_eq!(gap.move_count, 0);

    // Live show without cue permission: no move.
    let mut show = PieceAsideState::at_home([0.5, 0.45]);
    step_range(
        &mut show,
        0.0,
        20,
        0.25,
        Some(0.50),
        true,
        false,
        false,
        Some(&map),
    );
    assert_eq!(show.move_count, 0);
}

#[test]
fn no_free_spot_stays_at_full_light_and_cooldown_and_message_limits_hold() {
    // Blocked safe map: stays home at full light.
    let full_dead = blocked_everywhere_map();
    let mut stuck = PieceAsideState::at_home([0.5, 0.45]);
    step_range(
        &mut stuck,
        0.0,
        20,
        0.25,
        Some(0.50),
        true,
        true,
        false,
        Some(&full_dead),
    );
    assert_eq!(stuck.move_count, 0);
    assert_eq!(stuck.phase, AsidePhase::Home);
    assert!((stuck.opacity - 1.0).abs() < 1e-6);

    // Message being read is never moved twice, even after cooldown and return.
    let map = open_safe_map();
    let mut msg = PieceAsideState::at_home([0.5, 0.45]);
    step_range(
        &mut msg,
        0.0,
        16,
        0.25,
        Some(0.40),
        true,
        true,
        true,
        Some(&map),
    );
    assert_eq!(msg.move_count, 1);
    step_range(
        &mut msg,
        4.0,
        52,
        0.25,
        Some(0.0),
        true,
        true,
        true,
        Some(&map),
    );
    assert_eq!(msg.phase, AsidePhase::Home);
    step_range(
        &mut msg,
        30.0,
        20,
        0.25,
        Some(0.40),
        true,
        true,
        true,
        Some(&map),
    );
    assert_eq!(msg.move_count, 1, "message must never move twice");

    // Non-message cooldown: at most one move inside 20 s.
    let mut clk = PieceAsideState::at_home([0.5, 0.45]);
    step_range(
        &mut clk,
        0.0,
        16,
        0.25,
        Some(0.40),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(clk.move_count, 1);
    // Turn off switch: returns home at once.
    let _ = clk.step(4.5, 0.25, Some(0.40), false, true, false, Some(&map));
    assert_eq!(clk.phase, AsidePhase::Home);
    assert!(
        (clk.position[0] - clk.home[0]).abs() < 1e-6
            && (clk.position[1] - clk.home[1]).abs() < 1e-6
    );
    // Re-enable at t = 5 s (still inside 20 s cooldown): no second move.
    step_range(
        &mut clk,
        5.0,
        20,
        0.25,
        Some(0.40),
        true,
        true,
        false,
        Some(&map),
    );
    assert_eq!(clk.move_count, 1);
}

#[test]
fn blocked_share_measures_rect_and_fade_meets_calm_rule() {
    const { assert!(FADE_SECS >= 0.4) };
    let mut mask = Gray::new(10, 10);
    for y in 0..10 {
        for x in 0..3 {
            mask.data[y * 10 + x] = 255;
        }
    }
    let share = blocked_share_in_rect(&mask, [0.0, 0.0, 1.0, 1.0]);
    assert!((share - 0.30).abs() < 1e-4, "got {share}");
}
