use super::*;
use crate::params::{ParamAddress, ParamPatch};
use crate::project::{demo_project, Source};

fn with_light(id: &str, light: LightSettings) -> Project {
    let mut p = demo_project();
    p.sources.push(Source {
        id: id.into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    light.write(&mut p, id);
    p
}

fn send(p: &mut Project, address: &str, value: ParamValue) -> bool {
    p.apply_patch(&ParamPatch {
        address: ParamAddress::parse(address).unwrap(),
        value,
    })
    .is_ok()
}

fn number(p: &Project, address: &str) -> f64 {
    p.get_param(&ParamAddress::parse(address).unwrap())
        .and_then(|v| v.as_f64())
        .unwrap()
}

#[test]
fn a_light_saved_before_shapes_reads_as_the_flat_light_it_was() {
    let mut p = with_light("old", LightSettings::flat());
    let table: toml::Table =
        toml::from_str("[old]\nwarmth_k = 2400\nsoft_edge_pct = 20.0\n").unwrap();
    p.extra.insert(LIGHTS_EXTRA_KEY.into(), table.into());
    let old = LightSettings::read(&p, "old").unwrap();
    assert_eq!(old.shape, LightShape::Flat);
    assert_eq!((old.warmth_k, old.soft_edge_pct), (2400.0, 20.0));
    assert_eq!(old.brightness, 1.0);
    assert!(!old.match_controllers);
    // Saving it again adds nothing an older lumap would trip on.
    old.write(&mut p, "old");
    let entry = p.extra[LIGHTS_EXTRA_KEY]["old"].as_table().unwrap();
    assert_eq!(entry.len(), 2, "{entry:?}");
}

#[test]
fn every_offered_light_survives_the_show_file() {
    for shape in LightShape::OFFERED {
        let light = LightSettings {
            brightness: 0.5,
            match_controllers: true,
            ..LightSettings::new(shape)
        };
        let p = with_light("lamp", light);
        let back = Project::from_toml(&p.to_toml().unwrap()).unwrap();
        assert_eq!(LightSettings::read(&back, "lamp"), Some(light), "{shape:?}");
    }
    assert_eq!(LightShape::from_slug("from-the-future"), LightShape::Flat);
}

#[test]
fn brightness_warmth_and_softness_answer_at_their_addresses_and_stay_in_range() {
    let mut p = with_light("lamp", LightSettings::new(LightShape::Lamplight));
    assert_eq!(number(&p, "/source/lamp/warmth"), 2700.0);
    assert_eq!(number(&p, "/source/lamp/softness"), 0.5);
    assert!(send(
        &mut p,
        "/source/lamp/brightness",
        ParamValue::Number(7.0)
    ));
    assert!(send(
        &mut p,
        "/source/lamp/warmth",
        ParamValue::Number(-1.0)
    ));
    assert!(send(
        &mut p,
        "/source/lamp/softness",
        ParamValue::Number(0.25)
    ));
    assert_eq!(number(&p, "/source/lamp/brightness"), 1.0);
    assert_eq!(number(&p, "/source/lamp/warmth"), 1800.0);
    assert_eq!(number(&p, "/source/lamp/softness"), 0.25);
    // A word is not a brightness, and a surface's film is not a light.
    let word = ParamValue::Text("bright".into());
    assert!(!send(&mut p, "/source/lamp/brightness", word));
    let other = p.sources[0].id.clone();
    let address = format!("/source/{other}/warmth");
    assert!(!send(&mut p, &address, ParamValue::Number(2000.0)));
}

#[test]
fn a_cue_stores_a_light_and_puts_it_back() {
    let mut p = with_light("lamp", LightSettings::new(LightShape::SoftWash));
    let stored = crate::cues::capture(&p);
    for address in crate::cues::live_addresses(&p) {
        assert!(stored.contains_key(&address), "{address}");
    }
    assert!(send(
        &mut p,
        "/source/lamp/brightness",
        ParamValue::Number(0.1)
    ));
    for (address, value) in stored {
        assert!(send(&mut p, &address, value), "{address}");
    }
    assert_eq!(number(&p, "/source/lamp/brightness"), 1.0);
}

#[test]
fn the_controllers_match_one_light_at_a_time() {
    let mut p = with_light("first", LightSettings::new(LightShape::Lamplight));
    p.sources.push(Source {
        id: "second".into(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    LightSettings::new(LightShape::CandleGlow).write(&mut p, "second");
    assert!(matched_light(&p).is_none());
    for id in ["first", "second"] {
        let address = format!("/source/{id}/match_controllers");
        assert!(send(&mut p, &address, ParamValue::Bool(true)));
        assert_eq!(matched_light(&p).unwrap().0, id);
    }
    assert!(!LightSettings::read(&p, "first").unwrap().match_controllers);
}

#[test]
fn a_light_burns_warmer_as_it_dims_and_warmer_far_from_its_middle() {
    for shape in LightShape::OFFERED {
        let full = LightSettings::new(shape).burn(None);
        let dim = LightSettings {
            brightness: 0.2,
            ..LightSettings::new(shape)
        }
        .burn(None);
        assert!(dim.level < 0.05 && full.level == 1.0);
        assert!(dim.hot[2] < full.hot[2] && dim.hot[1] < full.hot[1]);
        assert!(full.far[1] < full.hot[1], "{shape:?}");
        assert_eq!(full.hot[0], 1.0);
    }
}

#[test]
fn the_evening_warms_the_light_itself_and_never_cools_it() {
    let lamp = LightSettings::new(LightShape::SoftWash);
    let evening = lamp.burn(Some(1.0));
    assert!(evening.hot[2] < lamp.burn(None).hot[2]);
    assert_eq!(evening.hot, kelvin_to_rgb(NIGHT_WARMTH_K).map(decode));
    // Already warmer than the evening: left alone.
    let ember = LightSettings {
        warmth_k: 1900.0,
        ..lamp
    };
    assert_eq!(ember.burn(Some(1.0)), ember.burn(None));
    assert_eq!(evening_tint(0.0), [1.0; 3]);
}

#[test]
fn a_candle_flickers_gently_and_every_light_holds_still_when_asked() {
    let candle = LightShape::CandleGlow;
    let (mut low, mut high, mut last) = (1.0_f32, 0.0_f32, candle.life(0.0, false).level);
    for i in 1..18_000 {
        let life = candle.life(f64::from(i) / 60.0, false);
        // Never a jump a person would call a flash, over five minutes of it.
        assert!((life.level - last).abs() < 0.035, "at {i}: {}", life.level);
        assert!(life.dx.abs() <= 0.0121 && life.dy.abs() <= 0.0201);
        low = low.min(life.level);
        high = high.max(life.level);
        last = life.level;
    }
    assert!(low < 0.66 && low > 0.4, "it ducks now and then: {low}");
    assert!(high > 0.97 && high <= 1.0, "{high}");
    for shape in LightShape::OFFERED {
        assert_eq!(shape.life(3.0, true), shape.life(47.0, true));
        assert_eq!(shape.life(9.5, false), shape.life(9.5, false));
        assert!(shape.life(f64::NAN, false).level > 0.5);
    }
}

#[test]
fn the_hand_has_the_lights_colour_and_level() {
    let lamp = LightSettings::new(LightShape::Lamplight);
    let full = lamp.in_hand([1.0; 4], Life::STILL, 1.0, None);
    assert!(full[0] > full[1] && full[1] > full[2] && full[2] > 0.2);
    let half = lamp.in_hand([1.0; 4], Life::STILL, 0.5, None);
    assert!((half[0] - full[0] * 0.5).abs() < 1e-5);
    assert_eq!(lamp.in_hand([1.0; 4], Life::STILL, 0.0, None), [0.0; 3]);
    let low = LightShape::CandleGlow.life(0.0, true);
    assert!(lamp.in_hand([1.0; 4], low, 1.0, None)[0] < full[0]);
}

#[test]
fn encoding_goes_there_and_back() {
    for i in 0_u8..=255 {
        let v = f32::from(i) / 255.0;
        assert!((encode(decode(v)) - v).abs() < 1e-3);
    }
}
