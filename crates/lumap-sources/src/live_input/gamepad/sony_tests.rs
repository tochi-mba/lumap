#![allow(clippy::unwrap_used)]
use super::*;
use crate::live_input::gamepad::dualsense::{DS4_PIDS, DUALSENSE_PID};
use crate::live_input::gamepad::GamepadButtons;

/// A recorded-looking `DualSense` USB input report: right stick hard down, R2 full, triangle,
/// the battery charging.
fn dualsense_usb() -> Vec<u8> {
    let mut r = vec![0u8; 64];
    r[0] = 0x01;
    r[1] = 128;
    r[2] = 128;
    r[3] = 128;
    r[4] = 255;
    r[6] = 255;
    r[8] = 0x80 | 8;
    r[33] = 0x80;
    r[53] = 0x15; // charging, level 5
    r
}

fn hex(bytes: &[u8]) -> String {
    crate::live_input::gamepad::format_hid_command(bytes)[2..]
        .trim_end()
        .to_uppercase()
}

fn link(pid: u16, out_len: u16) -> HidLink {
    HidLink {
        open: true,
        pid,
        out_len,
    }
}

/// The bytes of an `H <hex> <idx>` command and the handle it is for.
/// One handle open, the others not.
fn only(idx: usize, link: HidLink) -> [Option<HidLink>; MAX_SONY] {
    let mut links = [None; MAX_SONY];
    links[idx] = Some(link);
    links
}

fn report_of(cmd: &str) -> (Vec<u8>, u8) {
    let mut p = cmd.split_whitespace();
    assert_eq!(p.next(), Some("H"));
    let bytes = unhex(p.next().unwrap()).unwrap();
    (bytes, p.next().unwrap().parse().unwrap())
}

#[test]
fn helper_lines_carry_the_handle_its_product_its_mac_and_the_last_report() {
    let line = format!("S 2 3302:48 A0AB51C0FFEE {}", hex(&dualsense_usb()));
    let s = parse_sony_line(&line).unwrap();
    assert_eq!(s.idx, 2);
    assert_eq!(s.link, link(DUALSENSE_PID, 48));
    assert_eq!(s.mac, Some([0xA0, 0xAB, 0x51, 0xC0, 0xFF, 0xEE]));
    let pad = s.state().unwrap();
    assert_eq!(pad.source, GamepadSource::SonyHid);
    assert!((pad.right_y + 1.0).abs() < 1e-4);
    assert_eq!(pad.rt, 255);
    assert!(pad.buttons.has(GamepadButtons::NORTH));
    assert_eq!(pad.battery, Some("Charging"));
    assert!(pad.hid_connected);

    // Nothing read yet (another app holds the pad): a light link with no pad.
    let quiet = parse_sony_line("S 0 2508:64 - -").unwrap();
    assert_eq!(quiet.report, None);
    assert_eq!(quiet.mac, None);
    assert_eq!(quiet.state(), None);
    assert_eq!(quiet.link.pid, DS4_PIDS[1]);
    // Broken lines are refused.
    for bad in [
        "X 1 0 0",
        "S",
        "S 16 3302:48 - -",
        "S 0 0 - -",
        "S x 3302:48 - -",
    ] {
        assert_eq!(parse_sony_line(bad), None, "{bad}");
    }
    assert_eq!(parse_sony_line("S 1 3302:48 - 0g").unwrap().report, None);
    assert_eq!(parse_sony_line("S 1 3302:48 - 012").unwrap().report, None);
}

#[test]
fn only_a_twelve_digit_serial_is_a_mac() {
    assert_eq!(
        mac_of_serial("a0-ab-51-01-02-03"),
        Some([0xA0, 0xAB, 0x51, 1, 2, 3])
    );
    assert_eq!(mac_of_serial("000000000000"), None);
    assert_eq!(mac_of_serial("A0AB51"), None);
    assert_eq!(mac_of_serial("not a mac at"), None);
    assert_eq!(mac_of_serial("-"), None);
}

