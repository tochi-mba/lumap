#![allow(clippy::unwrap_used, clippy::float_cmp)]
use super::lamp::scale_rgb;
use super::*;

#[test]
fn rumble_pulse_clamps_scales_merges_and_parses_rates() {
    let clamped = RumblePulse::with_rate(2.0, -0.5, 9999, 99.0);
    assert_eq!(clamped.left, 1.0);
    assert_eq!(clamped.right, 0.0);
    assert_eq!(clamped.duration_ms, MAX_RUMBLE_MS);
    assert_eq!(clamped.rate_hz, MAX_RATE_HZ);

    let scaled = RumblePulse::BRICK.scaled(50);
    assert!((scaled.left - 0.45).abs() < 1e-4);

    let merged = RumblePulse::TAP.merge(RumblePulse::PORTAL);
    assert_eq!(merged.right, RumblePulse::PORTAL.right);
    assert_eq!(merged.duration_ms, RumblePulse::PORTAL.duration_ms);
    assert_eq!(merged.rate_hz, RumblePulse::PORTAL.rate_hz);

    assert_eq!(RumblePulse::parse_spec("portal"), Some(RumblePulse::PORTAL));
    assert_eq!(RumblePulse::parse_spec("max"), Some(RumblePulse::MAX));
    assert_eq!(
        RumblePulse::parse_spec("heartbeat"),
        Some(RumblePulse::HEARTBEAT)
    );
    assert_eq!(RumblePulse::parse_spec("stop"), Some(RumblePulse::STOP));
    assert_eq!(
        RumblePulse::parse_spec("0.5, 0.8, 320, 12.5"),
        Some(RumblePulse::with_rate(0.5, 0.8, 320, 12.5))
    );
    assert_eq!(RumblePulse::parse_spec("invalid"), None);
}

#[test]
fn lightbar_spec_parses_presets_hex_rgb_and_flash() {
    assert_eq!(
        LightbarConfig::parse_spec("cyan"),
        Some(([56, 189, 248], 0, 0))
    );
    assert_eq!(
        LightbarConfig::parse_spec("warm"),
        Some(([255, 188, 110], 0, 0))
    );
    assert_eq!(
        LightbarConfig::parse_spec("#E86F2C"),
        Some(([232, 111, 44], 0, 0))
    );
    assert_eq!(
        LightbarConfig::parse_spec("10, 200, 90, 24, 12"),
        Some(([10, 200, 90], 24, 12))
    );
    assert_eq!(LightbarConfig::parse_spec("off"), Some(([0, 0, 0], 0, 0)));
    assert_eq!(LightbarConfig::parse_spec("nope"), None);
}

#[test]
fn resolve_lamp_respects_priority_day_cycle_and_effects() {
    let mut cfg = LightbarConfig {
        rgb: [200, 100, 50],
        brightness: 50,
        ambient_lamp: AmbientLampMode::DayCycle,
        ..LightbarConfig::default()
    };

    // Blackout beats Game and Manual.
    let black = resolve_lamp(true, Some([255, 0, 0]), 1.0, 12.0, 0.0, &cfg);
    assert_eq!(black.rgb, [0, 0, 0]);
    assert_eq!(black.owner, "Blackout");

    // Game beats FollowShow and scales by brightness.
    let game = resolve_lamp(false, Some([100, 200, 0]), 1.0, 12.0, 0.0, &cfg);
    assert_eq!(game.owner, "Game");
    assert_eq!(game.rgb, [50, 100, 0]);

    // Ambient mix blends Show Cue into DayCycle midday shade cleanly.
    let midday = day_cycle_rgb(12.0);
    let amb = resolve_lamp(false, None, 1.0, 12.0, 0.0, &cfg);
    assert_eq!(amb.owner, "Ambient");
    assert_eq!(amb.rgb, scale_rgb(midday, 0.5));

    // Breathe wave modulates brightness across its 4s cycle.
    cfg.lamp_mode = LampMode::Manual;
    cfg.effect = LampEffect::Breathe;
    cfg.brightness = 100;
    let peak = resolve_lamp(false, None, 0.0, 12.0, 1.0, &cfg).rgb[0];
    let trough = resolve_lamp(false, None, 0.0, 12.0, 3.0, &cfg).rgb[0];
    assert!(peak > trough);
}

