//! Who a phone-remote request is from: presented tokens, role and remembered-phone resolution,
//! party stamping, index cookie downgrade protection, notify-only token header matching, and
//! event-stream guards.

use super::auth::{self, RemoteAuth};
use super::phones::{KnownPhoneSummary, PhoneStore};
use super::roles::RemoteRole;
use std::sync::Arc;

/// The MCP endpoint's path.
const MCP_PATH: &str = "/api/companion/mcp";

fn token_from_header<'a>(name: &str, value: &'a str) -> Vec<&'a str> {
    if name.eq_ignore_ascii_case("Authorization") {
        value
            .get(..7)
            .filter(|scheme| scheme.eq_ignore_ascii_case("bearer "))
            .map(|_| vec![&value[7..]])
            .unwrap_or_default()
    } else if name.eq_ignore_ascii_case("X-Lumap-Token") {
        vec![value]
    } else if name.eq_ignore_ascii_case("Cookie") {
        value
            .split(';')
            .filter_map(|part| part.trim().split_once('='))
            .filter(|(k, _)| k.trim() == "lumap_session")
            .map(|(_, v)| v)
            .collect()
    } else {
        Vec::new()
    }
}

/// True when `?token=` query-string tokens are permitted (browser QR entry `GET /` only).
fn query_token_allowed(method: &str, path: &str) -> bool {
    method.eq_ignore_ascii_case("GET") && matches!(path, "/" | "/index.html")
}

/// Every token a request presents: `?token=` only on `GET /`, then the auth headers/cookies.
pub(super) fn presented_tokens<'a>(
    headers: &'a [(String, String)],
    method: &str,
    url: &'a str,
) -> impl Iterator<Item = &'a str> {
    let path = url.split_once('?').map_or(url, |(p, _)| p);
    let query = query_token_allowed(method, path)
        .then(|| auth::query_value(url, "token"))
        .flatten();
    query
        .into_iter()
        .chain(headers.iter().flat_map(|(k, v)| token_from_header(k, v)))
}

/// Resolves caller role and optional remembered phone identity from query/headers/cookies.
///
/// An MCP key ([`RemoteAuth::mcp_token`]) proves no role, except on the MCP endpoint, where it
/// lets the request in as a guest: [`super::mcp_route::dispatch_companion_mcp`] reads the key's
/// profile again and a guest may read no page and run nothing else on that path.
///
/// The server itself calls [`resolve_caller_at`]; this is the same without the party count.
#[cfg(test)]
#[must_use]
pub(super) fn resolve_caller(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    url: &str,
    now: u64,
) -> (Option<RemoteRole>, Option<KnownPhoneSummary>) {
    let (role, phone, _) = resolve_caller_at(auth, phones, headers, "GET", url, now);
    (role, phone)
}

/// Resolves the caller like `resolve_caller`, with the count of **Party's over** read before any token was checked.
/// A stream guarded from that count ends at a **Party's over** that comes while the request is
/// still on its way to its stream: one counted after the check would miss it, and a guest
/// whose token was just made dead would keep streaming.
#[must_use]
pub(super) fn resolve_caller_at(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    method: &str,
    url: &str,
    now: u64,
) -> (Option<RemoteRole>, Option<KnownPhoneSummary>, u64) {
    let party_at = phones.parties();
    for tok in presented_tokens(headers, method, url) {
        if let Some(phone) = phones.verify_token(tok, now) {
            return (Some(phone.role), Some(phone), party_at);
        }
        if let Some(role) = auth.role_of_token(tok) {
            return (Some(role), None, party_at);
        }
    }
    let path = url.split_once('?').map_or(url, |(p, _)| p);
    if path == MCP_PATH && mcp_key_profile(auth, headers, method, url).is_some() {
        return (Some(RemoteRole::Guest), None, party_at);
    }
    (None, None, party_at)
}

/// The profile of the first MCP key a request presents, if it presents one.
pub(super) fn mcp_key_profile(
    auth: &RemoteAuth,
    headers: &[(String, String)],
    method: &str,
    url: &str,
) -> Option<crate::mcp_tools::McpProfile> {
    presented_tokens(headers, method, url).find_map(|tok| auth.mcp_profile_of_token(tok))
}

