//! The phone store: remembering phones, invitations, Allow, PINs, caps and the file.
use super::*;
use serde_json::Value;

/// A phone with no link, at one address.
fn someone() -> PinFrom {
    PinFrom::new([192, 0, 2, 1].into(), None)
}

#[test]
fn phone_key_persists_across_restart_without_plaintext_secrets_or_ips() {
    let dir = tempfile::tempdir().unwrap();
    let store1 = PhoneStore::load_from_dir(dir.path());
    let inv = store1.create_invite(RemoteRole::Room, InviteLifetime::TenMinutes, 1_000);
    let InviteOutcome::Granted {
        phone,
        token,
        set_cookie,
    } = store1
        .redeem_invite(&inv.code, Some("Living Room"), 1_005, true)
        .unwrap()
    else {
        panic!()
    };
    assert!(set_cookie.contains("Max-Age=15552000") && set_cookie.contains("; Secure"));
    let disk = std::fs::read_to_string(phones_path_in(dir.path())).unwrap();
    assert!(!disk.contains(&token) && !disk.contains("127.0.0.1") && disk.contains("Living Room"));
    let v = PhoneStore::load_from_dir(dir.path())
        .verify_token(&token, 1_100)
        .unwrap();
    assert_eq!(
        (v.id, v.name, v.role, v.last_seen_unix),
        (phone.id, "Living Room".into(), RemoteRole::Room, 1_100)
    );
}

#[test]
fn the_id_of_a_removed_phone_is_never_given_to_another_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let pair = |store: &PhoneStore| {
        let pin = store.issue_role_pin(RemoteRole::Full, 1_000);
        store
            .redeem_pin(someone(), &pin.pin, None, 1_001, false)
            .unwrap()
            .0
            .id
    };
    let store = PhoneStore::load_from_dir(dir.path());
    let kept = pair(&store);
    let removed = pair(&store);
    assert!(store.remove_phone(&removed).is_some());
    let store = PhoneStore::load_from_dir(dir.path());
    let next = pair(&store);
    assert!(next != removed && next != kept, "{next}");
}

#[test]
fn show_and_full_invitations_require_two_digit_allow_gate() {
    let store = PhoneStore::new_in_memory();
    for (idx, role) in [RemoteRole::Show, RemoteRole::Full].into_iter().enumerate() {
        let inv = store.create_invite(role, InviteLifetime::UntilClosed, 100);
        let InviteOutcome::PendingApproval {
            pending,
            claim_secret,
        } = store.redeem_invite(&inv.code, None, 105, false).unwrap()
        else {
            panic!()
        };
        assert_eq!(pending.code.len(), 2);
        assert_eq!(store.list_phones(106).len(), idx);
        assert!(matches!(
            store.poll_pending(&pending.pending_id, &claim_secret, 106, false),
            PendingPollOutcome::Waiting { .. }
        ));
        let approved = store.approve_pending(&pending.pending_id, 110).unwrap();
        let PendingPollOutcome::Approved { phone, token, .. } =
            store.poll_pending(&pending.pending_id, &claim_secret, 111, false)
        else {
            panic!()
        };
        assert_eq!(
            (phone.id, store.verify_token(&token, 112).unwrap().role),
            (approved.id, role)
        );
    }
}

#[test]
fn remove_and_party_over_revoke_targets_and_guest_expires_at_12h() {
    let store = PhoneStore::new_in_memory();
    let gi = store.create_invite(RemoteRole::Guest, InviteLifetime::TenMinutes, 10);
    let ri = store.create_invite(RemoteRole::Room, InviteLifetime::TenMinutes, 10);
    let grant = |c: &str, n: &str, t: u64| match store.redeem_invite(c, Some(n), t, false).unwrap()
    {
        InviteOutcome::Granted { phone, token, .. } => (phone, token),
        InviteOutcome::PendingApproval { .. } => panic!("expected Granted"),
    };
    let ((g1, g1t), (g2, g2t), (_r1, r1t)) = (
        grant(&gi.code, "G1", 20),
        grant(&gi.code, "G2", 25),
        grant(&ri.code, "R1", 30),
    );
    assert_eq!(store.remove_phone(&g1.id).as_deref(), Some(g1.id.as_str()));
    assert!(store.wait_for_revocation(&g1.id, Duration::from_millis(10)));
    assert!(
        store.verify_token(&g1t, 40).is_none()
            && store.verify_token(&g2t, 40).is_some()
            && store.verify_token(&r1t, 40).is_some()
    );
    assert_eq!(store.party_over(50), vec![g2.id]);
    assert!(store.verify_token(&g2t, 51).is_none() && store.verify_token(&r1t, 51).is_some());
    assert!(store
        .redeem_invite(&gi.code, Some("Late"), 60, false)
        .is_err());
    let gi2 = store.create_invite(RemoteRole::Guest, InviteLifetime::TenMinutes, 90);
    let (g3, g3t) = grant(&gi2.code, "G3", 100);
    assert_eq!(g3.expires_unix, Some(100 + GUEST_TTL_SECS));
    assert!(
        store.verify_token(&g3t, 100 + GUEST_TTL_SECS - 1).is_some()
            && store.verify_token(&g3t, 100 + GUEST_TTL_SECS).is_none()
    );
}

