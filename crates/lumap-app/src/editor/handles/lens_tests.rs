#![allow(clippy::unwrap_used)]
use super::*;

fn view() -> Rect {
    Rect::from_min_size(pos2(100.0, 60.0), vec2(700.0, 420.0))
}

/// The glass with its rim lies in the canvas and beside the pointer.
fn fits(view: Rect, pointer: Pos2) {
    let lens = place(view, pointer).unwrap();
    let whole = lens.radius + RIM;
    let around = Rect::from_center_size(lens.centre, vec2(whole, whole) * 2.0);
    assert!(
        view.expand(0.01).contains_rect(around),
        "{lens:?} leaves {view:?} for a pointer at {pointer:?}"
    );
    assert!(
        lens.centre.distance(pointer) > whole + 10.0,
        "{lens:?} is under a pointer at {pointer:?}"
    );
}

#[test]
fn the_glass_never_covers_the_pointer_and_never_leaves_the_canvas() {
    let small = Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 150.0));
    for view in [view(), small] {
        for corner in [
            view.left_top(),
            view.right_top(),
            view.left_bottom(),
            view.right_bottom(),
        ] {
            fits(view, corner);
            // Dragged on past the canvas.
            fits(view, corner + (corner - view.center()) * 0.3);
        }
        for across in 0..=20u8 {
            for down in 0..=20u8 {
                let at = vec2(f32::from(across), f32::from(down)) / 20.0;
                fits(view, view.min + view.size() * at);
            }
        }
    }
}

#[test]
fn a_canvas_too_small_for_the_glass_has_none() {
    let tiny = Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 60.0));
    assert_eq!(place(tiny, tiny.center()), None);
}

#[test]
fn a_line_is_cut_to_the_glass() {
    let centre = pos2(50.0, 50.0);
    let [a, b] = within(pos2(-1000.0, 50.0), pos2(1000.0, 50.0), centre, 20.0).unwrap();
    assert!((a.x - 30.0).abs() < 0.01 && (b.x - 70.0).abs() < 0.01);
    assert_eq!(
        within(pos2(0.0, 0.0), pos2(100.0, 0.0), centre, 20.0),
        None,
        "past it"
    );
    let inside = within(pos2(45.0, 50.0), pos2(55.0, 50.0), centre, 20.0).unwrap();
    assert_eq!(inside, [pos2(45.0, 50.0), pos2(55.0, 50.0)]);
}

#[test]
fn the_picture_in_the_glass_ends_where_the_picture_does() {
    let centre = pos2(0.0, 0.0);
    let whole = Rect::from_min_max(pos2(-10.0, -300.0), pos2(500.0, 300.0));
    let mesh = disc(whole, centre, 50.0, egui::TextureId::default());
    assert!(mesh.is_valid() && !mesh.is_empty());
    for v in &mesh.vertices {
        assert!(whole.expand(0.01).contains(v.pos));
        assert!(v.pos.distance(centre) <= 50.01);
        assert!((-0.001..=1.001).contains(&v.uv.x) && (-0.001..=1.001).contains(&v.uv.y));
    }
    let away = Rect::from_min_max(pos2(200.0, 200.0), pos2(300.0, 300.0));
    assert!(disc(away, centre, 50.0, egui::TextureId::default()).is_empty());
}

#[test]
fn the_strips_stay_inside_the_circle() {
    let centre = pos2(80.0, 90.0);
    let all = strips(centre, 56.0);
    assert!(all.len() > 50);
    for s in &all {
        for p in [s.left_top(), s.right_bottom()] {
            assert!(p.distance(centre) <= 56.01, "{p:?}");
        }
    }
}