#[test]
fn the_lamp_colour_is_one_parameter() {
    // The whole colour in one patch: hex, `r,g,b` or a preset name, never a number. A phone
    // that sends three channels one after another shows two wrong colours on the way.
    let mut cfg = LightbarConfig {
        rgb: [255, 0, 128],
        ..LightbarConfig::default()
    };
    assert_eq!(
        cfg.param(&["rgb"]),
        Some(ParamValue::Text("#ff0080".into()))
    );
    assert_eq!(
        cfg.apply(&["rgb"], &ParamValue::Text("#0a141e".into())),
        Some(true)
    );
    assert_eq!(cfg.rgb, [10, 20, 30]);
    assert_eq!(
        cfg.param(&["rgb"]),
        Some(ParamValue::Text("#0a141e".into()))
    );
    assert_eq!(
        cfg.apply(&["rgb"], &ParamValue::Text("1,2,3".into())),
        Some(true)
    );
    assert_eq!(cfg.rgb, [1, 2, 3]);
    assert_eq!(
        cfg.apply(&["rgb"], &ParamValue::Text("not a colour".into())),
        Some(false)
    );
    assert_eq!(cfg.apply(&["rgb"], &ParamValue::Number(0.5)), Some(false));
    assert_eq!(cfg.rgb, [1, 2, 3], "a refused colour changes nothing");
}

#[test]
fn lightbar_params_round_trip() {
    let mut cfg = LightbarConfig::default();
    assert_eq!(cfg.apply(&["r"], &ParamValue::Number(1.0)), Some(true));
    assert_eq!(cfg.apply(&["g"], &ParamValue::Number(0.0)), Some(true));
    assert_eq!(cfg.apply(&["b"], &ParamValue::Number(0.5)), Some(true));
    assert_eq!(
        cfg.apply(&["brightness"], &ParamValue::Number(0.5)),
        Some(true)
    );
    assert_eq!(
        cfg.apply(&["mode"], &ParamValue::Text("ambient".into())),
        Some(true)
    );
    assert_eq!(
        cfg.apply(&["effect"], &ParamValue::Text("candle".into())),
        Some(true)
    );
    assert_eq!(cfg.rgb, [255, 0, 128]);
    assert_eq!(cfg.brightness, 50);
    assert_eq!(cfg.lamp_mode, LampMode::Ambient);
    assert_eq!(cfg.effect, LampEffect::Candle);
    assert_eq!(cfg.param(&["brightness"]), Some(ParamValue::Number(0.5)));
    assert_eq!(
        cfg.param(&["mode"]),
        Some(ParamValue::Text("ambient".into()))
    );
    assert_eq!(
        cfg.param(&["effect"]),
        Some(ParamValue::Text("candle".into()))
    );
    for m in LampMode::ALL {
        assert_eq!(LampMode::parse(m.slug()), Some(m));
        assert_eq!(LampMode::parse(m.label()), Some(m));
    }
    for fx in LampEffect::ALL {
        assert_eq!(LampEffect::parse(fx.slug()), Some(fx));
        assert_eq!(LampEffect::parse(fx.label()), Some(fx));
    }
    for am in AmbientLampMode::ALL {
        assert_eq!(AmbientLampMode::parse(am.slug()), Some(am));
        assert_eq!(AmbientLampMode::parse(am.label()), Some(am));
    }

    assert_eq!(
        AmbientLampMode::parse("light_bridge"),
        Some(AmbientLampMode::LightBridge)
    );
    assert_eq!(
        AmbientLampMode::parse("day"),
        Some(AmbientLampMode::DayCycle)
    );
    cfg.ambient_lamp = AmbientLampMode::LightBridge;
    cfg.brightness = 100;
    let bridge_eval = resolve_lamp(false, None, 1.0, 12.0, 6.0, &cfg);
    let expected_bridge = crate::light_bridge::eval_light_bridge(6.0, [0.5, 0.5], &[]).lamp_rgb;
    assert_eq!(bridge_eval.rgb, expected_bridge);
    assert_eq!(bridge_eval.owner, "Ambient");

    let dimmed = apply_power_dim(
        LampEval {
            rgb: [200, 100, 40],
            flash_on: 12,
            flash_off: 12,
            owner: "Manual",
        },
        Some(PowerDimConfig {
            factor: 0.25,
            steady: true,
        }),
    );
    assert_eq!(dimmed.rgb, [50, 25, 10]);
    assert_eq!((dimmed.flash_on, dimmed.flash_off), (0, 0));

    let black = apply_power_dim(
        LampEval {
            rgb: [0, 0, 0],
            flash_on: 0,
            flash_off: 0,
            owner: "Blackout",
        },
        Some(PowerDimConfig {
            factor: 0.5,
            steady: true,
        }),
    );
    assert_eq!(black.rgb, [0, 0, 0]);
}

