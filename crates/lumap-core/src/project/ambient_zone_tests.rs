#![allow(clippy::float_cmp, clippy::unwrap_used)]

use super::*;
use crate::ambient::zones::Zone;
use crate::geom::Vec2;
use crate::mask::Mask;
use crate::params::{ParamAddress, ParamPatch};
use crate::project::{demo_project, ClockFace, Crop, Source, SourceKind};
use crate::warp::{Quad, WarpKind};
use crate::Project;

fn patch(address: &str, value: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(address).unwrap(),
        value,
    }
}

/// One wall, a look behind it and a clock in a corner of it.
fn one_wall() -> Project {
    let mut p = demo_project();
    let wall = p.surfaces[0].id.clone();
    p.surface_mut(&wall).unwrap().warp = WarpKind::Quad(Quad::full_frame());
    p.sources.push(Source {
        id: "glow".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    p.sources.push(Source {
        id: "clock".into(),
        kind: SourceKind::Clock {
            face: ClockFace::default(),
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        },
    });
    let mut back = Piece::new("back", &wall, "glow");
    back.backdrop = true;
    p.ambient.put(back);
    let mut clock = Piece::new("clock", &wall, "clock");
    clock.zone = Some(Zone::new(0.5, 0.25, 0.25, 0.5));
    p.ambient.put(clock);
    p
}

fn drawn<'a>(p: &'a Project, id: &str) -> &'a crate::project::Surface {
    p.surfaces.iter().find(|s| s.id == id).unwrap()
}

#[test]
fn a_zoned_piece_is_drawn_on_its_part_of_its_surface_with_its_whole_picture() {
    let mut p = one_wall();
    let wall = p.surfaces[0].id.clone();
    {
        let s = p.surface_mut(&wall).unwrap();
        s.crop = Crop {
            x: 0.1,
            y: 0.1,
            w: 0.5,
            h: 0.5,
        };
        s.masks = vec![Mask::hole(vec![
            Vec2::new(0.5, 0.25),
            Vec2::new(0.75, 0.25),
            Vec2::new(0.75, 0.75),
        ])];
    }
    let host = p.surface(&wall).unwrap().clone();
    let zone = p.ambient.piece("clock").unwrap().zone.unwrap();
    let mixed = p.with_ambient(1.0);

    let clock = drawn(&mixed, "ambient-piece-clock");
    assert_eq!(clock.warp, zone.warp(&host.warp));
    assert!(
        (clock.warp.uv_to_output(Vec2::new(0.0, 0.0)) - Vec2::new(0.5, 0.25)).length() < 1e-12,
        "on a full-frame wall the zone is where it says"
    );
    assert_eq!(clock.crop, Crop::default(), "its whole picture");
    assert_eq!(clock.source_quad, None);
    assert_eq!(clock.masks, vec![zone.mask(&host.masks[0])]);
    assert_eq!(clock.masks[0].points[0], Vec2::new(0.0, 0.0));

    // A piece without a zone borrows everything, as before.
    let back = drawn(&mixed, "ambient-piece-back");
    assert_eq!(back.warp, host.warp);
    assert_eq!(back.crop, host.crop);

    assert_eq!(
        p.ambient_piece_warp(p.ambient.piece("clock").unwrap()),
        Some(zone.warp(&host.warp))
    );
    assert_eq!(
        p.ambient_piece_warp(p.ambient.piece("back").unwrap()),
        Some(host.warp)
    );
    assert_eq!(p.ambient_piece_warp(&Piece::new("x", "gone", "glow")), None);
}

#[test]
fn a_backdrop_clears_behind_a_clock_that_shares_its_surface() {
    let p = one_wall();
    let mixed = p.with_ambient(1.0);
    let back = drawn(&mixed, "ambient-piece-back");
    let clear: Vec<&Mask> = back.masks.iter().filter(|m| m.subtract).collect();
    assert_eq!(clear.len(), 1, "one hole, for the clock");
    // The hole is the clock's zone and a little more, in the backdrop's own space.
    let xs: Vec<f64> = clear[0].points.iter().map(|q| q.x).collect();
    let ys: Vec<f64> = clear[0].points.iter().map(|q| q.y).collect();
    let ((x0, x1), (y0, y1)) = (lo_hi(&xs), lo_hi(&ys));
    assert!(x0 < 0.5 && x0 > 0.45 && x1 > 0.75 && x1 < 0.8, "{x0} {x1}");
    assert!(y0 < 0.25 && y0 > 0.2 && y1 > 0.75 && y1 < 0.8, "{y0} {y1}");
    // The clock itself has no hole.
    assert!(drawn(&mixed, "ambient-piece-clock").masks.is_empty());
}

