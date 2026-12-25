use super::*;
use crate::solid_soft::SoftSolidSource;
use crate::FrameSource;
use lumap_core::mask::Mask;
use lumap_core::project::{demo_project, Source, SourceKind};
use lumap_core::warp::{Quad, WarpKind};

/// Wide wall, door, square, strip.
const PLACES: [f64; 4] = [16.0 / 9.0, 0.45, 1.0, 8.0];

fn lit(shape: LightShape, aspect: f64, brightness: f32) -> ShapedLight {
    let settings = LightSettings {
        brightness,
        ..LightSettings::new(shape)
    };
    let mut light = ShapedLight::new(settings, [1.0; 4]);
    light.set_aspect(Some(aspect));
    light
}

fn brightest(f: &Frame) -> [u8; 3] {
    let mut top = [0; 3];
    for px in f.rgba.chunks_exact(4) {
        for c in 0..3 {
            top[c] = top[c].max(px[c]);
        }
    }
    top
}

fn border_is_black(f: &Frame) -> bool {
    let (w, h) = (i64::from(f.width), i64::from(f.height));
    (0..w).all(|x| f.pixel(x, 0)[..3] == [0; 3] && f.pixel(x, h - 1)[..3] == [0; 3])
        && (0..h).all(|y| f.pixel(0, y)[..3] == [0; 3] && f.pixel(w - 1, y)[..3] == [0; 3])
}

