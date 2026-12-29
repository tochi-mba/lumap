//! Unit tests for per-address and shared role-PIN rate limiting and rotation.

use super::pin_limit::{
    MAX_PIN_FAILURES, MAX_SHARED_PIN_FAILURES, PIN_LOCKOUT_SECS, ROTATE_PIN_FAILURES,
    SHARED_PIN_WINDOW_SECS,
};
use super::*;
use std::net::{IpAddr, Ipv4Addr};

fn ip(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(192, 168, 1, last))
}

#[test]
fn five_wrong_pins_from_one_address_do_not_block_another_address() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Guest, 1_000);
    let attacker = Some(ip(10));
    let guest = Some(ip(11));

    for i in 0..MAX_PIN_FAILURES {
        let err = store
            .redeem_pin_from(attacker, "000000", None, 1_000 + i as u64, false)
            .unwrap_err();
        assert_eq!(err, PinRedeemError::Invalid);
    }

    // Attacker is locked out with a countdown message.
    let err = store
        .redeem_pin_from(attacker, &pin.pin, None, 1_005, false)
        .unwrap_err();
    assert_eq!(
        err,
        PinRedeemError::Locked {
            retry_after_secs: PIN_LOCKOUT_SECS - 1,
            message: "Too many wrong PINs. Try again in 29 seconds.".into(),
        }
    );

    // Owner notice reports the 5 wrong attempts.
    let notices = store.take_pin_notices();
    assert_eq!(notices, vec![PinNotice::WrongAttempts { count: 5 }]);
    assert_eq!(notices[0].message(), "Someone typed a wrong PIN 5 times.");
    assert!(store.take_pin_notices().is_empty());

    // Another phone with the right PIN still gets in.
    let (phone, token, _) = store
        .redeem_pin_from(guest, &pin.pin, Some("Friend"), 1_005, false)
        .unwrap();
    assert_eq!(phone.role, RemoteRole::Guest);
    assert!(store.verify_token(&token, 1_006).is_some());
}

#[test]
fn lockout_countdown_decrements_and_uses_singular_second() {
    let store = PhoneStore::new_in_memory();
    let addr = Some(ip(20));
    for _ in 0..MAX_PIN_FAILURES {
        let _ = store.redeem_pin_from(addr, "111111", None, 2_000, false);
    }
    let at_30 = store
        .redeem_pin_from(addr, "111111", None, 2_000, false)
        .unwrap_err();
    assert_eq!(
        at_30.message(),
        "Too many wrong PINs. Try again in 30 seconds."
    );
    let at_1 = store
        .redeem_pin_from(addr, "111111", None, 2_029, false)
        .unwrap_err();
    assert_eq!(
        at_1.message(),
        "Too many wrong PINs. Try again in 1 second."
    );
    // Once 30 seconds pass, attempts are accepted again.
    let after = store
        .redeem_pin_from(addr, "111111", None, 2_030, false)
        .unwrap_err();
    assert_eq!(after, PinRedeemError::Invalid);
}

#[test]
fn ten_wrong_pins_from_one_address_rotate_active_role_pins() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Room, 3_000);
    let old_code = pin.pin.clone();
    let attacker = Some(ip(30));

    let mut now = 3_000u64;
    for i in 0..ROTATE_PIN_FAILURES {
        if i == MAX_PIN_FAILURES {
            now += PIN_LOCKOUT_SECS;
        }
        let err = store
            .redeem_pin_from(attacker, "222222", None, now, false)
            .unwrap_err();
        assert_eq!(err, PinRedeemError::Invalid);
    }

    let notices = store.take_pin_notices();
    assert_eq!(notices.len(), 3);
    assert_eq!(notices[0], PinNotice::WrongAttempts { count: 5 });
    assert_eq!(notices[1], PinNotice::WrongAttempts { count: 10 });
    let PinNotice::PinRotated { new_pin } = &notices[2] else {
        panic!("expected PinRotated notice, got {:?}", notices[2]);
    };
    assert_eq!(new_pin.len(), 6);
    assert_ne!(new_pin, &old_code);
    assert_eq!(notices[2].message(), format!("The PIN is now {new_pin}."));

    // Old PIN no longer works even from a clean address; the rotated PIN does.
    let bystander = Some(ip(31));
    assert_eq!(
        store
            .redeem_pin_from(bystander, &old_code, None, now + 1, false)
            .unwrap_err(),
        PinRedeemError::Invalid
    );
    let (phone, _, _) = store
        .redeem_pin_from(bystander, new_pin, None, now + 1, false)
        .unwrap();
    assert_eq!(phone.role, RemoteRole::Room);
}

