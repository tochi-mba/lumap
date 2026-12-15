//! Which surfaces the games are played on, and how their cursors move.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::arcade::ArcadeSfx;
use crate::game::{build_stage_kit, StageSurface};
use crate::project::demo_project;

/// A 16:9 room holding upright boxes (`[x, y, w, h]`).
pub(in crate::arcade) fn room(boxes: &[[f32; 4]]) -> StageKit {
    let mut kit = build_stage_kit(&demo_project());
    kit.projectors.clear();
    kit.canvas_width = 1920;
    kit.canvas_height = 1080;
    kit.controller_location = None;
    kit.surfaces = boxes
        .iter()
        .enumerate()
        .map(|(i, &b)| {
            let corners = SurfaceZone::upright(b).corners;
            StageSurface {
                id: format!("s{i}"),
                name: format!("s{i}"),
                output_id: "left".to_string(),
                role: "wall".to_string(),
                role_auto: false,
                bounds: b,
                corners,
                corners_flat: crate::game::flatten_corners(&corners),
                masks: Vec::new(),
                aspect_ratio: 1.0,
            }
        })
        .collect();
    kit
}

/// `n` boxes of different sizes in rows of five, the last the biggest.
pub(in crate::arcade) fn many(n: usize) -> Vec<[f32; 4]> {
    (0..n)
        .map(|i| {
            let grow = i as f32 / n as f32 * 0.06;
            [
                0.02 + 0.19 * (i % 5) as f32,
                0.03 + 0.23 * (i / 5) as f32,
                0.09 + grow,
                0.12 + grow,
            ]
        })
        .collect()
}

/// The rooms every game is to be playable in: no surface, one, a sliver, two and twenty.
pub(in crate::arcade) fn rooms() -> Vec<StageKit> {
    vec![
        room(&[]),
        room(&[[0.3, 0.3, 0.3, 0.3]]),
        room(&[[0.45, 0.45, 0.02, 0.02]]),
        room(&[[0.05, 0.2, 0.3, 0.4], [0.7, 0.5, 0.1, 0.2]]),
        room(&many(20)),
    ]
}

const ASPECT: f32 = 16.0 / 9.0;

#[test]
fn a_room_with_few_surfaces_is_split_and_says_so() {
    let own = places(&room(&[]), ASPECT, 3, 6);
    assert_eq!(own.zones.len(), 3);
    assert!(own.notice.unwrap().contains("no mapped surfaces"));

    // A backdrop is no place, so this room has one.
    let one = places(
        &room(&[[0.0, 0.0, 1.0, 1.0], [0.2, 0.2, 0.6, 0.3]]),
        ASPECT,
        3,
        6,
    );
    assert_eq!(one.zones.len(), 3);
    let said = one.notice.unwrap();
    assert!(
        said.starts_with("1 mapped surface split into 3 places"),
        "{said}"
    );
    for z in &one.zones {
        let [x, y, w, h] = z.bounds;
        assert!(x >= 0.2 - 1e-5 && x + w <= 0.8 + 1e-5, "{:?}", z.bounds);
        assert!(y >= 0.2 - 1e-5 && y + h <= 0.5 + 1e-5, "{:?}", z.bounds);
    }
    // A tall one is cut across.
    let tall = places(&room(&[[0.4, 0.1, 0.1, 0.8]]), ASPECT, 2, 6);
    assert!(tall.zones[0].bounds[3] < 0.4 && tall.zones[0].bounds[2] > 0.09);

    let two = places(
        &room(&[[0.05, 0.2, 0.3, 0.4], [0.7, 0.5, 0.1, 0.2]]),
        ASPECT,
        2,
        6,
    );
    assert_eq!((two.zones.len(), two.notice), (2, None));
}

#[test]
fn a_room_with_many_surfaces_gives_its_biggest_and_no_slivers() {
    let lots = places(&room(&many(20)), ASPECT, 3, 6);
    assert_eq!(lots.zones.len(), 6);
    assert!(lots.notice.unwrap().contains("6 biggest of your 20"));
    assert!(lots.zones.iter().all(|z| z.bounds[2] > 0.13));

    let sliver = room(&[[0.1, 0.1, 0.3, 0.3], [0.5, 0.1, 0.3, 0.01]]);
    assert_eq!(places(&sliver, ASPECT, 1, 6).zones.len(), 1);
    // With nothing but slivers they are what there is.
    let only = room(&[[0.5, 0.1, 0.3, 0.01]]);
    assert_eq!(places(&only, ASPECT, 1, 6).zones[0].bounds[0], 0.5);
    // A surface folded to nothing, or placed nowhere, is none at all.
    let mut broken = room(&[[0.5, 0.1, 0.0, 0.0], [0.1, 0.1, 0.2, 0.2]]);
    broken.surfaces[1].corners[0][0] = f32::NAN;
    assert_eq!(places(&broken, ASPECT, 1, 6).zones.len(), 3);
}

#[test]
fn a_cursor_is_on_the_smallest_place_under_it_or_one_just_beside() {
    let table = Table::new(
        &room(&[
            [0.1, 0.1, 0.5, 0.6],
            [0.2, 0.2, 0.1, 0.2],
            [0.8, 0.2, 0.1, 0.2],
        ]),
        1,
        6,
    );
    assert_eq!(table.under([0.25, 0.3]), Some(1));
    assert_eq!(table.under([0.5, 0.6]), Some(0));
    assert_eq!(table.under([0.795, 0.3]), Some(2), "just beside it");
    assert_eq!(table.under([0.7, 0.9]), None);
    assert!(table.fill(1) > table.fill(0), "a big one is lit fainter");
    assert_eq!(table.fill(99), 0.22);
}