#[test]
fn solar_sun_glow_follows_todays_sunrise_and_sunset() {
    use crate::sun::SunTimes;
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // Fixed hours: the clock hour is used as it is.
    assert!(close(solar_lamp_hour(9.25, None), 9.25));
    // A short winter day (08:00 to 16:00): sunrise and sunset land on the curve's own.
    let winter = Some(SunTimes {
        sunrise: 8.0,
        sunset: 16.0,
    });
    assert!(close(solar_lamp_hour(8.0, winter), CURVE_SUNRISE));
    assert!(close(solar_lamp_hour(16.0, winter), CURVE_SUNSET));
    // Solar noon (12:00) is half-way through the day: 6 + 12.5 / 2 = 12.25.
    assert!(close(solar_lamp_hour(12.0, winter), 12.25));
    // Half-way through the 16 h night (00:00) is half-way through the curve's 11.5 h night:
    // 18.5 + 5.75 = 24.25, which wraps to 0.25.
    assert!(close(solar_lamp_hour(0.0, winter), 0.25));
    // So at 16:30 in winter the glow is already past sunset, while on fixed hours it is still
    // afternoon light.
    assert_ne!(
        day_cycle_rgb(solar_lamp_hour(16.5, winter)),
        day_cycle_rgb(16.5)
    );
    // Polar day and polar night, and a broken clock, fall back to the clock hour.
    let polar = Some(SunTimes {
        sunrise: 0.0,
        sunset: 23.9,
    });
    assert!(close(solar_lamp_hour(3.0, polar), 3.0));
    let dark = Some(SunTimes {
        sunrise: 12.0,
        sunset: 12.2,
    });
    assert!(close(solar_lamp_hour(3.0, dark), 3.0));
    assert!(solar_lamp_hour(f64::NAN, winter).is_nan());
}

#[test]
fn a_paced_breath_fills_for_five_and_a_half_seconds_and_empties_for_as_long() {
    assert_eq!(breath_at(0.0), (0.0, true));
    let (half, inhaling) = breath_at(BREATH_PERIOD_S / 4.0);
    assert!((half - 0.5).abs() < 1e-5 && inhaling);
    let (full, inhaling) = breath_at(5.5);
    assert!((full - 1.0).abs() < 1e-6 && !inhaling, "out from the top");
    assert!(breath_at(11.0).0 < 1e-6 && breath_at(11.0).1, "round again");
    assert!((breath_at(-5.5).0 - 1.0).abs() < 1e-6, "before zero too");
    assert_eq!(breath_at(f64::NAN), (0.0, true));
    // The lamp follows it, never quite dark.
    assert!((effect_gain(LampEffect::BreathSync, 0.0, 0.0) - 0.18).abs() < 1e-6);
    assert!((effect_gain(LampEffect::BreathSync, 5.5, 0.0) - 1.0).abs() < 1e-5);
}

#[test]
fn the_music_glow_follows_the_music_but_never_faster_than_three_hertz() {
    let frame = 1.0 / 60.0;
    // A step settles within a second, never in one jump.
    let mut glow = 0.0;
    for _ in 0..60 {
        let next = follow_audio_glow(glow, 1.0, frame);
        assert!(next >= glow && next - glow < 0.28, "{glow} -> {next}");
        glow = next;
    }
    assert!(glow > 0.99, "{glow}");
    // A 15 Hz flicker (two frames loud, two quiet) barely moves it: no strobe.
    let mut swing = (1.0_f32, 0.0_f32);
    for i in 0..240 {
        let heard = if (i / 2) % 2 == 0 { 1.0 } else { 0.0 };
        glow = follow_audio_glow(glow, heard, frame);
        if i >= 120 {
            swing = (swing.0.min(glow), swing.1.max(glow));
        }
    }
    assert!(swing.1 - swing.0 < 0.35, "{swing:?}");
    // Nothing that is not a number moves it, and nothing goes past the ends.
    assert_eq!(follow_audio_glow(0.4, 1.0, 0.0), 0.4);
    assert_eq!(follow_audio_glow(0.4, 1.0, f64::NAN), 0.4);
    assert!(follow_audio_glow(0.4, f32::NAN, 1.0) < 0.4);
    assert!(follow_audio_glow(5.0, 9.0, 10.0) <= 1.0);

    // The lamp: a low ember in a quiet room, full with the music.
    assert!((effect_gain(LampEffect::AudioPulse, 0.0, 0.0) - 0.25).abs() < 1e-6);
    assert!((effect_gain(LampEffect::AudioPulse, 0.0, f32::NAN) - 0.25).abs() < 1e-6);
    let cfg = LightbarConfig {
        rgb: [200, 100, 50],
        lamp_mode: LampMode::Manual,
        effect: LampEffect::AudioPulse,
        ..LightbarConfig::default()
    };
    let quiet = resolve_lamp(false, None, 0.0, 12.0, 0.0, &cfg);
    let loud = resolve_lamp_heard(false, None, 0.0, 12.0, 0.0, 1.0, &cfg);
    assert_eq!(loud.rgb, [200, 100, 50]);
    assert!(quiet.rgb[0] < 60 && quiet.rgb[0] > 40, "{:?}", quiet.rgb);
}