#[test]
fn shared_window_locks_distributed_guessing_and_expires_after_window() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Guest, 4_000);

    // 30 failures spread across 30 distinct addresses within 60 seconds trip the shared lock.
    for i in 0..MAX_SHARED_PIN_FAILURES {
        let addr = Some(ip(50 + i as u8));
        let err = store
            .redeem_pin_from(addr, "333333", None, 4_000 + i as u64, false)
            .unwrap_err();
        assert_eq!(err, PinRedeemError::Invalid);
    }

    let locked_at = 4_000 + (MAX_SHARED_PIN_FAILURES as u64) - 1;
    let fresh = Some(ip(200));
    let err = store
        .redeem_pin_from(fresh, &pin.pin, None, locked_at, false)
        .unwrap_err();
    assert_eq!(
        err,
        PinRedeemError::Locked {
            retry_after_secs: PIN_LOCKOUT_SECS,
            message: "Too many wrong PINs. Try again in 30 seconds.".into(),
        }
    );
    assert_eq!(
        store.take_pin_notices(),
        vec![PinNotice::WrongAttempts {
            count: MAX_SHARED_PIN_FAILURES,
        }]
    );

    // After the shared lockout ends, a clean address can redeem the PIN again.
    let (phone, _, _) = store
        .redeem_pin_from(fresh, &pin.pin, None, locked_at + PIN_LOCKOUT_SECS, false)
        .unwrap();
    assert_eq!(phone.role, RemoteRole::Guest);
}

#[test]
fn shared_window_prunes_failures_older_than_sixty_seconds() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Guest, 5_000);
    let half = MAX_SHARED_PIN_FAILURES / 2;

    for i in 0..half {
        let _ = store.redeem_pin_from(Some(ip(1 + i as u8)), "444444", None, 5_000, false);
    }
    // Wait past the 60-second rolling window, then submit another half-budget of failures.
    let later = 5_000 + SHARED_PIN_WINDOW_SECS;
    for i in 0..half {
        let _ = store.redeem_pin_from(Some(ip(100 + i as u8)), "444444", None, later, false);
    }

    // Old failures aged out, so a fresh address is not blocked.
    let (phone, _, _) = store
        .redeem_pin_from(Some(ip(250)), &pin.pin, None, later + 1, false)
        .unwrap();
    assert_eq!(phone.role, RemoteRole::Guest);
}

#[test]
fn legacy_redeem_pin_delegates_without_changing_signature() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Show, 6_000);
    for _ in 0..MAX_PIN_FAILURES {
        assert_eq!(
            store.redeem_pin("555555", None, 6_000, false).unwrap_err(),
            "Invalid or expired PIN."
        );
    }
    assert_eq!(
        store.redeem_pin(&pin.pin, None, 6_001, false).unwrap_err(),
        "Too many PIN attempts. Wait before trying again."
    );
    let (phone, _, _) = store
        .redeem_pin(&pin.pin, Some("Desk"), 6_000 + PIN_LOCKOUT_SECS, false)
        .unwrap();
    assert_eq!(phone.role, RemoteRole::Show);
}

#[test]
fn track_map_stays_bounded_under_address_churn() {
    let mut limits = pin_limit::PinLimits::default();
    let mut pins = Vec::new();
    for i in 0..1_050u16 {
        let a = ((i >> 8) & 0xff) as u8;
        let b = (i & 0xff) as u8;
        let addr = Some(IpAddr::V4(Ipv4Addr::new(10, 0, a, b)));
        limits.record_failure(addr, 7_000, &mut pins);
    }
    assert_eq!(limits.tracked_addrs_len(), 1_024);
    assert!(limits.take_notices().len() <= 32);
}