fn lo_hi(v: &[f64]) -> (f64, f64) {
    (
        v.iter().copied().fold(f64::INFINITY, f64::min),
        v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    )
}

#[test]
fn a_zone_and_more_hours_survive_the_file_and_are_left_out_when_unset() {
    let mut p = one_wall();
    let plain = toml::to_string(&p.ambient).unwrap();
    assert!(!plain.contains("more_hours"));
    assert_eq!(plain.matches("zone").count(), 1, "only the clock has one");
    let dawn = day_part("dawn").unwrap();
    let dusk = day_part("dusk").unwrap();
    p.ambient.pieces[1].set_spans(&[dawn.hours, dusk.hours]);
    let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(back.ambient, p.ambient);
    assert_eq!(back.ambient.pieces[1].more_hours, vec![dusk.hours]);
}

#[test]
fn a_piece_shows_in_every_part_of_the_day_it_is_given() {
    let part = |name: &str| day_part(name).unwrap();
    let mut piece = Piece::new("p", "s", "src");
    assert!(piece.spans().is_empty());
    assert!(!piece.in_part(part("dawn")), "all day is no part by name");

    piece.toggle_part(part("morning"));
    piece.toggle_part(part("evening"));
    assert_eq!(piece.hours, Some(part("morning").hours));
    assert_eq!(piece.more_hours, vec![part("evening").hours]);
    assert!(piece.in_part(part("morning")) && piece.in_part(part("evening")));
    assert!(piece.shows_at(Some(8.0)) && piece.shows_at(Some(21.0)));
    assert!(!piece.shows_at(Some(12.0)));
    assert!(piece.shows_at(None), "not asked about the hour: it counts");

    // Taking the first out leaves the second; taking the last out is all day again.
    piece.toggle_part(part("morning"));
    assert_eq!(piece.spans(), vec![part("evening").hours]);
    assert!(!piece.shows_at(Some(8.0)));
    piece.toggle_part(part("evening"));
    assert_eq!((piece.hours, piece.more_hours.len()), (None, 0));
    assert!(piece.shows_at(Some(12.0)));

    // Every part chosen is all day too, and hours written by hand are kept beside a part.
    for p in &DAY_PARTS {
        piece.toggle_part(p);
    }
    assert!(piece.spans().is_empty());
    let odd = Hours {
        from: 6.5,
        until: 9.0,
    };
    piece.set_spans(&[odd]);
    piece.toggle_part(part("night"));
    assert_eq!(piece.spans(), vec![odd, part("night").hours]);
    piece.toggle_part(part("night"));
    assert_eq!(piece.spans(), vec![odd]);

    // More hours without first hours mean nothing: the piece is shown all day.
    piece.hours = None;
    piece.more_hours = vec![odd];
    assert!(piece.spans().is_empty() && piece.shows_at(Some(12.0)));
}

