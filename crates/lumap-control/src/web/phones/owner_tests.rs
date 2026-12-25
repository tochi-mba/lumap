//! The owner's buttons at the computer write the file off the frame, and an open event stream
//! counts as its phone being heard from.
use super::*;
use crate::web::stream::{run_stream_guarded, Hub, StreamGuard};
use std::sync::{mpsc, Arc};
use std::time::{SystemTime, UNIX_EPOCH};

fn real_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A phone let in by a Room, Guest or Game invitation at `now`, and its token.
fn let_in(
    store: &PhoneStore,
    role: RemoteRole,
    name: &str,
    now: u64,
) -> (KnownPhoneSummary, String) {
    let inv = store.create_invite(role, InviteLifetime::UntilClosed, now);
    let InviteOutcome::Granted { phone, token, .. } = store
        .redeem_invite(&inv.code, Some(name), now, false)
        .unwrap()
    else {
        panic!("a {role:?} invitation lets the phone in at once")
    };
    (phone, token)
}

/// The owner's new Full phone through the invitation and **Allow** at the computer.
fn owner_allows(store: &PhoneStore, now: u64) -> KnownPhoneSummary {
    let full = store.create_invite(RemoteRole::Full, InviteLifetime::TenMinutes, now);
    let InviteOutcome::PendingApproval { pending, .. } =
        store.redeem_invite(&full.code, None, now, false).unwrap()
    else {
        panic!("a Full invite waits for Allow")
    };
    store
        .approve_pending_from_computer(&pending.pending_id, now)
        .unwrap()
}

#[test]
fn a_room_display_holding_its_stream_open_is_not_the_phone_that_gives_way() {
    let store = Arc::new(PhoneStore::new_in_memory());
    let now = real_now();
    // The wall's own display came in first and has asked for nothing since: one long stream.
    let (wall, _) = let_in(&store, RemoteRole::Room, "Wall display", now - 10_000);
    // Room phones that came later and went away, filling every place.
    let mut gone = Vec::new();
    for i in 1..MAX_KNOWN_PHONES as u64 {
        gone.push(
            let_in(&store, RemoteRole::Room, "Room", now - 5_000 + i)
                .0
                .id,
        );
    }
    assert_eq!(store.view(now).0.len(), MAX_KNOWN_PHONES);

    // The display's event stream, the way the route serves it.
    let hub = Arc::new(Hub::new());
    let auth = Arc::new(crate::web::auth::RemoteAuth::following(store.party_count()));
    let guard = StreamGuard::new(
        &auth,
        &store,
        Some(&wall),
        RemoteRole::Room,
        store.parties(),
    );
    let streaming = {
        let hub = Arc::clone(&hub);
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let _ = run_stream_guarded(
                &mut out,
                &hub,
                RemoteRole::Room,
                0,
                Duration::from_secs(1),
                "wall",
                None,
                Some(&guard),
            );
        })
    };
    let start = Instant::now();
    while store
        .view(real_now())
        .0
        .iter()
        .find(|p| p.id == wall.id)
        .is_some_and(|p| p.last_seen_unix < now)
    {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "an open stream never counted as the display being heard from"
        );
        std::thread::sleep(Duration::from_millis(10));
    }

    // The owner presses Allow with every place taken and no guest: a phone that is really gone
    // makes room, not the display whose stream is open.
    let owner = owner_allows(&store, real_now());
    let phones = store.view(real_now()).0;
    assert!(phones.iter().any(|p| p.id == owner.id));
    assert!(
        phones.iter().any(|p| p.id == wall.id),
        "the wall's display was removed"
    );
    assert!(
        !phones.iter().any(|p| p.id == gone[0]),
        "the quietest gone phone stays"
    );
    assert!(!store.is_revoked(&wall.id));
    hub.close();
    streaming.join().unwrap();
}

#[test]
fn the_owners_remove_returns_while_the_file_is_held_and_the_file_has_it_after() {
    let dir = tempfile::tempdir().unwrap();
    let store = Arc::new(PhoneStore::load_from_dir(dir.path()));
    let (phone, token) = let_in(&store, RemoteRole::Room, "Kitchen", 100);
    let path = phones_path_in(dir.path());
    assert!(std::fs::read_to_string(&path).unwrap().contains(&phone.id));

    // The disk is slow: whoever writes the file now waits on the writers' lock.
    let held = store.saver.hold();
    let (done, said) = mpsc::channel();
    let frame = {
        let store = Arc::clone(&store);
        let id = phone.id.clone();
        std::thread::spawn(move || {
            let removed = store.remove_phone_from_computer(&id);
            done.send(removed).unwrap();
        })
    };
    let removed = said
        .recv_timeout(Duration::from_secs(10))
        .expect("Remove at the computer waited on the held file");
    assert_eq!(removed.as_deref(), Some(phone.id.as_str()));
    frame.join().unwrap();
    // Gone at once: its token fails and its stream is told, though the file is not written.
    assert!(store.verify_token(&token, 101).is_none());
    assert!(store.wait_for_revocation(&phone.id, Duration::ZERO));
    assert!(std::fs::read_to_string(&path).unwrap().contains(&phone.id));
    drop(held);
    assert!(store.finish_writes(Duration::from_secs(10)));
    assert!(!std::fs::read_to_string(&path).unwrap().contains(&phone.id));
    assert!(store.take_save_trouble().is_none());
}