/// The **Party's over** count a guest's request belongs to: the count the page says it
/// was given, but never newer than `party_at`, the count read before the request's link was
/// checked ([`resolve_caller_at`]). A link is good for one party only, so a page that says no
/// count (one loaded before lumap sent it) is of the party its link was checked under: a phone
/// sent home is refused at the door, and one checked just before the **Party's over** is
/// stamped with the old count and dropped by the session.
#[must_use]
pub(super) fn party_of(said: Option<u64>, party_at: u64) -> u64 {
    said.map_or(party_at, |p| p.min(party_at))
}

/// The **Party's over** count a request's JSON `body` says its page was given, if it says one.
pub(super) fn said_party(body: &str) -> Option<u64> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v.get("party").and_then(serde_json::Value::as_u64))
}

/// `command`, sent with `role`'s token, stamped with the party it belongs to ([`party_of`])
/// in a [`super::RemoteCommand::OfParty`] when `role` is a party's link (a guest's or a
/// player's, [`RemoteRole::ends_at_party`]); the owner's links are never stale, so theirs
/// is passed on as it is.
pub(super) fn stamped(
    role: RemoteRole,
    said: Option<u64>,
    party_at: u64,
    command: super::RemoteCommand,
) -> super::RemoteCommand {
    if role.ends_at_party() {
        super::RemoteCommand::OfParty {
            party: party_of(said, party_at),
            command: Box::new(command),
        }
    } else {
        command
    }
}

/// Stamps every command a request sent with `role`'s token asks for with the party it belongs
/// to ([`stamped`]): the one place a request's commands are stamped before they are queued, so
/// every kind a guest's link may send (a join, a move, a sketch stroke, a vote or cheer, the
/// lamp's colour) is dropped alike when it comes from a party that has ended.
pub(super) fn stamp_party(
    commands: &mut Vec<super::RemoteCommand>,
    role: RemoteRole,
    body: &str,
    party_at: u64,
) {
    if !role.ends_at_party() {
        return;
    }
    let said = said_party(body);
    *commands = std::mem::take(commands)
        .into_iter()
        .map(|c| stamped(role, said, party_at, c))
        .collect();
}

/// Resolves the caller strictly from the `Cookie` header (ignoring `?token=` query params) so
/// `GET /?token=<guest>` never overwrites a higher-role or paired phone's 180-day cookie.
pub(super) fn cookie_for_index_request(
    auth: &RemoteAuth,
    phones: &PhoneStore,
    headers: &[(String, String)],
    url: &str,
    now: u64,
    secure_cookie: bool,
) -> (Option<String>, Option<RemoteRole>) {
    let Some(offered) = auth.query_role(url) else {
        return (None, None);
    };
    let cookie_only: Vec<(String, String)> = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("Cookie"))
        .cloned()
        .collect();
    if !cookie_only.is_empty() {
        let (has_role, has_phone, _) =
            resolve_caller_at(auth, phones, &cookie_only, "GET", "/", now);
        if let Some(current) = has_role {
            let current_rank = auth::role_rank(current);
            let offered_rank = auth::role_rank(offered);
            // Keep any higher role, and never replace a paired phone's 180-day cookie with a
            // same-role unremembered QR link.
            if offered_rank < current_rank {
                return (None, Some(current));
            }
            if offered == current || (has_phone.is_some() && offered_rank == current_rank) {
                return (None, None);
            }
        }
    }
    (
        Some(auth.session_cookie_for_tls(offered, secure_cookie)),
        None,
    )
}

/// True when the request is `POST /api/notify` presenting the dedicated notify-only token header.
pub(super) fn is_notify_only_authorized(
    auth: &RemoteAuth,
    headers: &[(String, String)],
    method: &str,
    path: &str,
) -> bool {
    method == "POST" && path == "/api/notify" && auth.matches_notify_header(headers)
}

/// What ends an event stream: its remembered `phone` removed, a **Party's over** after the
/// `party_at`th for a guest or game link, or its role's link ended via **End this link**.
#[must_use]
pub(super) fn stream_phone_guard(
    auth: &Arc<RemoteAuth>,
    phones: &Arc<PhoneStore>,
    phone: Option<&KnownPhoneSummary>,
    role: RemoteRole,
    party_at: u64,
) -> super::stream::StreamGuard {
    super::stream::StreamGuard::new(auth, phones, phone, role, party_at)
}