#[test]
fn a_pieces_and_a_layers_blend_read_and_write_by_name() {
    let mut p = one_wall();
    p.ambient.pieces[0]
        .layers
        .push(PieceLayer::new("glint", "glow"));
    for (address, name, mode) in [
        ("/ambient/piece/back/blend", "screen", BlendMode::Screen),
        ("/ambient/piece/back/blend", " Add ", BlendMode::Add),
        ("/ambient/piece/back/blend", "multiply", BlendMode::Multiply),
        ("/ambient/piece/back/blend", "normal", BlendMode::Normal),
    ] {
        p.apply_patch(&patch(address, ParamValue::Text(name.into())))
            .unwrap();
        assert_eq!(p.ambient.pieces[0].blend_mode, mode);
        assert_eq!(
            p.get_param(&ParamAddress::parse(address).unwrap()),
            Some(ParamValue::Text(name.trim().to_ascii_lowercase()))
        );
    }
    let layer = "/ambient/piece/back/layer/glint/blend";
    p.apply_patch(&patch(layer, ParamValue::Text("add".into())))
        .unwrap();
    assert_eq!(p.ambient.pieces[0].layers[0].blend_mode, BlendMode::Add);
    assert_eq!(
        p.get_param(&ParamAddress::parse(layer).unwrap()),
        Some(ParamValue::Text("add".into()))
    );
    let before = p.clone();
    for (address, value) in [
        ("/ambient/piece/back/blend", ParamValue::Text("glow".into())),
        ("/ambient/piece/back/blend", ParamValue::Number(1.0)),
        (layer, ParamValue::Bool(true)),
    ] {
        assert!(p.apply_patch(&patch(address, value)).is_err(), "{address}");
    }
    assert_eq!(p, before);
}

#[test]
fn a_click_finds_the_piece_drawn_there_not_the_surface_under_it() {
    let mut p = one_wall();
    let wall = p.surfaces[0].id.clone();
    let output = p.surface(&wall).unwrap().output.clone();
    let at = |p: &Project, x: f64, y: f64| {
        p.ambient_piece_at(&output, Vec2::new(x, y))
            .map(|piece| piece.id.clone())
    };
    // The clock's zone is x 0.5..0.75, y 0.25..0.75 of a full-frame wall.
    assert_eq!(at(&p, 0.6, 0.5).as_deref(), Some("clock"));
    // Outside the zone the backdrop behind it answers.
    assert_eq!(at(&p, 0.2, 0.5).as_deref(), Some("back"));
    // Another output has nothing there.
    assert!(p
        .ambient_piece_at("no-such-output", Vec2::new(0.6, 0.5))
        .is_none());
    // A hidden piece gives way to a shown one under it, and answers when it is alone.
    p.ambient.pieces[1].visible = false;
    assert_eq!(at(&p, 0.6, 0.5).as_deref(), Some("back"));
    p.ambient.pieces[0].visible = false;
    assert_eq!(at(&p, 0.6, 0.5).as_deref(), Some("clock"));
    // Off a surface that does not fill the frame there is no piece.
    p.surface_mut(&wall).unwrap().warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.0, 0.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.5, 0.5),
            Vec2::new(0.0, 0.5),
        ],
    });
    assert_eq!(at(&p, 0.9, 0.9), None);
    assert_eq!(at(&p, 0.1, 0.1).as_deref(), Some("back"));
}

#[test]
fn something_dropped_lands_on_the_topmost_surface_there() {
    let p = demo_project();
    // On the right projector the logo (z 1) is over the right wall (z 0).
    let (s, uv) = p.surface_at("right", Vec2::new(0.75, 0.75)).unwrap();
    assert_eq!(s.id, "logo");
    assert!((0.0..=1.0).contains(&uv.x) && (0.0..=1.0).contains(&uv.y));
    let (s, _) = p.surface_at("right", Vec2::new(0.3, 0.3)).unwrap();
    assert_eq!(s.id, "wall-right");
    // A hidden surface is passed over, and off every surface there is none.
    let mut hidden = p.clone();
    hidden.surface_mut("logo").unwrap().visible = false;
    let (s, _) = hidden.surface_at("right", Vec2::new(0.75, 0.75)).unwrap();
    assert_eq!(s.id, "wall-right");
    assert!(p.surface_at("left", Vec2::new(0.01, 0.99)).is_none());
    assert!(p.surface_at("nowhere", Vec2::new(0.5, 0.5)).is_none());
    // A mesh is hit only where it is, not at its nearest point.
    let mut mesh = p.clone();
    let flat = WarpKind::Bezier(crate::warp::BezierMesh::flat(1, 1).unwrap());
    let small = flat.map_points(|v| Vec2::new(0.1 + v.x * 0.3, 0.1 + v.y * 0.3));
    mesh.surface_mut("wall-left").unwrap().warp = small;
    assert!(mesh.surface_at("left", Vec2::new(0.25, 0.25)).is_some());
    assert!(mesh.surface_at("left", Vec2::new(0.8, 0.8)).is_none());
}
