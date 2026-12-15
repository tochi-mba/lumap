//! Many controllers at once, as the helper's lines describe them: they come, go quiet, come
//! back on another handle, and are shown twice. No controller is attached where this runs.
#![allow(clippy::unwrap_used)]

use super::devices::FOUR_XBOX;
use super::*;

/// A `DualSense` USB report with a button held: cross (`0x20`), or nothing.
fn report(cross: bool) -> Vec<u8> {
    let mut r = vec![0u8; 64];
    r[0] = 0x01;
    r[1..5].fill(128);
    r[8] = if cross { 0x28 } else { 0x08 };
    r[33] = 0x80;
    r[53] = 0x07;
    r
}

/// What the helper says of the Sony pad number `n` on handle `handle`.
fn sony(handle: u8, n: u8, cross: bool) -> SonyLine {
    let hex = format_hid_command(&report(cross));
    let line = format!("S {handle} 3302:48 a0ab510000{n:02x} {}", hex[2..].trim());
    sony::parse_sony_line(&line).unwrap()
}

fn mac(n: u8) -> ControllerKey {
    ControllerKey::Mac([0xA0, 0xAB, 0x51, 0, 0, n])
}

fn keys(g: &mut Shared, now: Instant) -> Vec<ControllerKey> {
    g.devices(now).iter().map(|d| d.key).collect()
}

#[test]
fn ten_sony_pads_are_ten_controllers_and_each_keeps_its_name_wherever_it_comes_back() {
    let hub = GamepadHub::start_inner(None, false);
    let mut g = hub.shared.lock().unwrap();
    let start = Instant::now();
    for n in 0..10 {
        g.take_sony(&sony(n, n + 1, false), start);
    }
    let devs = g.devices(start);
    assert_eq!(devs.len(), 10);
    for (n, d) in (0u8..).zip(&devs) {
        assert_eq!(d.key, mac(n + 1));
        assert_eq!(d.light, Some(n), "every one has its own light bar");
        assert_eq!(d.rumble_slot, Some(sony::SONY_RUMBLE_BASE + n));
    }

    // Number 4 goes quiet (its battery died, its cable came out); the others carry on.
    let later = start + Duration::from_secs(1);
    for n in (0..10).filter(|n| *n != 3) {
        g.take_sony(&sony(n, n + 1, false), later);
    }
    let left = keys(&mut g, later);
    assert_eq!(left.len(), 9);
    assert!(!left.contains(&mac(4)));

    // It is back on another handle, and so is number 1: both are who they were.
    let back = later + Duration::from_secs(1);
    g.take_sony(&sony(12, 4, false), back);
    g.take_sony(&sony(3, 1, false), back);
    let devs = g.devices(back);
    assert_eq!(devs.len(), 2);
    let by = |key: ControllerKey| devs.iter().find(|d| d.key == key).unwrap();
    assert_eq!(by(mac(4)).light, Some(12));
    assert_eq!(by(mac(1)).light, Some(3));
}

#[test]
fn one_pad_on_the_cable_and_on_bluetooth_at_once_is_listed_once() {
    let hub = GamepadHub::start_inner(None, false);
    let mut g = hub.shared.lock().unwrap();
    let now = Instant::now();
    g.take_sony(&sony(0, 1, false), now);
    g.take_sony(&sony(1, 1, false), now);
    g.take_sony(&sony(2, 2, false), now);
    assert_eq!(keys(&mut g, now), [mac(1), mac(2)]);
}

#[test]
fn an_xinput_pad_that_is_one_of_the_sony_pads_is_found_out_by_what_is_pressed() {
    let hub = GamepadHub::start_inner(None, false);
    let mut g = hub.shared.lock().unwrap();
    let start = Instant::now();
    // `DS4Windows` without its UDP server: an XInput pad nobody knows the address of, and the
    // Sony pad itself. Another Sony pad lies still.
    let mut at = start;
    let mut step = |g: &mut Shared, x: &str, report: &[u8]| {
        at += Duration::from_millis(400);
        g.take_xinput(parse_xinput_slot_line(x).unwrap(), at);
        let hex = format_hid_command(report);
        let line = format!("S 0 3302:48 a0ab51000001 {}", hex[2..].trim());
        g.take_sony(&sony::parse_sony_line(&line).unwrap(), at);
        g.take_sony(&sony(1, 2, false), at);
        g.devices(at)
    };
    let rest = report(false);
    assert_eq!(step(&mut g, "X 1 0 0 0 0 0 0 0 0 0", &rest).len(), 3);
    let mut left = rest.clone();
    left[1] = 0;
    let mut right = rest.clone();
    right[1] = 255;
    // The stick left, the stick right, then cross: three things both show.
    step(&mut g, "X 1 -32767 0 0 0 0 0 0 0 0", &left);
    step(&mut g, "X 1 0 0 0 0 0 0 0 0 0", &rest);
    step(&mut g, "X 1 32767 0 0 0 0 0 0 0 0", &right);
    step(&mut g, "X 1 0 0 0 0 0 0 0 0 0", &rest);
    step(&mut g, "X 1 0 0 0 0 0 0 4096 0 0", &report(true));
    let devs = step(&mut g, "X 1 0 0 0 0 0 0 0 0 0", &rest);
    assert_eq!(devs.len(), 2, "{devs:?}");
    assert_eq!(devs[0].key, mac(1));
    assert_eq!(
        devs[0].rumble_slot,
        Some(0),
        "it rumbles through DS4Windows"
    );
    assert_eq!(devs[0].light, Some(0), "and has its own light bar");
    assert_eq!(devs[1].key, mac(2));
}

#[test]
fn four_xbox_pads_fill_windows_and_say_so() {
    let hub = GamepadHub::start_inner(None, false);
    let now = Instant::now();
    {
        let mut g = hub.shared.lock().unwrap();
        for k in 0..4 {
            let line = format!("X 1 0 0 0 0 0 0 0 0 {k}");
            g.take_xinput(parse_xinput_slot_line(&line).unwrap(), now);
        }
        // A Sony pad past them is still reached, light and rumble.
        g.take_sony(&sony(5, 9, false), now);
    }
    let devs = hub.devices();
    assert_eq!(devs.len(), 5);
    assert_eq!(devs[4].light, Some(5));
    assert!(devs[4].rumble_slot.is_some());
    assert!(hub.hints(&devs).contains(&FOUR_XBOX));
}