#[test]
fn sony_pads_take_the_free_pad_numbers_and_rumble_through_their_handle() {
    let pad = parse_sony_line(&format!("S 1 3302:48 - {}", hex(&dualsense_usb())))
        .unwrap()
        .state()
        .unwrap();
    let mut devs = vec![ControllerDevice {
        key: ControllerKey::Slot(0),
        slot: 0,
        rumble_slot: Some(0),
        light: None,
        state: GamepadState {
            connected: true,
            source: GamepadSource::XInput,
            ..GamepadState::default()
        },
    }];
    let mac = [1, 2, 3, 4, 5, 6];
    add_sony_pads(
        &mut devs,
        &[
            (1, None, pad),
            (3, Some(mac), pad),
            (2, None, GamepadState::default()),
        ],
        false,
    );
    assert_eq!(devs.len(), 3, "a pad that is not connected is left out");
    assert_eq!(devs[1].id(), "hid:1");
    assert_eq!(devs[1].label(), "Pad 2 (Sony direct)");
    assert_eq!(devs[1].rumble_slot, Some(SONY_RUMBLE_BASE + 1));
    assert_eq!(devs[2].key, ControllerKey::Mac(mac));
    assert_eq!(devs[2].slot, 2);
    assert_eq!(sony_index(devs[2].rumble_slot), Some(3));
    assert_eq!(sony_index(Some(0)), None);
    assert_eq!(
        devs[2].light,
        Some(3),
        "its light bar is on the same handle"
    );
    assert_eq!(sony_index(Some(SONY_RUMBLE_BASE + 16)), None);
    assert_eq!(sony_index(None), None);
}

#[test]
fn a_dualsense_takes_motors_and_light_bar_in_one_report_sent_on_change() {
    let t0 = Instant::now();
    let mut pads = HidPads::default();
    // Nothing asked of it yet: nothing is sent, even once it links.
    assert!(pads.tick(t0, true).is_empty());
    pads.set_links(&only(0, link(DUALSENSE_PID, 48)));
    assert_eq!(pads.first_open(), Some(0));
    assert!(pads.tick(t0, true).is_empty());

    pads.set_lightbar(0, [10, 20, 30], 5, 5);
    let cmds = pads.tick(t0, true);
    assert_eq!(cmds.len(), 1);
    let (r, idx) = report_of(&cmds[0]);
    assert_eq!(idx, 0);
    assert_eq!(r.len(), dualsense::USB_OUTPUT_LEN);
    assert_eq!(&r[45..48], &[10, 20, 30]);
    assert_eq!((r[3], r[4]), (0, 0));
    // Unchanged: nothing more.
    assert!(pads.tick(t0, true).is_empty());

    // A rumble goes out in a report that keeps the colour, and stops by itself.
    pads.rumble(0, 1.0, 0.5, 100, 0.0, t0);
    let (r, _) = report_of(&pads.tick(t0, true)[0]);
    assert_eq!((r[3], r[4]), (128, 255), "light then heavy motor");
    assert_eq!(&r[45..48], &[10, 20, 30]);
    assert!(pads.tick(t0 + Duration::from_millis(50), true).is_empty());
    let (r, _) = report_of(&pads.tick(t0 + Duration::from_millis(100), true)[0]);
    assert_eq!((r[3], r[4]), (0, 0));
    assert_eq!(&r[45..48], &[10, 20, 30]);
    assert!(pads.tick(t0 + Duration::from_millis(200), true).is_empty());

    // Linking again (unplugged and back) resends the colour.
    pads.set_links(&[None; MAX_SONY]);
    assert!(pads.tick(t0, true).is_empty(), "closed: nothing to send to");
    pads.set_links(&only(0, link(DUALSENSE_PID, 78)));
    let (r, _) = report_of(&pads.tick(t0, true)[0]);
    assert_eq!(r.len(), dualsense::BT_OUTPUT_LEN, "Bluetooth now");
    assert_eq!(&r[47..50], &[10, 20, 30]);
}

