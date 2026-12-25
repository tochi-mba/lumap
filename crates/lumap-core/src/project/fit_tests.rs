use super::*;
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::{demo_project, Playback, Source};
use crate::warp::Quad;

const HD: (u32, u32) = (1920, 1080);

fn boxed(x0: f64, y0: f64, x1: f64, y1: f64) -> WarpKind {
    WarpKind::Quad(Quad {
        corners: [
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ],
    })
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-9, "{a} is not {b}");
}

fn near_crop(c: Crop, [x, y, w, h]: [f64; 4]) {
    for (a, b) in [(c.x, x), (c.y, y), (c.w, w), (c.h, h)] {
        assert!((a - b).abs() < 1e-9, "{c:?} is not {:?}", [x, y, w, h]);
    }
}

fn placed(mode: FitMode, part: Crop, picture: (u32, u32), warp: &WarpKind) -> Placed {
    Fit::of(mode).place(part, picture, &shown(warp, &[], HD).unwrap())
}

#[test]
fn a_square_photo_on_a_wide_wall_by_hand() {
    // The wall is 16:9, so a square photo keeps 9/16 of its height. The 7/16 that go are
    // taken 42 % from the top: 0.4375 * 0.42 = 0.18375.
    let wall = boxed(0.0, 0.0, 1.0, 1.0);
    let fill = placed(FitMode::Fill, Crop::default(), (1000, 1000), &wall);
    near_crop(fill.crop, [0.0, 0.18375, 1.0, 0.5625]);
    assert_eq!(fill.edge, None, "nothing beside it");
    // Whole: the wall is 16/9 photos wide, 7/18 of one on each side.
    let whole = placed(FitMode::Whole, Crop::default(), (1000, 1000), &wall);
    near_crop(whole.crop, [-7.0 / 18.0, 0.0, 16.0 / 9.0, 1.0]);
    let edge = whole.edge.unwrap();
    assert_eq!(edge.part, Crop::default());
    near(edge.soft[0], 16.0 / 9.0 / 1920.0);
    assert_eq!(edge.cover(0.0, 0.5), 1.0, "the picture's own edge is lit");
    assert_eq!(edge.cover(0.5, 0.0), 1.0);
    near(edge.cover(-0.5 * edge.soft[0], 0.5), 0.5);
    assert_eq!(edge.cover(-edge.soft[0] * 1.01, 0.5), 0.0, "then a bar");
    // Half of a thousandth inside the edge: the middle of the picture's first pixel.
    let (x, y) = edge.nearest(-0.2, 0.3, (1000, 1000));
    near(x, 0.0005);
    near(y, 0.3);
    near(edge.nearest(1.2, 0.3, (1000, 1000)).0, 0.9995);
    // Stretched: the crop as it is.
    let part = Crop {
        x: 0.1,
        y: 0.2,
        w: 0.3,
        h: 0.4,
    };
    let stretch = placed(FitMode::Stretch, part, (1000, 1000), &wall);
    assert_eq!((stretch.crop, stretch.edge), (part, None));
}

#[test]
fn a_wide_photo_on_a_door_and_a_strip_by_hand() {
    // 384 by 864 pixels of door: 4:9. A 16:9 photo keeps a quarter of its width.
    let door = boxed(0.1, 0.1, 0.3, 0.9);
    near(shown(&door, &[], HD).unwrap().aspect, 4.0 / 9.0);
    let fill = placed(FitMode::Fill, Crop::default(), (1920, 1080), &door);
    near_crop(fill.crop, [0.375, 0.0, 0.25, 1.0]);
    let whole = placed(FitMode::Whole, Crop::default(), (1920, 1080), &door);
    near_crop(whole.crop, [0.0, -1.5, 1.0, 4.0]);
    // A focus at either end holds that end of the picture against that end of the surface.
    let mut fit = Fit::of(FitMode::Fill);
    let seen = shown(&door, &[], HD).unwrap();
    for (focus, x) in [(0.0, 0.0), (1.0, 0.75), (7.0, 0.75)] {
        fit.focus.x = focus;
        let crop = fit.place(Crop::default(), (1920, 1080), &seen).crop;
        near_crop(crop, [x, 0.0, 0.25, 1.0]);
    }
    // A strip ten times as wide as it is tall.
    let strip = boxed(0.0, 0.5, 1.0, 0.5 + 192.0 / 1080.0);
    let fill = placed(FitMode::Fill, Crop::default(), (1000, 1000), &strip);
    near_crop(fill.crop, [0.0, 0.42 * 0.9, 1.0, 0.1]);
}

