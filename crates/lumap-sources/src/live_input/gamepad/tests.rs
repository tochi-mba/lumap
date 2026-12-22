#![allow(clippy::float_cmp, clippy::unwrap_used)]
use super::*;

#[test]
fn parses_xinput_lines_raw_with_triggers_buttons_hid_and_slot() {
    assert_eq!(parse_xinput_line("bad"), None);
    assert_eq!(
        parse_xinput_line("X 0 0 0 0 0 0 0 0").unwrap(),
        GamepadState::default()
    );
    // Sticks come through raw: a little drift is still there for the one deadzone to remove.
    let drift = parse_xinput_line("X 1 2000 -1000 0 0 0 0 0").unwrap();
    assert!(drift.connected);
    assert_eq!(drift.source, GamepadSource::XInput);
    assert!((drift.left_x - 0.061).abs() < 0.001, "{}", drift.left_x);
    assert!((drift.left_y + 0.0305).abs() < 0.001, "{}", drift.left_y);
    assert_eq!(apply_deadzone(drift.left_x, 0.15), 0.0);

    let active = parse_xinput_line("X 1 32767 16384 -32767 0 128 255 4116").unwrap();
    assert!((active.left_x - 1.0).abs() < 1e-4);
    assert!((active.left_y - 0.5).abs() < 0.001);
    assert!((active.right_x + 1.0).abs() < 1e-4);
    assert_eq!(active.lt, 128);
    assert_eq!(active.rt, 255);
    assert!(active.buttons.has(GamepadButtons::DPAD_LEFT));
    assert!(active.buttons.has(GamepadButtons::OPTIONS));
    assert!(active.buttons.has(GamepadButtons::SOUTH));

    let slotted = parse_xinput_slot_line("X 1 0 0 0 0 9 0 0 3302:48 2").unwrap();
    assert_eq!(slotted.slot, Some(2));
    assert_eq!(slotted.state.lt, 9);
    assert_eq!(
        slotted.hid,
        HidLink {
            open: true,
            pid: 0x0CE6,
            out_len: 48
        }
    );
    assert_eq!(slotted.state.hid_pid, 0x0CE6);
    assert_eq!(
        parse_xinput_slot_line("X 1 0 0 0 0 0 0 0 0 7")
            .unwrap()
            .slot,
        None
    );
    let none = parse_xinput_slot_line("X 0 0 0 0 0 0 0 0 0").unwrap();
    assert_eq!(none.slot, None);
    assert!(!none.hid.open);
}

#[test]
fn the_one_deadzone_rescales_what_is_left() {
    assert_eq!(apply_deadzone(0.1, 0.15), 0.0);
    assert_eq!(apply_deadzone(-0.15, 0.15), 0.0);
    assert!((apply_deadzone(0.575, 0.15) - 0.5).abs() < 1e-4);
    assert!((apply_deadzone(-1.0, 0.15) + 1.0).abs() < 1e-6);
    assert!((apply_deadzone(2.0, 0.0) - 1.0).abs() < 1e-6);
    assert_eq!(apply_deadzone(f32::NAN, 0.15), 0.0);
    assert!((apply_deadzone(0.3, f32::NAN) - 0.3).abs() < 1e-6);
}

fn dsu_packet(slot: u8, mac: [u8; 6], lt: u8) -> [u8; 80] {
    let mut pkt = [0u8; 80];
    pkt[0..4].copy_from_slice(b"DSUS");
    pkt[16..20].copy_from_slice(&DSU_DATA_EVENT.to_le_bytes());
    pkt[20] = slot;
    pkt[21] = 2; // connected
    pkt[24..30].copy_from_slice(&mac);
    pkt[40] = 128;
    pkt[41] = 128;
    pkt[54] = lt;
    pkt
}

#[test]
fn builds_valid_dsu_subscribe_and_parses_ds4_touchpad_battery_packet() {
    let sub = build_dsu_subscribe_packet();
    assert_eq!(&sub[0..4], b"DSUC");
    assert_ne!(&sub[8..12], &[0, 0, 0, 0]);

    let mut pkt = dsu_packet(1, [1, 2, 3, 4, 5, 6], 90);
    pkt[30] = 0x04; // High battery
    pkt[36] = 0x20 | 0x08; // dpad_right + options
    pkt[37] = 0x40 | 0x10; // cross + triangle
    pkt[40] = 255; // full right stick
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
    let reading = parse_dsu_reading(&pkt).unwrap();
    assert_eq!(reading.slot, 1);
    assert_eq!(reading.mac, [1, 2, 3, 4, 5, 6]);
    pkt[21] = 0;
    assert!(!parse_dsu_reading(&pkt).unwrap().state.connected);
}