#[test]
fn living_room_rumbles_parse_and_the_breath_rumble_is_a_parameter() {
    assert_eq!(
        RumblePulse::parse_spec("breath_in"),
        Some(RumblePulse::BREATH_IN)
    );
    assert_eq!(
        RumblePulse::parse_spec("Exhale"),
        Some(RumblePulse::BREATH_OUT)
    );
    assert_eq!(
        RumblePulse::parse_spec("milestone"),
        Some(RumblePulse::MILESTONE)
    );
    // Gentle: the breath uses the heavy motor alone, softer than any game pulse.
    for (p, game) in [
        (RumblePulse::BREATH_IN, RumblePulse::TAP),
        (RumblePulse::BREATH_OUT, RumblePulse::TAP),
        (RumblePulse::MILESTONE, RumblePulse::BRICK),
    ] {
        assert!(!p.is_stop() && p.left < game.left && p.right < game.right);
    }

    let mut cfg = LightbarConfig::default();
    assert_eq!(cfg.param(&["breath_rumble"]), Some(ParamValue::Bool(false)));
    let off = serde_json::to_value(cfg).unwrap();
    assert!(off.get("breath_rumble").is_none(), "off is left out");
    assert_eq!(
        cfg.apply(&["breath_rumble"], &ParamValue::Bool(true)),
        Some(true)
    );
    assert!(cfg.breath_rumble);
    assert_eq!(cfg.param(&["breath_rumble"]), Some(ParamValue::Bool(true)));
    let on = serde_json::to_value(cfg).unwrap();
    assert_eq!(on["breath_rumble"], serde_json::json!(true));
    let back: LightbarConfig = serde_json::from_value(on).unwrap();
    assert_eq!(back, cfg);
    assert_eq!(
        cfg.apply(&["breath_rumble"], &ParamValue::Text("nope".into())),
        Some(false)
    );
    assert!(cfg.breath_rumble, "a refused value changes nothing");
}

#[test]
fn the_tile_alert_flash_is_on_by_default_and_a_parameter() {
    let mut cfg = LightbarConfig::default();
    assert!(cfg.tile_alert);
    assert_eq!(cfg.param(&["tile_alert"]), Some(ParamValue::Bool(true)));
    let on = serde_json::to_value(cfg).unwrap();
    assert!(on.get("tile_alert").is_none(), "on is left out");
    // A file from before the switch reads as on.
    let old: LightbarConfig =
        serde_json::from_value(serde_json::json!({ "brightness": 80 })).unwrap();
    assert!(old.tile_alert);
    assert_eq!(
        cfg.apply(&["tile_alert"], &ParamValue::Bool(false)),
        Some(true)
    );
    assert!(!cfg.tile_alert);
    assert_eq!(cfg.param(&["tile_alert"]), Some(ParamValue::Bool(false)));
    let off = serde_json::to_value(cfg).unwrap();
    assert_eq!(off["tile_alert"], serde_json::json!(false));
    let back: LightbarConfig = serde_json::from_value(off).unwrap();
    assert_eq!(back, cfg);
    assert_eq!(
        cfg.apply(&["tile_alert"], &ParamValue::Text("nope".into())),
        Some(false)
    );
    assert!(!cfg.tile_alert, "a refused value changes nothing");
}

#[test]
fn the_tile_alert_address_round_trips_through_the_project() {
    use crate::params::{ParamAddress, ParamPatch};
    let mut project = crate::project::demo_project();
    let address = ParamAddress::parse("/lightbar/tile_alert").unwrap();
    assert_eq!(project.get_param(&address), Some(ParamValue::Bool(true)));
    project
        .apply_patch(&ParamPatch {
            address: address.clone(),
            value: ParamValue::Bool(false),
        })
        .unwrap();
    assert!(!project.game.lightbar.tile_alert);
    assert_eq!(project.get_param(&address), Some(ParamValue::Bool(false)));
    assert!(project
        .apply_patch(&ParamPatch {
            address: address.clone(),
            value: ParamValue::Text("loud".into()),
        })
        .is_err());
    assert_eq!(project.get_param(&address), Some(ParamValue::Bool(false)));
}