#[test]
fn the_crop_that_exists_is_the_picture_that_is_fitted() {
    // The right half of a 2000 by 1000 picture is square, as in the first test.
    let half = Crop {
        x: 0.5,
        y: 0.0,
        w: 0.5,
        h: 1.0,
    };
    let wall = boxed(0.0, 0.0, 1.0, 1.0);
    let fill = placed(FitMode::Fill, half, (2000, 1000), &wall);
    near_crop(fill.crop, [0.5, 0.18375, 0.5, 0.5625]);
    let whole = placed(FitMode::Whole, half, (2000, 1000), &wall);
    near_crop(whole.crop, [0.5 - 0.5 * 7.0 / 18.0, 0.0, 8.0 / 9.0, 1.0]);
    assert_eq!(
        whole.edge.unwrap().part,
        half,
        "the left half is a bar, not picture"
    );
}

/// Where a panel `wide` by `tall`, its middle `off` to the side at distance 3 and turned
/// `degrees` about its upright, falls on an HD projector of throw [`THROW`].
fn turned(wide: f64, tall: f64, off: f64, degrees: f64) -> WarpKind {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let at = |x: f64, y: f64| {
        let (x, z) = (off + x * wide / 2.0 * cos, 3.0 + x * wide / 2.0 * sin);
        Vec2::new(
            0.5 + THROW * x / z,
            0.5 + THROW * (y * tall / 2.0) / z * 1920.0 / 1080.0,
        )
    };
    WarpKind::Quad(Quad {
        corners: [at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)],
    })
}

#[test]
fn a_leaning_panel_is_measured_as_the_panel_it_is() {
    for degrees in [0.0, 20.0, -45.0, 60.0] {
        for off in [-0.4, 0.0, 0.4] {
            let seen = shown(&turned(0.6, 1.0, off, degrees), &[], HD).unwrap();
            assert!(
                (seen.aspect - 0.6).abs() < 1e-6,
                "turned {degrees} at {off}: {}",
                seen.aspect
            );
        }
    }
}

#[test]
fn a_curve_is_as_long_as_it_is_and_a_flat_mesh_is_its_quad() {
    let quad = turned(0.6, 1.0, 0.1, 30.0);
    let flat = shown(&quad, &[], HD).unwrap().aspect;
    let mut mesh = quad.to_bezier(1, 1).unwrap();
    let meshed = shown(&WarpKind::Bezier(mesh.clone()), &[], HD).unwrap();
    assert!((meshed.aspect - flat).abs() < 1e-6, "{}", meshed.aspect);
    // The top and the bottom bowed the same way: longer, so the surface is wider.
    for j in 0..4 {
        for i in 1..3 {
            let p = mesh.point(i, j).unwrap();
            mesh.set_point(i, j, Vec2::new(p.x, p.y + 0.1));
        }
    }
    let bowed = shown(&WarpKind::Bezier(mesh.clone()), &[], HD).unwrap();
    assert!(bowed.aspect > flat * 1.02, "{} from {flat}", bowed.aspect);
    mesh.control_points.pop();
    assert_eq!(shown(&WarpKind::Bezier(mesh), &[], HD), None);
}

#[test]
fn a_window_mask_is_what_is_filled_and_a_hole_is_not_asked() {
    let wall = boxed(0.0, 0.0, 1.0, 1.0);
    let of = |x0: f64, x1: f64| {
        vec![
            Vec2::new(x0, 0.0),
            Vec2::new(x1, 0.0),
            Vec2::new(x1, 1.0),
            Vec2::new(x0, 1.0),
        ]
    };
    let window = [Mask::window(of(0.5, 1.0))];
    let seen = shown(&wall, &window, HD).unwrap();
    near(seen.aspect, 8.0 / 9.0);
    assert_eq!(seen.area, [0.5, 0.0, 1.0, 1.0]);
    // An 8:9 picture is exactly the window: its 0 to 1 is the surface's 0.5 to 1.
    let fit = Fit::of(FitMode::Whole).place(Crop::default(), (800, 900), &seen);
    near_crop(fit.crop, [-1.0, 0.0, 2.0, 1.0]);
    assert_eq!(
        fit.edge, None,
        "what is past the picture is behind the mask"
    );
    let hole = [Mask::hole(of(0.5, 1.0))];
    assert_eq!(shown(&wall, &hole, HD).unwrap().area, [0.0, 0.0, 1.0, 1.0]);
    let shut = [Mask::window(of(0.5, 0.505))];
    assert_eq!(shown(&wall, &shut, HD).unwrap().area, [0.0, 0.0, 1.0, 1.0]);
}