#[test]
fn two_simultaneous_dsu_streams_stay_two_pads() {
    let hub = GamepadHub::start_inner(None, false);
    let a = [0xA0, 0, 0, 0, 0, 1];
    let b = [0xB0, 0, 0, 0, 0, 2];
    {
        let mut g = hub.shared.lock().unwrap();
        let now = Instant::now();
        // Interleaved packets from two pads must not overwrite each other.
        for (slot, mac, lt) in [(0, a, 10), (1, b, 200), (0, a, 11), (1, b, 201)] {
            g.take_dsu(parse_dsu_reading(&dsu_packet(slot, mac, lt)).unwrap(), now);
        }
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0].key, ControllerKey::Mac(a));
    assert_eq!(devs[0].state.lt, 11);
    assert_eq!(devs[1].key, ControllerKey::Mac(b));
    assert_eq!(devs[1].state.lt, 201);
    // The first pad is what the single-controller reading always was.
    assert_eq!(hub.state().lt, 11);
    // Pad B drops out: only A remains.
    {
        let mut g = hub.shared.lock().unwrap();
        let mut gone = dsu_packet(1, b, 0);
        gone[21] = 0;
        g.take_dsu(parse_dsu_reading(&gone).unwrap(), Instant::now());
    }
    assert_eq!(hub.devices().len(), 1);
    assert!(hub.hints(&hub.devices()).contains(&devices::NO_RUMBLE));
}

#[test]
fn hub_joins_each_xinput_slot_with_its_dsu_twin() {
    let hub = GamepadHub::start_inner(None, false);
    let now = Instant::now();
    {
        let mut g = hub.shared.lock().unwrap();
        g.take_xinput(
            parse_xinput_slot_line("X 1 -16384 0 0 0 5 0 0 1 0").unwrap(),
            now,
        );
        g.take_xinput(
            parse_xinput_slot_line("X 1 0 0 0 0 6 0 0 1 1").unwrap(),
            now,
        );
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0].state.source, GamepadSource::XInput);
    assert_eq!(devs[1].rumble_slot, Some(1));
    assert!(devs[0].state.hid_connected);
    assert_eq!(hub.state().source, GamepadSource::XInput);
    {
        let mut g = hub.shared.lock().unwrap();
        let mut pkt = dsu_packet(0, [9, 9, 9, 9, 9, 9], 77);
        pkt[56] = 1;
        g.take_dsu(parse_dsu_reading(&pkt).unwrap(), now);
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 2);
    assert_eq!(devs[0].state.source, GamepadSource::Ds4Udp);
    assert_eq!(devs[0].state.lt, 77);
    assert_eq!(devs[0].rumble_slot, Some(0));
    assert_eq!(devs[0].id(), "mac:090909090909");
    assert_eq!(hub.state().source, GamepadSource::Ds4Udp);
    assert!(hub.state().touch.is_some());
    // "No pad at all" clears every slot; the DSU pad alone is left.
    {
        let mut g = hub.shared.lock().unwrap();
        g.take_xinput(parse_xinput_slot_line("X 0 0 0 0 0 0 0 0 0").unwrap(), now);
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0].rumble_slot, None);
    assert!(!devs[0].state.hid_connected);
    // An older helper's line, with no slot, is slot 0.
    {
        let mut g = hub.shared.lock().unwrap();
        g.take_xinput(parse_xinput_line_for_test("X 1 0 0 0 0 1 0 0"), now);
    }
    assert_eq!(hub.devices()[0].rumble_slot, Some(0));
}

fn parse_xinput_line_for_test(line: &str) -> XInputLine {
    parse_xinput_slot_line(line).unwrap()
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
        format_rumble_command_for(Some(2), 1.0, 0.0, 100, 0.0),
        "R 65535 0 100 0 2\n"
    );
    assert_eq!(
        format_rumble_command_for(Some(3), 0.0, 0.0, 0, 0.0),
        "R 0 0 0 0 3\n"
    );
    assert_eq!(
        format_rumble_command_for(None, 1.0, 1.0, 10, 0.0),
        "R 65535 65535 10 0\n"
    );
    assert_eq!(
        format_rumble_command_for(Some(9), 1.0, 1.0, 10, 0.0),
        "R 65535 65535 10 0\n"
    );
    assert_eq!(
        format_lightbar_command([232, 111, 44], 25, 10),
        "L 232 111 44 25 10\n"
    );
    assert_eq!(format_hid_command(&[0x02, 0xAB, 0x00]), "H 02ab00\n");
    let with_hid = parse_xinput_line("X 1 0 0 0 0 0 0 0 1").unwrap();
    assert!(with_hid.connected);
    assert!(with_hid.hid_connected);
    assert_eq!(HidLink::parse("junk"), HidLink::default());
    assert_eq!(
        HidLink::parse("0:0"),
        HidLink {
            open: false,
            pid: 0,
            out_len: 0
        }
    );
}