#[test]
fn role_scoped_pin_is_single_use_and_expires_after_10_minutes() {
    let store = PhoneStore::new_in_memory();
    let pin = store.issue_role_pin(RemoteRole::Room, 1_000);
    let (phone, token, _) = store
        .redeem_pin(someone(), &pin.pin, Some("Spare"), 1_100, false)
        .unwrap();
    assert_eq!((phone.role, pin.pin.len()), (RemoteRole::Room, 6));
    assert!(
        store.verify_token(&token, 1_101).is_some()
            && store
                .redeem_pin(someone(), &pin.pin, None, 1_102, false)
                .is_err()
    );
    let expired = store.issue_role_pin(RemoteRole::Guest, 2_000);
    assert!(store
        .redeem_pin(someone(), &expired.pin, None, 2_600, false)
        .is_err());
}

#[test]
fn generated_home_icons_are_valid_180_and_512_pngs() {
    for (bytes, expected) in [
        (apple_touch_icon_png(), 180u32),
        (manifest_icon_512_png(), 512u32),
    ] {
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        assert_eq!((w, h), (expected, expected));
        assert!(bytes.ends_with(b"IEND\xaeB`\x82"));
    }
    let manifest: Value = serde_json::from_str(manifest_json()).unwrap();
    assert_eq!(
        (
            manifest["start_url"].as_str(),
            manifest["icons"][1]["sizes"].as_str(),
            manifest["icons"][2]["sizes"].as_str()
        ),
        (Some("/"), Some("180x180"), Some("512x512"))
    );
}

fn granted(store: &PhoneStore, code: &str, name: &str, now: u64) -> (KnownPhoneSummary, String) {
    match store.redeem_invite(code, Some(name), now, false).unwrap() {
        InviteOutcome::Granted { phone, token, .. } => (phone, token),
        InviteOutcome::PendingApproval { .. } => panic!("expected Granted"),
    }
}

/// Redeems fresh `role` invitations (one per [`MAX_PHONES_PER_INVITE`] phones) `n` times
/// from `now`; the refusals, each of which must be [`PHONES_FULL`].
fn flood(store: &PhoneStore, role: RemoteRole, name: &str, n: usize, now: u64) -> usize {
    let mut refused = 0;
    let mut invite = store.create_invite(role, InviteLifetime::UntilClosed, now);
    for i in 0..n {
        if i % MAX_PHONES_PER_INVITE == 0 {
            invite = store.create_invite(role, InviteLifetime::UntilClosed, now);
        }
        if let Err(why) = store.redeem_invite(&invite.code, Some(name), now + i as u64, false) {
            assert_eq!(why, PHONES_FULL);
            refused += 1;
        }
    }
    refused
}

/// The owner's new Full phone, through the invitation, **Allow** and the phone's poll.
fn owner_allows_a_full_phone(store: &PhoneStore, now: u64) -> KnownPhoneSummary {
    let full = store.create_invite(RemoteRole::Full, InviteLifetime::TenMinutes, now);
    let InviteOutcome::PendingApproval {
        pending,
        claim_secret,
    } = store
        .redeem_invite(&full.code, None, now + 1, false)
        .unwrap()
    else {
        panic!("a Full invite waits for Allow")
    };
    let owner = store.approve_pending(&pending.pending_id, now + 2).unwrap();
    assert!(matches!(
        store.poll_pending(&pending.pending_id, &claim_secret, now + 3, false),
        PendingPollOutcome::Approved { .. }
    ));
    owner
}