#[test]
fn cursors_move_by_keys_stick_pointer_and_click() {
    let mut table = Table::new(&room(&[]), 1, 6);
    let start = table.hands[0];
    let keys = ArcadeInput {
        left: true,
        up: true,
        ..ArcadeInput::default()
    };
    table.steer(&keys, 0.05);
    assert!(table.hands[0][0] < start[0] && table.hands[0][1] < start[1]);

    let pointing = ArcadeInput {
        pointer_x: Some(0.2),
        pointer_y: Some(0.3),
        ..ArcadeInput::default()
    };
    table.steer(&pointing, 0.01);
    assert!(table.hands[0][0] > 0.3, "it travels there");
    table.steer(
        &ArcadeInput {
            launch: true,
            ..pointing
        },
        0.01,
    );
    assert_eq!(table.hands[0], [0.2, 0.3], "a click lands where it points");
    // A hand whose height is not known only goes across.
    let across = ArcadeInput {
        pointer_x: Some(0.6),
        pointer_y: Some(f32::NAN),
        ..ArcadeInput::default()
    };
    for _ in 0..40 {
        table.steer(&across, 0.05);
    }
    assert!((table.hands[0][0] - 0.6).abs() < 1e-5);
    assert!((table.hands[0][1] - 0.3).abs() < 1e-5);

    let p2 = table.hands[1];
    let aim = crate::arcade::PadAim {
        axis_x: 1.0,
        axis_y: 1.0,
        launch: false,
    };
    table.steer(
        &ArcadeInput {
            player2: Some(aim),
            ..ArcadeInput::default()
        },
        0.05,
    );
    assert!(table.hands[1][0] > p2[0] && table.hands[1][1] < p2[1]);
}

#[test]
fn a_step_is_never_longer_than_a_20th_of_a_second() {
    let mut table = Table::new(&room(&[]), 1, 6);
    assert_eq!(table.begin(9.0), MAX_STEP);
    assert_eq!(table.begin(f32::NAN), 0.0);
    assert_eq!(table.steps, 2);
    for _ in 0..40 {
        table.play_sfx(ArcadeSfx::PowerUp);
    }
    assert_eq!(table.sfx.len(), 32);
    table.buzz(0, RumblePulse::TAP);
    table.buzz(0, RumblePulse::BRICK);
    assert_eq!(
        table.rumble[0],
        Some(RumblePulse::TAP.merge(RumblePulse::BRICK))
    );
}

#[test]
fn a_small_surface_has_room_for_two_and_six_large_ones_for_eight() {
    assert_eq!(room_for(&room(&[[0.4, 0.4, 0.1, 0.15]])), 2);
    let large = |i: usize| {
        [
            0.02 + 0.33 * (i % 3) as f32,
            0.05 + 0.5 * (i / 3) as f32,
            0.3,
            0.4,
        ]
    };
    assert_eq!(room_for(&room(&[0, 1, 2, 3, 4, 5].map(large))), 8);
}

#[test]
fn words_keep_to_the_projector_in_front_of_the_player() {
    let mut two = room(&[]);
    assert_eq!(words_span(&two), [0.0, 1.0], "one surface to itself");
    two.projectors = vec![[0.0, 0.0, 0.45, 1.0], [0.5, 0.0, 0.5, 1.0]];
    let table = Table::new(&two, 1, 6);
    assert_eq!(table.span, [0.5, 1.0], "the nearer of the two");
    let (middle, half) = table.bar(1.0);
    assert!(middle - half > 0.5 && middle + half < 1.0);
    // One that starts further down does not show the top line.
    two.projectors[1][1] = 0.3;
    assert_eq!(words_span(&two), [0.0, 0.45]);
}

#[test]
fn words_are_written_beside_the_clutter() {
    let mut kit = room(&[]);
    let [x0, x1, y0, y1] = [0.4, 0.5, 0.2, 0.6];
    kit.room_features = vec![crate::game::StageFeature {
        id: "clutter-1".to_string(),
        kind: "clutter".to_string(),
        output_id: "left".to_string(),
        outline_flat: vec![x0, y0, x1, y0, x1, y1, x0, y1],
        keep_dark: true,
        score: 0.5,
    }];
    assert_eq!(middle_span(&kit), [0.5, 1.0], "the wider side");
    assert_eq!(clear_span(&kit, [0.0, 1.0], 0.7, 0.9), [0.0, 1.0], "above");
    kit.room_features[0].outline_flat = vec![0.1, 0.0, 0.9, 0.0, 0.9, 1.0, 0.1, 1.0];
    assert_eq!(middle_span(&kit), [0.0, 1.0], "no room beside it");
}

#[test]
fn a_ring_waits_beside_the_dark_and_under_the_scores() {
    let dark = [[0.4, 0.2, 0.5, 0.6], [0.0, -1.0, 1.0, 0.1]];
    let clear = |p: [f32; 2]| !((0.4..0.5).contains(&p[0]) && (0.2..0.6).contains(&p[1]));
    assert_eq!(in_sight(&dark, [0.8, 0.5], 1.6), [0.8, 0.5], "in the light");
    for x in [0.41, 0.45, 0.49] {
        let seen = in_sight(&dark, [x, 0.4], 1.6);
        assert!(clear(seen) && (seen[0] - x).abs() < 0.1, "{seen:?}");
    }
    let top = in_sight(&dark, [0.8, 0.02], 1.6);
    assert!(top[1] > 0.12 && top[1] < 0.15, "{top:?}");
}
