#![allow(clippy::float_cmp, clippy::unwrap_used)]
use super::*;

#[test]
fn parses_xinput_lines_with_deadzone_triggers_and_buttons() {
    assert_eq!(parse_xinput_line("bad"), None);
    assert_eq!(
        parse_xinput_line("X 0 0 0 0 0 0 0 0").unwrap(),
        GamepadState::default()
    );
    let drift = parse_xinput_line("X 1 2000 -1000 0 0 0 0 0").unwrap();
    assert!(drift.connected);
    assert_eq!(drift.source, GamepadSource::XInput);
    assert_eq!(drift.left_x, 0.0);
    assert_eq!(drift.left_y, 0.0);

    let active = parse_xinput_line("X 1 32767 16384 -32767 0 128 255 4116").unwrap();
    assert!((active.left_x - 1.0).abs() < 1e-4);
    assert!(active.left_y > 0.35);
    assert!((active.right_x + 1.0).abs() < 1e-4);
    assert_eq!(active.lt, 128);
    assert_eq!(active.rt, 255);
    assert!(active.buttons.has(GamepadButtons::DPAD_LEFT));
    assert!(active.buttons.has(GamepadButtons::OPTIONS));
    assert!(active.buttons.has(GamepadButtons::SOUTH));
}

#[test]
fn builds_valid_dsu_subscribe_and_parses_ds4_touchpad_battery_packet() {
    let sub = build_dsu_subscribe_packet();
    assert_eq!(&sub[0..4], b"DSUC");
    assert_ne!(&sub[8..12], &[0, 0, 0, 0]);

    let mut pkt = [0u8; 80];
    pkt[0..4].copy_from_slice(b"DSUS");
    pkt[16..20].copy_from_slice(&DSU_DATA_EVENT.to_le_bytes());
    pkt[21] = 2; // connected
    pkt[30] = 0x04; // High battery
    pkt[36] = 0x20 | 0x08; // dpad_right + options
    pkt[37] = 0x40 | 0x10; // cross + triangle
    pkt[40] = 255; // full right stick
    pkt[41] = 128; // centred Y
    pkt[54] = 90;
    pkt[55] = 240;
    pkt[56] = 1; // touchpad finger 1 active
    pkt[58..60].copy_from_slice(&960u16.to_le_bytes());
    pkt[60..62].copy_from_slice(&470u16.to_le_bytes());

    let state = parse_dsu_packet(&pkt).unwrap();
    assert!(state.connected);
    assert_eq!(state.source, GamepadSource::Ds4Udp);
    assert_eq!(state.battery, Some("High"));
    assert_eq!(state.lt, 90);
    assert_eq!(state.rt, 240);
    assert!(state.buttons.has(GamepadButtons::DPAD_RIGHT));
    assert!(state.buttons.has(GamepadButtons::OPTIONS));
    assert!(state.buttons.has(GamepadButtons::SOUTH));
    assert!(state.buttons.has(GamepadButtons::NORTH));
    assert!((state.left_x - 1.0).abs() < 1e-4);
    let (tx, ty) = state.touch.unwrap();
    assert!((tx - 0.5).abs() < 0.01);
    assert!((ty - 0.5).abs() < 0.01);
}

#[test]
fn hub_prefers_fresh_dsu_over_xinput() {
    let hub = GamepadHub::start_inner(None, false);
    {
        let mut g = hub.shared.lock().unwrap();
        g.xinput = GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            left_x: -0.5,
            ..GamepadState::default()
        };
    }
    assert_eq!(hub.state().source, GamepadSource::XInput);
    {
        let mut g = hub.shared.lock().unwrap();
        g.dsu = GamepadState {
            connected: true,
            source: GamepadSource::Ds4Udp,
            touch: Some((0.75, 0.25)),
            ..GamepadState::default()
        };
        g.dsu_at = Some(Instant::now());
    }
    assert_eq!(hub.state().source, GamepadSource::Ds4Udp);
    assert_eq!(hub.state().touch, Some((0.75, 0.25)));
}

#[test]
fn format_rumble_and_lightbar_commands_clamp_inputs() {
    assert_eq!(
        format_rumble_command(1.0, 0.5, 150, 14.0),
        "R 65535 32768 150 140\n"
    );
    assert_eq!(
        format_rumble_command(2.0, -1.0, 9999, 99.0),
        "R 65535 0 4000 300\n"
    );
    assert_eq!(format_rumble_command(0.8, 0.8, 0, 10.0), "R 0 0 0 0\n");
    assert_eq!(
        format_rumble_command(f32::NAN, 0.0, 50, f32::NAN),
        "R 0 0 50 0\n"
    );
    assert_eq!(
        format_lightbar_command([232, 111, 44], 25, 10),
        "L 232 111 44 25 10\n"
    );
    let with_hid = parse_xinput_line("X 1 0 0 0 0 0 0 0 1").unwrap();
    assert!(with_hid.connected);
    assert!(with_hid.hid_connected);
}