/// The demo with one light on its left wall.
fn show(light: LightSettings) -> Project {
    let mut p = demo_project();
    p.sources.push(Source {
        id: "lamp".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    light.write(&mut p, "lamp");
    p.surface_mut("wall-left").unwrap().source = "lamp".into();
    p
}

#[test]
fn every_light_is_bright_inside_and_black_before_the_edge_of_any_place() {
    for shape in LightShape::OFFERED {
        for aspect in PLACES {
            let f = lit(shape, aspect, 1.0).frame(3.0);
            assert!(
                brightest(&f)[0] > 200,
                "{shape:?} {aspect}: {:?}",
                brightest(&f)
            );
            assert!(border_is_black(&f), "{shape:?} {aspect}");
            assert!(f.rgba.chunks_exact(4).all(|p| p[3] == 255));
        }
    }
}

#[test]
fn a_light_that_fills_a_wall_has_no_crease_in_its_corners() {
    for shape in [LightShape::PictureLight, LightShape::SoftWash] {
        let f = lit(shape, 1.0, 1.0).frame(0.0);
        // Down the diagonal and beside it the light bends by the same small amount: a crease is
        // a place on the diagonal brighter than the mean of the two beside it.
        let side = i64::from(f.width);
        for d in side / 40..side / 5 {
            let mean = |x: i64, y: i64| -> f64 {
                (0..8)
                    .flat_map(|j| (0..8).map(move |i| (i, j)))
                    .map(|(i, j)| f64::from(f.pixel(x + i, y + j)[0]))
                    .sum::<f64>()
                    / 64.0
            };
            let bend = mean(d, d) - f64::midpoint(mean(d - 6, d + 6), mean(d + 6, d - 6));
            assert!(bend < 14.0, "{shape:?} at {d}: {bend}");
        }
    }
}

#[test]
fn a_light_is_redder_far_from_its_middle() {
    for shape in [LightShape::Lamplight, LightShape::CandleGlow] {
        let f = lit(shape, 1.0, 1.0).frame(0.0);
        let mid = i64::from(f.width / 2);
        let near = f.pixel(mid, mid);
        let far = f.pixel(i64::from(f.width / 6), mid);
        assert!(far[0] > 20 && far[0] < near[0], "{far:?}");
        let warmth = |p: [u8; 4]| f64::from(p[1]) / f64::from(p[0]);
        assert!(warmth(far) < warmth(near), "{shape:?} {near:?} {far:?}");
    }
}

#[test]
fn a_dim_light_spreads_its_steps_instead_of_showing_bands() {
    let f = lit(LightShape::SoftWash, 16.0 / 9.0, 0.12).frame(0.0);
    assert!(brightest(&f)[0] < 60, "{:?}", brightest(&f));
    // Along the ramp from the left edge, neighbours go back and forth between two steps: a
    // banded ramp only ever climbs.
    let row = i64::from(f.height / 2);
    let reds: Vec<u8> = (0..i64::from(f.width / 3))
        .map(|x| f.pixel(x, row)[0])
        .collect();
    let falls = reds.windows(2).filter(|p| p[1] < p[0]).count();
    assert!(falls > 10, "{falls} in {reds:?}");
    assert!(reds.windows(2).all(|p| p[1].abs_diff(p[0]) <= 1));
}

#[test]
fn the_same_second_gives_the_same_picture_and_a_still_light_is_drawn_once() {
    for shape in LightShape::OFFERED {
        let at = |t: f64| lit(shape, 1.5, 1.0).frame(t).rgba.clone();
        assert_eq!(at(12.4), at(12.4), "{shape:?}");
    }
    let mut picture = lit(LightShape::PictureLight, 1.5, 1.0);
    let first = picture.frame(0.0);
    assert!(Arc::ptr_eq(&first, &picture.frame(99.0)));
    let mut candle = lit(LightShape::CandleGlow, 1.5, 1.0);
    let first = candle.frame(0.0);
    assert!(!Arc::ptr_eq(&first, &candle.frame(0.5)));
    candle.set_room(LightRoom {
        night_warmth: None,
        calm: true,
    });
    let still = candle.frame(1.0);
    assert!(Arc::ptr_eq(&still, &candle.frame(1.7)), "reduced motion");
}

#[test]
fn a_masked_surface_has_no_hard_rim() {
    let mut p = show(LightSettings::new(LightShape::SoftWash));
    p.surface_mut("wall-left").unwrap().crop = Crop::default();
    // A round plate: a window mask that leaves an oval of the surface.
    let round: Vec<Vec2> = (0..24)
        .map(|i| {
            let a = std::f64::consts::TAU * f64::from(i) / 24.0;
            Vec2::new(0.5 + 0.45 * a.cos(), 0.5 + 0.45 * a.sin())
        })
        .collect();
    let picture = |p: &Project| {
        let mut src = SoftSolidSource::new("lamp".into(), [1.0; 4]);
        src.set_shown_aspect(crate::shown_aspect(p, "lamp"));
        src.configure_project(p);
        src.frame(0.0).unwrap()
    };
    let at_rim = |f: &Frame| {
        round
            .iter()
            .map(|q| {
                let (x, y) = (q.x * f64::from(f.width), q.y * f64::from(f.height));
                f.pixel(x as i64, y as i64)[0]
            })
            .max()
            .unwrap()
    };
    assert!(at_rim(&picture(&p)) > 40, "nothing to fix");
    p.surface_mut("wall-left").unwrap().masks = vec![Mask::window(round.clone())];
    let masked = picture(&p);
    assert!(at_rim(&masked) < 8, "{}", at_rim(&masked));
    assert!(brightest(&masked)[0] > 150);
}

#[test]
fn a_dragged_corner_gives_the_light_its_new_shape() {
    let mut p = show(LightSettings::new(LightShape::Lamplight));
    let (mut set, errors) = SourceSet::open(&p, std::path::Path::new("."));
    assert!(errors.is_empty());
    let shape = |set: &SourceSet| {
        let f = set.frame("lamp").unwrap();
        f64::from(f.width) / f64::from(f.height)
    };
    set.poll();
    let before = shape(&set);
    p.surface_mut("wall-left").unwrap().warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.4, 0.1),
            Vec2::new(0.5, 0.1),
            Vec2::new(0.5, 0.9),
            Vec2::new(0.4, 0.9),
        ],
    });
    set.sync(&p);
    set.poll();
    let after = shape(&set);
    let wanted = crate::shown_aspect(&p, "lamp").unwrap();
    assert!(
        (after - wanted).abs() < 0.02,
        "{before} then {after}, not {wanted}"
    );
}