#[test]
fn a_guests_flood_of_redeems_stops_at_the_cap_and_the_owner_still_gets_in() {
    let dir = tempfile::tempdir().unwrap();
    let store = PhoneStore::load_from_dir(dir.path());
    let room = store.create_invite(RemoteRole::Room, InviteLifetime::TenMinutes, 100);
    let (owners_room, room_token) = granted(&store, &room.code, "Kitchen", 101);
    let long_name = "n".repeat(10_000);
    let refused = flood(
        &store,
        RemoteRole::Guest,
        &long_name,
        MAX_KNOWN_PHONES + 50,
        200,
    );
    assert_eq!(refused, 51, "the 256th phone is the last one remembered");
    assert_eq!(store.list_phones(1_000).len(), MAX_KNOWN_PHONES);
    let disk: Value =
        serde_json::from_str(&std::fs::read_to_string(phones_path_in(dir.path())).unwrap())
            .unwrap();
    let on_disk = disk["phones"].as_array().unwrap();
    assert_eq!(
        on_disk.len(),
        MAX_KNOWN_PHONES,
        "the file stops growing too"
    );
    assert!(on_disk
        .iter()
        .all(|p| p["name"].as_str().unwrap().chars().count() <= 48));
    // The owner's phone that came before the flood is still let in.
    assert_eq!(
        store.verify_token(&room_token, 1_001).unwrap().id,
        owners_room.id
    );
    // A Room link adds no phone at the cap either: it came in with no Allow.
    let room2 = store.create_invite(RemoteRole::Room, InviteLifetime::TenMinutes, 1_000);
    assert_eq!(
        store
            .redeem_invite(&room2.code, None, 1_001, false)
            .unwrap_err(),
        PHONES_FULL
    );
    // The owner's allowed phone gets in, in the place of the guest heard from longest ago.
    let owner = owner_allows_a_full_phone(&store, 1_002);
    let phones = store.list_phones(1_010);
    assert_eq!(phones.len(), MAX_KNOWN_PHONES);
    assert!(phones.iter().any(|p| p.id == owner.id));
    assert!(phones.iter().any(|p| p.id == owners_room.id));
    // A right guest PIN at the cap is used up and counted like a wrong one: trying it again
    // says only that it is invalid.
    let pin = store.issue_role_pin(RemoteRole::Guest, 1_011);
    assert_eq!(
        store
            .redeem_pin(someone(), &pin.pin, None, 1_012, false)
            .unwrap_err(),
        PinRefusal::PhonesFull
    );
    assert_eq!(store.lock().pin_guard.wrong_from(someone()), 1);
    assert_eq!(
        store
            .redeem_pin(someone(), &pin.pin, None, 1_013, false)
            .unwrap_err(),
        PinRefusal::Wrong
    );
}

#[test]
fn a_room_links_flood_evicts_no_guest_and_the_owners_allowed_phone_still_gets_in() {
    let store = PhoneStore::new_in_memory();
    let guest = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
    let (real_guest, guest_token) = granted(&store, &guest.code, "Real guest", 11);
    // Someone with the Room link redeems it over and over (fresh links as each one fills).
    let refused = flood(&store, RemoteRole::Room, "Room", MAX_KNOWN_PHONES + 40, 20);
    assert_eq!(
        refused, 41,
        "Room phones are refused at the cap, like guests"
    );
    assert_eq!(store.list_phones(1_000).len(), MAX_KNOWN_PHONES);
    assert_eq!(
        store.verify_token(&guest_token, 1_000).unwrap().id,
        real_guest.id,
        "no guest was pushed out"
    );
    // The owner presses Allow: the phone gets in, in the place of the one guest.
    let owner = owner_allows_a_full_phone(&store, 1_001);
    assert!(store.verify_token(&guest_token, 1_010).is_none());
    assert!(store.is_revoked(&real_guest.id));
    // Then of the quietest Room phone, as no guest is left.
    let second = owner_allows_a_full_phone(&store, 1_020);
    let phones = store.list_phones(1_030);
    assert_eq!(phones.len(), MAX_KNOWN_PHONES);
    assert!(phones.iter().any(|p| p.id == owner.id));
    assert!(phones.iter().any(|p| p.id == second.id));
    assert_eq!(
        phones.iter().filter(|p| p.role == RemoteRole::Room).count(),
        MAX_KNOWN_PHONES - 2
    );
}

#[test]
fn an_allowed_phone_takes_a_full_phones_place_only_when_every_place_is_full() {
    let store = PhoneStore::new_in_memory();
    let first_full = owner_allows_a_full_phone(&store, 0).id;
    for i in 1..MAX_KNOWN_PHONES {
        let _ = owner_allows_a_full_phone(&store, 10 * i as u64);
    }
    let newest = owner_allows_a_full_phone(&store, 100_000);
    let phones = store.list_phones(100_010);
    assert_eq!(phones.len(), MAX_KNOWN_PHONES);
    assert!(phones.iter().any(|p| p.id == newest.id));
    assert!(
        !phones.iter().any(|p| p.id == first_full),
        "the quietest Full phone made room"
    );
}

#[test]
fn an_invitation_stops_letting_phones_in_at_its_own_cap() {
    let store = PhoneStore::new_in_memory();
    let guest = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
    for i in 0..MAX_PHONES_PER_INVITE {
        assert!(store
            .redeem_invite(&guest.code, None, 11 + i as u64, false)
            .is_ok());
    }
    assert_eq!(
        store
            .redeem_invite(&guest.code, None, 200, false)
            .unwrap_err(),
        INVITE_USED_UP
    );
    assert_eq!(store.list_phones(201).len(), MAX_PHONES_PER_INVITE);
    // A new invitation lets more in.
    let next = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 202);
    assert!(store.redeem_invite(&next.code, None, 203, false).is_ok());
}