#[test]
fn a_hub_with_no_helper_takes_commands_quietly() {
    let hub = GamepadHub::start_inner(None, false);
    hub.rumble_on(Some(1), 1.0, 1.0, 100, 0.0);
    hub.set_lightbar([1, 2, 3], 0, 0);
    {
        let mut g = hub.shared.lock().unwrap();
        g.hid = HidLink {
            open: true,
            pid: dualsense::DUALSENSE_PID,
            out_len: 48,
        };
    }
    let _ = hub.devices();
    hub.set_lightbar([4, 5, 6], 10, 10);
    assert!(hub.state().hid_connected);
    assert_eq!(hub.hints(&[]), vec![devices::DUALSENSE_ALONE]);
}

/// A `DualSense` USB input report: left stick hard right, cross held, battery level 7.
fn dualsense_report() -> Vec<u8> {
    let mut r = vec![0u8; 64];
    r[0] = 0x01;
    r[1] = 255;
    r[2] = 128;
    r[3] = 128;
    r[4] = 128;
    r[8] = 0x20 | 8; // cross, no hat
    r[33] = 0x80; // no finger
    r[53] = 0x07;
    r
}

fn hex(bytes: &[u8]) -> String {
    format_hid_command(bytes)[2..].trim_end().to_string()
}

#[test]
fn a_lone_dualsense_read_over_hid_is_its_own_controller() {
    let hub = GamepadHub::start_inner(None, false);
    let line = format!("S 0 3302:48 - {}", hex(&dualsense_report()));
    {
        let mut g = hub.shared.lock().unwrap();
        g.take_sony(&sony::parse_sony_line(&line).unwrap(), Instant::now());
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 1);
    let pad = devs[0];
    assert_eq!(pad.id(), "hid:0");
    assert_eq!(pad.label(), "Pad 1 (Sony direct)");
    assert_eq!(pad.rumble_slot, Some(sony::SONY_RUMBLE_BASE));
    assert_eq!(pad.state.source, GamepadSource::SonyHid);
    assert!((pad.state.left_x - 1.0).abs() < 1e-4);
    assert!(pad.state.buttons.has(GamepadButtons::SOUTH));
    assert_eq!(pad.state.battery, Some("High"));
    assert_eq!(pad.state.hid_pid, dualsense::DUALSENSE_PID);
    assert!(hub.hints(&devs).is_empty(), "{:?}", hub.hints(&devs));
    // It rumbles and lights through its own handle, quietly with no helper here.
    hub.rumble_on(pad.rumble_slot, 1.0, 0.5, 200, 0.0);
    hub.rumble_modulated(0.5, 0.5, 100, 10.0);
    hub.set_lightbar_on(pad.light, [0, 0, 255], 0, 0);
    assert!(hub.hid.lock().unwrap().is_open(0));
    hub.stop_rumble();
    assert_eq!(hub.state().source, GamepadSource::SonyHid);
}

#[test]
fn a_sony_pad_ds4windows_already_shows_is_not_listed_twice() {
    let hub = GamepadHub::start_inner(None, false);
    let mac = [0xA0, 0xAB, 0x51, 1, 2, 3];
    let now = Instant::now();
    {
        let mut g = hub.shared.lock().unwrap();
        g.take_dsu(parse_dsu_reading(&dsu_packet(0, mac, 50)).unwrap(), now);
        let same = format!("S 0 3302:78 a0:ab:51:01:02:03 {}", hex(&dualsense_report()));
        g.take_sony(&sony::parse_sony_line(&same).unwrap(), now);
        // A second pad with no MAC while DS4Windows answers: DS4Windows has it.
        let other = format!("S 1 2508:64 - {}", hex(&dualsense_report()));
        g.take_sony(&sony::parse_sony_line(&other).unwrap(), now);
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 1);
    assert_eq!(devs[0].state.source, GamepadSource::Ds4Udp);
    assert_eq!(devs[0].state.lt, 50);
}