#[test]
fn from_one_fit_to_another_the_picture_never_jumps() {
    let door = shown(&boxed(0.1, 0.1, 0.3, 0.9), &[], HD).unwrap();
    let mut fit = Fit::default();
    let mut last: Option<Placed> = None;
    for step in 0..=200 {
        fit.set_number(f64::from(step) / 100.0);
        near(fit.number(), f64::from(step) / 100.0);
        let now = fit.place(Crop::default(), (1920, 1080), &door);
        if let Some(was) = last {
            for (a, b) in [
                (was.crop.x, now.crop.x),
                (was.crop.y, now.crop.y),
                (was.crop.w, now.crop.w),
                (was.crop.h, now.crop.h),
            ] {
                assert!((a - b).abs() < 0.031, "step {step}: {was:?} to {now:?}");
            }
        }
        last = Some(now);
    }
    assert_eq!(fit.mode, FitMode::Whole);
    fit.set_number(1.0 - 1e-12);
    assert_eq!((fit.mode, fit.toward_next), (FitMode::Fill, 0.0));
    fit.set_number(9.0);
    assert_eq!(fit.number(), 2.0);
}

#[test]
fn a_surface_with_no_shape_or_a_share_of_a_picture_is_left_as_it_is() {
    let mut s = demo_project().surfaces[0].clone();
    s.fit = Fit::of(FitMode::Fill);
    s.warp = boxed(0.5, 0.0, 0.5, 1.0);
    assert_eq!(shown(&s.warp, &[], HD), None);
    let kept = Placed {
        crop: s.crop,
        edge: None,
    };
    assert_eq!(s.placed(HD, (100, 100)), kept);
    s.warp = boxed(0.0, 0.0, 1.0, 1.0);
    assert_ne!(s.placed(HD, (100, 100)), kept);
    assert_eq!(s.placed(HD, (0, 100)), kept, "a picture with no size");
    s.source_quad = Some(Quad::full_frame().corners);
    assert_eq!(s.placed(HD, (100, 100)), kept);
}

fn patch(address: &str, value: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(address).unwrap(),
        value,
    }
}

#[test]
fn the_fit_is_a_live_value_by_number_or_by_name() {
    let mut p = demo_project();
    let fit = ParamAddress::parse("/surface/wall-left/fit").unwrap();
    assert_eq!(p.get_param(&fit), Some(ParamValue::Number(0.0)));
    p.apply_patch(&patch("/surface/wall-left/fit", ParamValue::Number(1.5)))
        .unwrap();
    assert_eq!(p.get_param(&fit), Some(ParamValue::Number(1.5)));
    p.apply_patch(&patch(
        "/surface/wall-left/fit",
        ParamValue::Text("Whole".into()),
    ))
    .unwrap();
    assert_eq!(p.surface("wall-left").unwrap().fit, Fit::of(FitMode::Whole));
    for (axis, sent, held) in [("x", 0.25, 0.25), ("y", 4.0, 1.0)] {
        let address = format!("/surface/wall-left/focus/{axis}");
        p.apply_patch(&patch(&address, ParamValue::Number(sent)))
            .unwrap();
        assert_eq!(
            p.get_param(&ParamAddress::parse(&address).unwrap()),
            Some(ParamValue::Number(held))
        );
    }
    let before = p.clone();
    for bad in [
        patch("/surface/wall-left/fit", ParamValue::Text("wide".into())),
        patch("/surface/wall-left/fit", ParamValue::Number(f64::NAN)),
        patch("/surface/wall-left/focus/z", ParamValue::Number(0.5)),
    ] {
        assert!(p.apply_patch(&bad).is_err(), "{bad:?}");
    }
    assert_eq!(p, before);
}

#[test]
fn a_cue_moves_the_fit_there_over_its_fade() {
    let mut p = demo_project();
    p.surface_mut("wall-left").unwrap().fit = Fit::of(FitMode::Fill);
    let cue = crate::cues::Cue {
        id: "whole".into(),
        name: String::new(),
        fade_seconds: 2.0,
        follow_seconds: None,
        wait_for_go: false,
        role: None,
        values: [(
            "/surface/wall-left/fit".to_string(),
            ParamValue::Number(2.0),
        )]
        .into(),
    };
    let mut runner = crate::cues::CueRunner::default();
    runner.go(&p, &cue, 0, 10.0);
    for (now, number) in [(10.5, 1.25), (11.0, 1.5), (12.0, 2.0)] {
        for patch in runner.tick(now) {
            p.apply_patch(&patch).unwrap();
        }
        assert_eq!(p.surface("wall-left").unwrap().fit.number(), number);
    }
}