#[test]
fn quitting_right_after_a_remove_leaves_the_file_without_that_phone() {
    let dir = tempfile::tempdir().unwrap();
    let store = PhoneStore::load_from_dir(dir.path());
    let (kept, kept_token) = let_in(&store, RemoteRole::Room, "Kitchen", 100);
    let (gone, gone_token) = let_in(&store, RemoteRole::Guest, "Guest", 101);
    let (named, _) = let_in(&store, RemoteRole::Room, "Hall", 102);
    store
        .rename_phone_from_computer(&named.id, "Stairs")
        .unwrap();
    store.remove_phone_from_computer(&gone.id);
    // Closing lumap: the wait is bounded, and this one is done well within it.
    assert!(store.finish_writes(Duration::from_secs(10)));
    drop(store);
    let again = PhoneStore::load_from_dir(dir.path());
    assert!(again.verify_token(&gone_token, 103).is_none());
    assert_eq!(again.verify_token(&kept_token, 103).unwrap().id, kept.id);
    let names: Vec<String> = again.view(103).0.into_iter().map(|p| p.name).collect();
    assert_eq!(names, ["Kitchen", "Stairs"]);
}

#[test]
fn party_over_and_allow_at_the_computer_reach_the_file_too() {
    let dir = tempfile::tempdir().unwrap();
    let store = PhoneStore::load_from_dir(dir.path());
    let (guest, _) = let_in(&store, RemoteRole::Guest, "Guest", 100);
    assert_eq!(store.party_over_from_computer(101), vec![guest.id.clone()]);
    let owner = owner_allows(&store, 102);
    assert!(store.finish_writes(Duration::from_secs(10)));
    let disk = std::fs::read_to_string(phones_path_in(dir.path())).unwrap();
    assert!(!disk.contains(&guest.id) && disk.contains(&owner.id));
}

#[test]
fn a_failed_write_of_the_file_is_said() {
    let dir = tempfile::tempdir().unwrap();
    // A file where the folder should be: the store's folder can never be made.
    let blocker = dir.path().join("blocker");
    std::fs::write(&blocker, b"not a folder").unwrap();
    let store = PhoneStore::load_from_dir(&blocker.join("config"));
    let (phone, _) = let_in(&store, RemoteRole::Room, "Kitchen", 100);
    // A request's own write failed: said too.
    assert!(store.take_save_trouble().is_some());
    assert!(store.take_save_trouble().is_none(), "said once");
    store.remove_phone_from_computer(&phone.id);
    assert!(store.finish_writes(Duration::from_secs(10)));
    let trouble = store.take_save_trouble().expect("the failed write is said");
    assert!(
        trouble.contains("could not save its list of phones"),
        "{trouble}"
    );
    // The phone is gone all the same while lumap runs.
    assert!(store.is_revoked(&phone.id));
}

#[test]
fn a_guests_open_stream_ends_when_its_key_runs_out_with_nothing_else_happening() {
    let store = Arc::new(PhoneStore::new_in_memory());
    // A guest let in just over 12 hours ago, whose page is still open; nobody has asked the
    // store for anything since, so nothing has cleared it.
    let (guest, _) = let_in(
        &store,
        RemoteRole::Guest,
        "Guest",
        real_now() - GUEST_TTL_SECS - 5,
    );
    let hub = Arc::new(Hub::new());
    let auth = Arc::new(crate::web::auth::RemoteAuth::following(store.party_count()));
    let guard = StreamGuard::new(
        &auth,
        &store,
        Some(&guest),
        RemoteRole::Guest,
        store.parties(),
    );
    let (done, said) = mpsc::channel();
    let streaming = {
        let hub = Arc::clone(&hub);
        std::thread::spawn(move || {
            let mut out = Vec::new();
            let _ = run_stream_guarded(
                &mut out,
                &hub,
                RemoteRole::Guest,
                0,
                Duration::from_secs(1),
                "guest",
                None,
                Some(&guard),
            );
            done.send(String::from_utf8_lossy(&out).into_owned())
                .unwrap();
        })
    };
    let out = said.recv_timeout(Duration::from_secs(10));
    hub.close();
    streaming.join().unwrap();
    let out = out.expect("the stream of a guest whose key ran out went on");
    assert!(
        out.contains("event: bye") && out.contains("revoked"),
        "{out}"
    );
    // Not refreshed on the way: its last-seen time is where it was.
    let s = store.lock();
    let kept = s.phones.iter().find(|p| p.summary.id == guest.id).unwrap();
    assert_eq!(kept.summary.last_seen_unix, guest.last_seen_unix);
}
