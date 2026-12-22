//! Who may press **Allow** for a waiting phone, over the real socket: a phone lumap remembers
//! with the Full remote, or the computer. A link's token, which any program can hold, lets in
//! nobody, itself least of all, however it is shown and however many programs work together.

use super::*;

/// A phone that opened an invitation and waits for **Allow**.
struct Waiting {
    id: String,
    secret: String,
}

/// Opens a new invitation for `role` as somebody who shows no key.
fn wait_to_join(server: &RemoteServer, role: RemoteRole) -> Waiting {
    let life = phones::InviteLifetime::TenMinutes;
    let invite = server.phones().create_invite(role, life, unix_secs());
    let body = json!({ "invite": invite.code }).to_string();
    let path = "/api/phones/invite/redeem";
    let (status, _, said) = http(local(server), "POST", path, "", &body);
    assert_eq!(status, 202, "{said}");
    let said: Value = serde_json::from_str(&said).unwrap();
    Waiting {
        id: said["pending_id"].as_str().unwrap().to_string(),
        secret: said["claim_secret"].as_str().unwrap().to_string(),
    }
}

/// Presses **Allow** for `phone` with `headers`: the status and what is said.
fn allow(server: &RemoteServer, query: &str, headers: &str, phone: &Waiting) -> (u16, String) {
    let body = json!({ "pending_id": phone.id }).to_string();
    let path = format!("/api/phones/allow{query}");
    let (status, _, said) = http(local(server), "POST", &path, headers, &body);
    (status, said)
}

/// The cookie header an answer set.
fn cookie_of(head: &str) -> String {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("Set-Cookie"))
        .map(|(_, value)| cookie_pair(value))
        .unwrap()
}

/// `phone` asks whether it was let in: its own cookie if it was.
fn let_in(server: &RemoteServer, phone: &Waiting) -> Option<String> {
    let body = json!({ "pending_id": phone.id, "claim_secret": phone.secret }).to_string();
    let path = "/api/phones/pending";
    let (status, head, said) = http(local(server), "POST", path, "", &body);
    assert_eq!(status, 200, "{said}");
    let said: Value = serde_json::from_str(&said).unwrap();
    (said["status"] == "approved").then(|| cookie_of(&head))
}

/// Types `pin` on a phone with no key: the cookie it is given.
fn pair(server: &RemoteServer, pin: &str) -> String {
    let body = json!({ "pin": pin }).to_string();
    let (status, head, said) = http(local(server), "POST", "/api/pair", "", &body);
    assert_eq!(status, 200, "{said}");
    cookie_of(&head)
}

/// A phone that typed a PIN made for `role` at the computer: its cookie.
fn known_phone(server: &RemoteServer, role: RemoteRole) -> String {
    let pin = server.phones().issue_role_pin(role, unix_secs()).pin;
    pair(server, &pin)
}

#[test]
fn a_program_with_the_full_links_token_lets_nobody_in_not_even_itself() {
    let server = RemoteServer::bind(0).unwrap();
    let token = server.token().to_string();
    // Two programs, each with the token and an invitation, try for themselves and each other.
    let one = wait_to_join(&server, RemoteRole::Full);
    let two = wait_to_join(&server, RemoteRole::Show);
    let ways = [
        (String::new(), bearer(&token)),
        (String::new(), format!("X-Lumap-Token: {token}\r\n")),
        (String::new(), format!("Cookie: lumap_session={token}\r\n")),
        (format!("?token={token}"), String::new()),
        // The PIN beside the QR code gives the same token, and makes no remembered phone.
        (String::new(), pair(&server, &server.pin())),
    ];
    for (query, headers) in &ways {
        for phone in [&one, &two] {
            let (status, said) = allow(&server, query, headers, phone);
            assert_eq!(status, 403, "{query} {headers}: {said}");
            assert!(said.contains("Press Allow in lumap"), "{said}");
        }
    }
    // What a waiting phone was given to ask with is no key.
    assert_eq!(allow(&server, "", &bearer(&one.secret), &one).0, 401);
    for phone in [&one, &two] {
        assert_eq!(let_in(&server, phone), None);
    }
    assert!(server.phones().list_phones(unix_secs()).is_empty());
    assert_eq!(server.phones().list_pending(unix_secs()).len(), 2);
}

#[test]
fn the_computer_or_a_known_full_phone_lets_a_phone_in() {
    let server = RemoteServer::bind(0).unwrap();
    // The chain starts at the computer: Allow there, or a PIN made there.
    let first = wait_to_join(&server, RemoteRole::Full);
    let now = unix_secs();
    let store = server.phones();
    store.approve_pending_from_computer(&first.id, now).unwrap();
    let by_allow = let_in(&server, &first).unwrap();
    let by_pin = known_phone(&server, RemoteRole::Full);
    // A Full phone lets one in, and that one the next.
    for mut key in [by_allow, by_pin] {
        for _ in 0..2 {
            let next = wait_to_join(&server, RemoteRole::Full);
            let (status, said) = allow(&server, "", &key, &next);
            assert_eq!(status, 200, "{said}");
            key = let_in(&server, &next).unwrap();
        }
    }
    // A known phone with less than Full lets in nobody.
    let waiting = wait_to_join(&server, RemoteRole::Show);
    for role in [RemoteRole::Show, RemoteRole::Room, RemoteRole::Guest] {
        let key = known_phone(&server, role);
        assert_eq!(allow(&server, "", &key, &waiting).0, 403, "{role:?}");
    }
    assert_eq!(let_in(&server, &waiting), None);
}

#[test]
fn a_phone_removed_while_its_request_was_on_its_way_lets_nobody_in() {
    let server = RemoteServer::bind(0).unwrap();
    let store = server.phones();
    let now = unix_secs();
    let _ = known_phone(&server, RemoteRole::Full);
    // Who it was when its request was let through the door.
    let caller = store.list_phones(now).remove(0);
    let waiting = wait_to_join(&server, RemoteRole::Full);
    assert!(store.remove_phone(&caller.id).is_some());
    let (status, _, said, _) = phones::handle_phones_http(
        &store,
        Some(&caller),
        Some(caller.role),
        "POST",
        "/api/phones/allow",
        &json!({ "pending_id": waiting.id }).to_string(),
        now,
        false,
    );
    assert_eq!(status, 403, "{said}");
    assert_eq!(let_in(&server, &waiting), None);
}

#[test]
fn only_a_known_full_phone_reads_the_two_digits_a_person_compares() {
    let server = RemoteServer::bind(0).unwrap();
    let waiting = wait_to_join(&server, RemoteRole::Full);
    let code = server.phones().list_pending(unix_secs())[0].code.clone();
    let read = |headers: &str| {
        let (status, _, said) = http(local(&server), "GET", "/api/phones", headers, "");
        assert_eq!(status, 200, "{said}");
        let said: Value = serde_json::from_str(&said).unwrap();
        said["pending"][0].clone()
    };
    let program = read(&bearer(server.token()));
    assert_eq!(program["pending_id"], waiting.id.as_str());
    assert_eq!(program["code"], "", "a program cannot copy them");
    let phone = read(&known_phone(&server, RemoteRole::Full));
    assert_eq!(phone["code"], code.as_str());
}