#[test]
fn a_file_without_a_fit_opens_stretched_and_is_written_without_one() {
    let p = demo_project();
    let text = p.to_toml().unwrap();
    assert!(!text.contains("surfaces.fit"), "{text}");
    let back = Project::from_toml(&text).unwrap();
    assert!(back.surfaces.iter().all(|s| s.fit.is_stretch()));
    let mut chosen = p.clone();
    chosen.surfaces[0].fit = Fit::of(FitMode::Fill);
    let text = chosen.to_toml().unwrap();
    assert!(text.contains("mode = \"fill\""), "{text}");
    assert!(!text.contains("toward_next"), "{text}");
    assert_eq!(Project::from_toml(&text).unwrap(), chosen);
}

#[test]
fn what_is_put_on_a_surface_brings_the_fit_that_suits_it() {
    let mut p = demo_project();
    let photo = |id: &str| Source {
        id: id.into(),
        kind: SourceKind::Image {
            path: format!("{id}.png"),
        },
    };
    p.sources.extend([photo("one"), photo("two")]);
    p.sources.push(Source {
        id: "film".into(),
        kind: SourceKind::Video {
            path: "film.mp4".into(),
            playback: Playback::default(),
        },
    });
    p.sources.push(Source {
        id: "desk".into(),
        kind: SourceKind::Camera {
            device: String::new(),
        },
    });
    let mode = |p: &Project| p.surface("wall-left").unwrap().fit.mode;
    let grid = p.surface("wall-left").unwrap().source.clone();
    for (source, expected) in [
        ("one", FitMode::Fill),
        ("desk", FitMode::Whole),
        ("film", FitMode::Fill),
        (grid.as_str(), FitMode::Stretch),
        ("one", FitMode::Fill),
    ] {
        assert!(p.put_on("wall-left", source));
        assert_eq!(mode(&p), expected, "{source}");
        assert_eq!(p.surface("wall-left").unwrap().source, source);
    }
    // The same picture put on again changes nothing, the focus included.
    p.surface_mut("wall-left").unwrap().fit.focus.x = 0.9;
    let before = p.clone();
    assert!(p.put_on("wall-left", "one"));
    assert_eq!(p, before);
    // Another photo starts in the middle; a choice made by hand stays for it.
    p.put_on("wall-left", "two");
    assert_eq!(p.surface("wall-left").unwrap().fit, Fit::of(FitMode::Fill));
    p.surface_mut("wall-left").unwrap().fit.mode = FitMode::Whole;
    p.put_on("wall-left", "one");
    assert_eq!(mode(&p), FitMode::Whole);
    assert!(!p.put_on("nowhere", "one"));
}

#[test]
fn a_stretch_picked_by_hand_stays_for_the_next_photo_and_in_the_file() {
    let mut p = demo_project();
    for id in ["one", "two"] {
        p.sources.push(Source {
            id: id.into(),
            kind: SourceKind::Image {
                path: format!("{id}.png"),
            },
        });
    }
    p.put_on("wall-left", "one");
    let picked = Fit {
        chosen: true,
        ..Fit::of(FitMode::Stretch)
    };
    p.surface_mut("wall-left").unwrap().fit = picked;
    let mut p = Project::from_toml(&p.to_toml().unwrap()).unwrap();
    assert_eq!(p.surface("wall-left").unwrap().fit, picked);
    p.put_on("wall-left", "two");
    assert_eq!(p.surface("wall-left").unwrap().fit, picked);
}

#[test]
fn a_painted_stroke_stays_under_the_hand_whatever_the_fit() {
    let mut p = demo_project();
    p.surface_mut("wall-left").unwrap().fit = Fit::of(FitMode::Whole);
    let s = p.surface("wall-left").unwrap().clone();
    let plain = Placed {
        crop: s.crop,
        edge: None,
    };
    assert_ne!(p.placed(&s, HD, (100, 100)), plain);
    let at = p.sources.iter().position(|x| x.id == s.source).unwrap();
    p.sources[at].kind = SourceKind::RoomView {
        content: "bars".into(),
    };
    assert_eq!(p.placed(&s, HD, (100, 100)), plain);
}