#[test]
fn a_pulsed_rumble_turns_the_motors_on_and_off_and_stop_all_ends_it() {
    let t0 = Instant::now();
    let mut pads = HidPads::default();
    pads.set_links(&only(1, link(DS4_PIDS[1], 32)));
    assert!(!pads.is_open(0) && pads.is_open(1) && !pads.is_open(99));
    assert_eq!(pads.first_open(), Some(1));
    // 10 Hz: a 100 ms period, on for the first 55 ms; never-asked colour is lumap's orange.
    pads.rumble(1, 1.0, 1.0, 1000, 10.0, t0);
    let (r, idx) = report_of(&pads.tick(t0 + Duration::from_millis(10), true)[0]);
    assert_eq!(idx, 1);
    assert_eq!(r[0], 0x05);
    assert_eq!(r[1], 0x07, "lumap drives the motors");
    assert_eq!((r[4], r[5]), (255, 255));
    assert_eq!(&r[6..9], &DEFAULT_RGB);
    let (r, _) = report_of(&pads.tick(t0 + Duration::from_millis(70), true)[0]);
    assert_eq!((r[4], r[5]), (0, 0));
    let (r, _) = report_of(&pads.tick(t0 + Duration::from_millis(110), true)[0]);
    assert_eq!((r[4], r[5]), (255, 255));
    // With an XInput pad live, DS4Windows keeps the motors of every pad it shows; one that is
    // asked to rumble through its own handle is not one of them.
    assert!(pads.tick(t0 + Duration::from_millis(115), false).is_empty());
    let mut quiet = HidPads::default();
    quiet.set_links(&only(1, link(DS4_PIDS[1], 32)));
    quiet.set_lightbar(1, [1, 2, 3], 0, 0);
    let (r, _) = report_of(&quiet.tick(t0, false)[0]);
    assert_eq!(r[1], 0x06, "the light bar alone");
    pads.stop_all(t0 + Duration::from_millis(120));
    let (r, _) = report_of(&pads.tick(t0 + Duration::from_millis(120), true)[0]);
    assert_eq!((r[4], r[5]), (0, 0));
    // Asking a handle that does not exist does nothing.
    pads.rumble(99, 1.0, 1.0, 100, 0.0, t0);
    pads.set_lightbar(99, [1, 1, 1], 0, 0);
    // Broken strengths read as off.
    pads.rumble(1, f32::NAN, 2.0, 100, f32::INFINITY, t0);
    let (r, _) = report_of(&pads.tick(t0, true)[0]);
    assert_eq!((r[4], r[5]), (255, 0), "light 1.0 clamped, heavy NaN off");
}

#[test]
fn each_pad_finds_its_own_handle_by_its_address_and_a_doubtful_one_is_left_dark() {
    let mac = |n: u8| [n, 1, 2, 3, 4, 5];
    let pad = |n: u8, rumble_slot: Option<u8>| ControllerDevice {
        key: ControllerKey::Mac(mac(n)),
        slot: n,
        rumble_slot,
        light: None,
        state: GamepadState {
            connected: true,
            ..GamepadState::default()
        },
    };
    let mut unknown = pad(9, Some(2));
    unknown.key = ControllerKey::Slot(2);
    // Two DS4Windows pads (one with no XInput slot), the handles opened in another order, one
    // handle whose pad nobody knows, and an Xbox pad.
    let handles = [(0, Some(mac(2))), (3, None), (7, Some(mac(1)))];
    let mut devs = [pad(1, Some(0)), pad(2, None), unknown];
    claim_handles(&mut devs, &handles);
    assert_eq!(devs.map(|d| d.light), [Some(7), Some(0), None]);
    assert_eq!(
        devs.map(|d| d.rumble_slot),
        [Some(0), Some(SONY_RUMBLE_BASE), Some(2)],
        "only a pad with no XInput slot rumbles through its handle"
    );
    assert_eq!(spare_handle(&devs, &handles), Some(3));
    // Alone with that one handle, it is its own as far as anybody can tell.
    let mut alone = [unknown];
    claim_handles(&mut alone, &[(3, None)]);
    assert_eq!(alone[0].light, Some(3));
    let mut alone = [unknown];
    claim_handles(&mut alone, &[]);
    assert_eq!(alone[0].light, None);
}
