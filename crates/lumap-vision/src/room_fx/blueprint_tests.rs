#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::room_fx::wonder_kit::fixture::{bare, lit, reads_the_room, room};
use crate::room_fx::{Lamp, Lamps};

#[test]
fn the_blueprint_reads_the_room() {
    reads_the_room(Blueprint::new, 40);
}

#[test]
fn the_pen_draws_the_shelf_then_its_construction_lines_cross_the_wall() {
    let fields = room(0);
    let mut bp = Blueprint::new(&fields, 1);
    assert!(bp.line_count() > 200);
    // The shelf: two construction lines, a dimension line and two ticks.
    assert_eq!(bp.mark_count(), 5);
    // Its length in the picture's own pixels, never a made-up size of the real thing.
    let notes: Vec<&str> = bp.notes().collect();
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("SHELF ") && n.ends_with(" PX")),
        "{notes:?}"
    );
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        ..Drive::default()
    };
    let mut drawn = Vec::new();
    let mut guide_at = None;
    let mut inside = 0;
    for i in 0..600 {
        bp.render(&mut out, &fields, &step);
        drawn.push(lit(&out));
        if i == 150 {
            // Fifteen seconds in, the drawing is done: what stands off the wall is hatched.
            inside = (104..126)
                .flat_map(|x| (44..66).map(move |y| (x, y)))
                .filter(|(x, y)| out.get(*x, *y)[3] > 0)
                .count();
        }
        // Far right of the shelf's end, on its line, and on no edge of the room.
        if guide_at.is_none() && out.get(140, 30)[3] > 0 {
            guide_at = Some(i);
        }
    }
    // The drawing grows as the pen runs.
    assert!(drawn[10] < drawn[30], "{} then {}", drawn[10], drawn[30]);
    assert!(
        guide_at.is_some(),
        "the shelf's construction line reaches across the wall"
    );
    let guide_at = guide_at.unwrap();
    assert!(guide_at > 5, "not before the shelf is drawn");
    assert!(inside > 20, "{inside} shaded pixels in the box");
    // Then the pen lifts the drawing off, and the wall is bare for a moment.
    let mut bare_seen = false;
    for _ in 0..3000 {
        bp.render(&mut out, &fields, &step);
        if lit(&out) == 0 {
            bare_seen = true;
            break;
        }
    }
    assert!(bare_seen);
}

#[test]
fn the_finished_drawing_unfolds_by_itself_and_folds_away() {
    let fields = room(0);
    let mut bp = Blueprint::new(&fields, 1);
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        ..Drive::default()
    };
    let open: Vec<bool> = (0..300)
        .map(|_| {
            bp.render(&mut out, &fields, &step);
            bp.unfolded() > 0.9
        })
        .collect();
    assert!(!open[50], "flat while it is being drawn");
    assert!(open.iter().filter(|o| **o).count() > 60, "out for seconds");
    assert!(!open[299], "and folded away again within half a minute");
}

#[test]
fn a_bare_wall_has_nothing_to_draw_and_a_trigger_starts_over() {
    let fields = bare();
    let mut bp = Blueprint::new(&fields, 1);
    assert_eq!(bp.line_count(), 0);
    let mut out = Rgba::default();
    bp.render(&mut out, &fields, &Drive::default());
    assert_eq!(lit(&out), 0);
    let fields = room(1);
    let mut bp = Blueprint::new(&fields, 1);
    let run = |bp: &mut Blueprint, out: &mut Rgba, trigger: f32| {
        bp.render(
            out,
            &fields,
            &Drive {
                dt: 0.1,
                trigger,
                ..Drive::default()
            },
        );
        lit(out)
    };
    for _ in 0..50 {
        run(&mut bp, &mut out, 0.0);
    }
    let before = lit(&out);
    let after = run(&mut bp, &mut out, 1.0);
    assert!(
        after < before,
        "a pulled trigger starts a new drawing: {after} < {before}"
    );
}

/// Controllers at these places, numbered in order, one of them (if any) just pulled.
fn lamps(at: &[[f32; 2]], pulled: Option<usize>) -> Lamps {
    at.iter()
        .enumerate()
        .map(|(i, pos)| Lamp {
            number: i as u8,
            pos: *pos,
            rgb: [1.0, 0.0, 0.0],
            trigger: if pulled == Some(i) { 1.0 } else { 0.0 },
            ..Lamp::default()
        })
        .collect()
}

#[test]
fn every_controller_is_measured_from_the_nearest_edge() {
    let f = room(0);
    let mut print = Blueprint::new(&f, 1);
    let mut out = Rgba::default();
    let at = [[50.0, 60.0], [140.0, 15.0]];
    let drive = Drive {
        lamps: lamps(&at, None),
        ..Drive::default()
    };
    print.render(&mut out, &f, &drive);
    for p in at {
        let mark = out.get(p[0] as u32, p[1] as u32);
        assert!(mark[3] > 0 && mark[0] > mark[2], "{mark:?} in its own red");
    }
    // Half way from the first one up to the shelf (row 30): on its dimension line.
    let line = (48..53).any(|x| out.get(x, 45)[3] > 0);
    assert!(line);
}

#[test]
fn blueprint_ignores_isolated_specks_and_clips_inside_solid_unreached_tv() {
    use crate::image::Gray;
    use crate::room_fx::nature::fixture::fields;

    // Isolated 2x2 decode specks alone produce zero lines.
    let specks = Gray::from_fn(160, 90, |x, y| {
        if ((20..22).contains(&x) && (20..22).contains(&y))
            || ((110..113).contains(&x) && y == 60)
        {
            255
        } else {
            0
        }
    });
    let speck_fields = fields((160, 90), Some(&specks), None, None, &[]);
    let speck_bp = Blueprint::new(&speck_fields, 1);
    assert_eq!(speck_bp.line_count(), 0, "tiny specks must be ignored");

    // Solid unreached TV with a shelf crossing beside it: zero bleed inside TV.
    let tv = Gray::from_fn(160, 90, |x, y| {
        if (60..110).contains(&x) && (25..65).contains(&y) {
            255
        } else {
            0
        }
    });
    let shelf_edges = Gray::from_fn(160, 90, |x, y| {
        if ((10..58).contains(&x) && y == 40) || ((80..82).contains(&x) && (40..42).contains(&y)) {
            255
        } else {
            0
        }
    });
    let tv_fields = fields((160, 90), Some(&shelf_edges), None, Some(&tv), &[]);
    let mut bp = Blueprint::new(&tv_fields, 1);
    assert!(bp.line_count() >= 40, "real shelf line is kept");
    let mut out = Rgba::default();
    let step = Drive {
        dt: 0.1,
        intensity: 1.0,
        ..Drive::default()
    };
    for _ in 0..140 {
        bp.render(&mut out, &tv_fields, &step);
    }
    assert!(lit(&out) > 20, "blueprint renders outside the TV");
    for y in 25..65 {
        for x in 60..110 {
            assert_eq!(
                out.get(x, y),
                [0, 0, 0, 0],
                "bleed inside unreached TV at ({x}, {y})"
            );
        }
    }
}
