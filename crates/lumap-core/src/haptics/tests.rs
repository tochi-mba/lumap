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
