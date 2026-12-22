//! Wrong PINs make only the phone that types them wait, proved over the real socket with phones
//! at different addresses: a guest cannot keep another guest or the owner out, and guessing is
//! still slowed for each address and for all of them together.

use super::*;
use std::net::IpAddr;

fn at(n: u8) -> IpAddr {
    [192, 0, 2, n].into()
}

/// Types `pin` on a phone at `ip` that holds `headers`: the status and what it is told.
fn type_pin(server: &RemoteServer, ip: IpAddr, headers: &str, pin: &str) -> (u16, Value) {
    let body = json!({ "pin": pin }).to_string();
    let (status, _, said) = http_from(server.tls_relay_port, ip, "/api/pair", headers, &body);
    (status, serde_json::from_str(&said).unwrap())
}

fn role_pin(server: &RemoteServer, role: RemoteRole) -> String {
    server.phones().issue_role_pin(role, unix_secs()).pin
}

/// Eight digits that are neither the session's PIN nor any of `pins`.
fn wrong_pin(server: &RemoteServer, pins: &[&str]) -> String {
    (0..)
        .map(|n| format!("{n:08}"))
        .find(|p| *p != server.pin() && !pins.contains(&p.as_str()))
        .unwrap()
}

#[test]
fn a_guests_wrong_pins_make_only_that_guest_wait_and_say_until_when() {
    let server = RemoteServer::bind(0).unwrap();
    let pin = role_pin(&server, RemoteRole::Guest);
    let wrong = wrong_pin(&server, &[&pin]);
    for _ in 0..5 {
        assert_eq!(type_pin(&server, at(1), "", &wrong).0, 401);
    }
    // Even the right PIN is not looked at now, and is not used up.
    let (status, said) = type_pin(&server, at(1), "", &pin);
    assert_eq!(status, 429, "{said}");
    let secs = said["retry_after"].as_u64().unwrap();
    assert!((1..=30).contains(&secs), "{said}");
    let words = said["error"].as_str().unwrap();
    assert!(
        words.starts_with("Too many wrong PINs. Try again in ") && words.contains("second"),
        "{words}"
    );
    // Another guest's phone types it at the same moment, and is in.
    let (status, said) = type_pin(&server, at(2), "", &pin);
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["phone"]["role"], "guest");
}

#[test]
fn the_owners_pin_for_this_phone_gets_in_whatever_a_guest_at_the_same_address_types() {
    let server = RemoteServer::bind(0).unwrap();
    let pin = role_pin(&server, RemoteRole::Full);
    let wrong = wrong_pin(&server, &[&pin]);
    let guest = bearer(&server.role_token(RemoteRole::Guest));
    for _ in 0..8 {
        let _ = type_pin(&server, at(1), &guest, &wrong);
    }
    assert_eq!(type_pin(&server, at(1), &guest, &wrong).0, 429);
    assert_eq!(type_pin(&server, at(1), "", &wrong).0, 429);

    // The owner's phone, behind the same router, came in by the full link. It mistypes once.
    let owner = bearer(server.token());
    assert_ne!(type_pin(&server, at(1), &owner, &wrong).0, 200);
    let (status, said) = type_pin(&server, at(1), &owner, &pin);
    assert_eq!(status, 200, "{said}");
    assert_eq!(said["phone"]["role"], "full");
}

#[test]
fn guessing_from_many_addresses_is_slowed_and_a_new_phone_still_gets_in() {
    let server = RemoteServer::bind(0).unwrap();
    let pin = role_pin(&server, RemoteRole::Guest);
    let wrong = wrong_pin(&server, &[&pin]);
    for n in 1..=40 {
        assert_eq!(type_pin(&server, at(n), "", &wrong).0, 401, "address {n}");
    }
    // One wrong PIN in the rush is enough to wait; nobody waits for somebody else's.
    let (status, said) = type_pin(&server, at(40), "", &wrong);
    assert_eq!(status, 429, "{said}");
    let (status, said) = type_pin(&server, at(41), "", &pin);
    assert_eq!(status, 200, "{said}");
}

#[test]
fn both_pins_are_eight_digits_also_after_a_change() {
    let server = RemoteServer::bind(0).unwrap();
    let eight = |pin: &str| pin.len() == 8 && pin.bytes().all(|b| b.is_ascii_digit());
    let first = server.pin();
    assert!(eight(&first), "{first}");
    for _ in 0..20 {
        let pin = role_pin(&server, RemoteRole::Full);
        assert!(eight(&pin), "{pin}");
    }
    // Ten wrong PINs from everybody change the session's.
    let wrong = wrong_pin(&server, &[]);
    for n in 1..=10 {
        assert_eq!(type_pin(&server, at(n), "", &wrong).0, 401);
    }
    let second = server.pin();
    assert!(eight(&second) && second != first, "{first} {second}");
}

#[test]
fn a_pin_is_taken_with_or_without_its_space_and_never_with_six_digits() {
    let server = RemoteServer::bind(0).unwrap();
    let shown = auth::pin_in_groups;
    for (pin, guesser) in [(server.pin(), 1), (role_pin(&server, RemoteRole::Room), 2)] {
        assert_eq!(shown(&pin), format!("{} {}", &pin[..4], &pin[4..]));
        // Six digits, as an older lumap would have shown, and one digit too many.
        for typed in [
            pin[..6].to_string(),
            pin[2..].to_string(),
            format!("{pin}0"),
        ] {
            let (status, said) = type_pin(&server, at(guesser), "", &typed);
            assert_eq!(status, 401, "{typed}: {said}");
        }
        let pasted = format!(" {} \n", shown(&pin));
        let (status, said) = type_pin(&server, at(3), "", &pasted);
        assert_eq!(status, 200, "{said}");
    }
    // Without the space.
    assert_eq!(type_pin(&server, at(3), "", &server.pin()).0, 200);
    let pin = role_pin(&server, RemoteRole::Room);
    assert_eq!(type_pin(&server, at(3), "", &pin).0, 200);
}

#[test]
fn a_pin_does_not_outlive_lumap_so_an_old_short_one_is_never_taken() {
    let dir = tempfile::tempdir().unwrap();
    let file = phones::phones_path_in(dir.path());
    // A file that names a PIN of six digits, as no lumap has ever written one.
    let pins = json!([{ "id": "pin-1", "pin": "123456", "role": "full",
        "created_unix": 0, "expires_unix": u64::MAX, "used": false }]);
    let old = json!({ "version": 1, "phones": [], "pins": pins });
    std::fs::write(&file, old.to_string()).unwrap();
    let store = phones::PhoneStore::load_from_dir(dir.path());
    let from = phones::PinFrom::new(at(1), None);
    let now = unix_secs();
    assert_eq!(
        store.redeem_pin(from, "123456", None, now, false).err(),
        Some(phones::PinRefusal::Wrong)
    );
    // Nor does one of today's get into the file.
    let pin = store.issue_role_pin(RemoteRole::Room, now).pin;
    let kept = store.issue_role_pin(RemoteRole::Full, now).pin;
    assert!(store.redeem_pin(from, &pin, None, now, false).is_ok());
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(
        !written.contains(&kept) && !written.contains("pins"),
        "{written}"
    );
}