#[test]
fn dsu_packets_carry_accelerometer_and_gyro_and_xinput_has_none() {
    let mut pkt = [0u8; 100];
    pkt[..80].copy_from_slice(&dsu_packet(0, [1, 2, 3, 4, 5, 6], 0));
    for (i, v) in [0.25_f32, -1.0, 0.5, 90.0, -45.5, 3.0].iter().enumerate() {
        pkt[76 + i * 4..80 + i * 4].copy_from_slice(&v.to_le_bytes());
    }
    let s = parse_dsu_packet(&pkt).unwrap();
    assert!(s.motion);
    assert_eq!(s.accel, [0.25, -1.0, 0.5]);
    assert_eq!(s.gyro, [90.0, -45.5, 3.0]);
    // A short packet (an older server) has no motion.
    let short = parse_dsu_packet(&dsu_packet(0, [1; 6], 0)).unwrap();
    assert!(!short.motion);
    assert_eq!(short.accel, [0.0; 3]);
    assert_eq!(short.tilt_x(), None);
    // A broken float reads as zero.
    pkt[80..84].copy_from_slice(&f32::NAN.to_le_bytes());
    assert_eq!(parse_dsu_packet(&pkt).unwrap().accel[1], 0.0);
    let x = parse_xinput_line("X 1 0 0 0 0 0 0 0").unwrap();
    assert!(!x.motion);
    assert_eq!(x.tilt_x(), None);
}

#[test]
fn tilt_reads_sideways_gravity() {
    let mut s = GamepadState {
        connected: true,
        motion: true,
        accel: [0.0, 1.0, 0.0],
        ..GamepadState::default()
    };
    assert_eq!(s.tilt_x(), Some(0.0));
    s.accel = [-TILT_FULL_G / 2.0, 0.9, 0.0];
    assert!((s.tilt_x().unwrap() - 0.5).abs() < 1e-5);
    s.accel = [2.0, 0.0, 0.0];
    assert_eq!(s.tilt_x(), Some(-1.0));
    s.accel = [f32::NAN, 0.0, 0.0];
    assert_eq!(s.tilt_x(), None);
}

/// A helper's pipe that is full: a write waits until the test lets it go.
struct Stuck(std::sync::mpsc::Receiver<()>);

impl Write for Stuck {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        let _ = self.0.recv();
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_helper_that_stopped_reading_never_holds_up_the_app() {
    let (let_go, stuck) = std::sync::mpsc::channel();
    let hub = GamepadHub::start_inner(None, false);
    *hub.commands.lock().unwrap() = command_writer(Stuck(stuck));
    let (done, finished) = std::sync::mpsc::channel();
    let sender = std::thread::spawn(move || {
        for _ in 0..1000 {
            hub.rumble(1.0, 1.0, 100);
        }
        done.send(()).unwrap();
        drop(hub);
    });
    assert!(finished.recv_timeout(Duration::from_secs(20)).is_ok());
    drop(let_go);
    sender.join().unwrap();
}

#[test]
fn a_hang_names_the_controller_helper_s_pipe_when_nobody_reads_it() {
    let (let_go, stuck) = std::sync::mpsc::channel();
    let hub = GamepadHub::start_inner(None, false);
    *hub.commands.lock().unwrap() = command_writer(Stuck(stuck));
    hub.rumble(1.0, 1.0, 100);
    let said = || lumap_core::flight::threads_line(&lumap_core::flight::threads(Instant::now()));
    let until = Instant::now() + Duration::from_secs(20);
    while !said().contains("controller commands: writing to the controller helper (") {
        assert!(Instant::now() < until, "{}", said());
        std::thread::sleep(Duration::from_millis(5));
    }
    drop(let_go);
}

#[test]
fn closing_still_tells_the_helper_to_stop_every_motor() {
    struct Heard(std::sync::mpsc::Sender<String>);
    impl Write for Heard {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let _ = self.0.send(String::from_utf8_lossy(bytes).into_owned());
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let (said, heard) = std::sync::mpsc::channel();
    let hub = GamepadHub::start_inner(None, false);
    *hub.commands.lock().unwrap() = command_writer(Heard(said));
    drop(hub);
    let stop = format_rumble_command(0.0, 0.0, 0, 0.0);
    assert!(heard.iter().any(|line| line == stop));
}