#[test]
fn a_flood_of_allow_requests_stops_at_the_cap() {
    let store = PhoneStore::new_in_memory();
    let show = store.create_invite(RemoteRole::Show, InviteLifetime::UntilClosed, 10);
    for i in 0..MAX_PENDING_PHONES {
        assert!(store
            .redeem_invite(&show.code, None, 11 + i as u64, false)
            .is_ok());
    }
    assert_eq!(
        store
            .redeem_invite(&show.code, None, 40, false)
            .unwrap_err(),
        PENDING_FULL
    );
    assert_eq!(store.list_pending(41).len(), MAX_PENDING_PHONES);
    // They run out after ten minutes and make room again.
    assert!(store
        .redeem_invite(&show.code, None, 41 + INVITE_TTL_SECS, false)
        .is_ok());
}

#[test]
fn removed_phones_ids_are_kept_to_a_cap_and_their_streams_still_end() {
    let store = PhoneStore::new_in_memory();
    let guest = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
    let (first, _) = granted(&store, &guest.code, "First", 11);
    assert!(!store.is_revoked(&first.id));
    store.remove_phone(&first.id);
    for i in 0..(MAX_REVOKED_IDS + 20) {
        let guest = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 12);
        let (p, _) = granted(&store, &guest.code, "G", 12 + i as u64);
        store.remove_phone(&p.id);
    }
    let s = store.lock();
    assert_eq!(s.revoked_ids.len(), MAX_REVOKED_IDS);
    assert_eq!(s.revoked_order.len(), MAX_REVOKED_IDS);
    drop(s);
    assert!(
        store.is_revoked(&first.id),
        "a phone gone long ago is still gone"
    );
}

#[test]
fn a_held_file_write_does_not_hold_a_reader_of_the_store() {
    let dir = tempfile::tempdir().unwrap();
    let store = std::sync::Arc::new(PhoneStore::load_from_dir(dir.path()));
    let room = store.create_invite(RemoteRole::Room, InviteLifetime::UntilClosed, 100);
    let (phone, token) = granted(&store, &room.code, "Before", 101);
    let path = phones_path_in(dir.path());
    // The disk is slow: whoever writes the file now waits.
    let held = store.saver.hold();
    let writer = {
        let store = std::sync::Arc::clone(&store);
        let id = phone.id.clone();
        std::thread::spawn(move || store.rename_phone(&id, "After").unwrap())
    };
    let start = Instant::now();
    loop {
        // The frame's one look at the store, and a request checking a token, both answer.
        let (phones, pending) = store.view(102);
        assert!(pending.is_empty());
        assert!(store.verify_token(&token, 102).is_some());
        if phones[0].name == "After" {
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "the rename never ran"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        std::fs::read_to_string(&path).unwrap().contains("Before"),
        "the write is still held"
    );
    drop(held);
    writer.join().unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("After"));
}

#[test]
fn two_saves_racing_leave_the_newer_on_disk() {
    let dir = tempfile::tempdir().unwrap();
    let store = PhoneStore::load_from_dir(dir.path());
    let room = store.create_invite(RemoteRole::Room, InviteLifetime::UntilClosed, 100);
    let _ = granted(&store, &room.code, "Start", 101);
    let path = phones_path_in(dir.path());
    let older = {
        let mut s = store.lock();
        s.phones[0].summary.name = "Older".into();
        snapshot(&mut s)
    };
    let newer = {
        let mut s = store.lock();
        s.phones[0].summary.name = "Newer".into();
        snapshot(&mut s)
    };
    // The newer change's thread reaches the disk first.
    assert!(store.saver.save(newer));
    assert!(!store.saver.save(older), "an older snapshot is dropped");
    let disk = std::fs::read_to_string(&path).unwrap();
    assert!(disk.contains("Newer") && !disk.contains("Older"));

    // The same through the store's own calls, two renames whose writes wait on one slow disk.
    let store = std::sync::Arc::new(store);
    let id = store.list_phones(102)[0].id.clone();
    let held = store.saver.hold();
    let rename = |name: &'static str| {
        let mover = std::sync::Arc::clone(&store);
        let id = id.clone();
        let t = std::thread::spawn(move || mover.rename_phone(&id, name).unwrap());
        let start = Instant::now();
        while store_name(&store) != name {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(1));
        }
        t
    };
    let first = rename("First");
    let second = rename("Second");
    drop(held);
    first.join().unwrap();
    second.join().unwrap();
    let disk: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(disk["phones"][0]["name"], "Second");
}

fn store_name(store: &PhoneStore) -> String {
    store.view(102).0[0].name.clone()
}