#[test]
fn a_light_opens_lit_and_a_new_setting_reaches_the_content_thread() {
    let mut p = show(LightSettings::new(LightShape::Lamplight));
    let (mut set, _) = SourceSet::open(&p, std::path::Path::new("."));
    set.enable_content_thread();
    set.poll_now();
    let lamp = set.frame("lamp").unwrap().clone();
    assert_eq!(
        lamp.pixel(0, 0)[..3],
        [0; 3],
        "never one frame of a flat white"
    );
    // Only the light's own setting changes: no source, surface or projector does.
    LightSettings {
        brightness: 0.2,
        ..LightSettings::new(LightShape::Lamplight)
    }
    .write(&mut p, "lamp");
    set.sync(&p);
    set.poll_now();
    let dim = set.frame("lamp").unwrap();
    assert!(brightest(dim)[0] < brightest(&lamp)[0] / 2);
}

#[test]
fn the_evening_warms_the_light_and_leaves_no_brown_on_the_wall() {
    let night = LightRoom {
        night_warmth: Some(1.0),
        calm: false,
    };
    for shape in LightShape::OFFERED {
        let plain = brightest(&lit(shape, 1.5, 1.0).frame(0.0));
        let mut light = lit(shape, 1.5, 1.0);
        light.set_room(night);
        let source = brightest(&light.frame(0.0));
        // What the renderer lays over the whole picture in the evening.
        let tint = evening_tint(1.0);
        let wall = |p: [u8; 3]| -> [f32; 3] { std::array::from_fn(|c| f32::from(p[c]) * tint[c]) };
        let (was, now) = (wall(plain), wall(source));
        // 2200 K lamplight: green over red a little more than a half. Tinted, it was brown.
        let green = |p: [f32; 3]| p[1] / p[0];
        assert!(green(now) > 0.5, "{shape:?}: {now:?}");
        assert!(green(now) > green(was) + 0.04, "{shape:?}: {was:?} {now:?}");
    }
    // Told nothing (a render), the show's own switch decides; told it is off, it is off.
    let mut p = show(LightSettings::new(LightShape::SoftWash));
    p.night_mode.enabled = true;
    p.night_mode.warmth = 1.0;
    let mut src = SoftSolidSource::new("lamp".into(), [1.0; 4]);
    src.configure_project(&p);
    let warmed = brightest(&src.frame(0.0).unwrap());
    src.set_light_room(LightRoom {
        night_warmth: Some(0.0),
        calm: false,
    });
    assert_ne!(brightest(&src.frame(0.0).unwrap()), warmed);
}

#[test]
fn an_old_light_keeps_its_look_to_the_last_pixel() {
    let mut p = show(LightSettings::default());
    // As an older lumap wrote it.
    let old: ExtraTable = serde_json::from_value(serde_json::json!({
        "lamp": { "warmth_k": 2400.0, "soft_edge_pct": 15.0 }
    }))
    .unwrap();
    p.extra.insert(LIGHTS_EXTRA_KEY.into(), old.into());
    p.night_mode.enabled = true;
    let mut src = SoftSolidSource::new("lamp".into(), [1.0, 0.78, 0.5, 1.0]);
    src.configure_project(&p);
    let f = src.frame(7.0).unwrap();
    assert_eq!((f.width, f.height), (256, 256));
    // Warm amber as it was: these are the picture's values before lights had shapes.
    let warm = lumap_core::lamps::kelvin_to_rgb(2400.0);
    let mid = f.pixel(128, 128);
    for (c, tint) in [1.0, 0.78, 0.5].into_iter().enumerate() {
        assert_eq!(mid[c], (tint * warm[c] * 255.0_f32).round() as u8);
    }
    assert_eq!(f.pixel(20, 128)[0], {
        let feather = crate::solid_soft::edge_feather(20, 128, 256, 256, 15.0);
        (feather * 255.0).round() as u8
    });
    assert!(Arc::ptr_eq(&f, &src.frame(90.0).unwrap()));
}
