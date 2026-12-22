//! HTTP endpoint routing helpers for `/api/phones/*`.

use super::invites::gains_nothing;
use super::{InviteOutcome, KnownPhoneSummary, PendingPollOutcome, PhoneStore};
use crate::web::roles::RemoteRole;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Debug, Deserialize, Default)]
#[serde(default)]
struct PhoneReqBody {
    invite: String,
    name: Option<String>,
    pending_id: String,
    claim_secret: String,
    id: String,
}

/// What a program, or a phone on a plain link, is told when it presses **Allow**.
const ONLY_A_PERSON_LETS_IN: &str = "A plain link cannot let a phone in. Press Allow in lumap on \
the computer, or on a phone lumap remembers with the Full remote.";

type HttpReply = (u16, &'static str, String, Option<String>);

fn jresp(status: u16, body: &Value, cookie: Option<String>) -> HttpReply {
    (status, "application/json", body.to_string(), cookie)
}

/// Handles Phone Remote `/api/phones/*` endpoints, returning `(status, mime, body, set_cookie)`.
#[allow(clippy::too_many_arguments)]
pub fn handle_phones_http(
    store: &PhoneStore,
    caller: Option<&KnownPhoneSummary>,
    role: Option<RemoteRole>,
    method: &str,
    path: &str,
    body: &str,
    now: u64,
    secure_cookie: bool,
) -> HttpReply {
    let Ok(req) = (if method == "POST" {
        serde_json::from_str::<PhoneReqBody>(body)
    } else {
        Ok(PhoneReqBody::default())
    }) else {
        return jresp(400, &json!({ "error": "expected JSON body" }), None);
    };
    let err = |s, msg: &str| jresp(s, &json!({ "error": msg }), None);
    match (method, path) {
        ("POST", "/api/phones/invite/redeem") => {
            let offered = store.invite_role(&req.invite, now);
            if let (Some(has), Some(offered)) = (role, offered) {
                if gains_nothing(has, caller.is_some(), offered) {
                    let said = json!({ "ok": true, "status": "already", "role": has.slug() });
                    return jresp(200, &said, None);
                }
            }
            match store.redeem_invite(&req.invite, req.name.as_deref(), now, secure_cookie) {
                Ok(InviteOutcome::Granted {
                    phone, set_cookie, ..
                }) => jresp(
                    200,
                    &json!({ "ok": true, "status": "granted", "role": phone.role.slug(), "phone": phone }),
                    Some(set_cookie),
                ),
                Ok(InviteOutcome::PendingApproval {
                    pending,
                    claim_secret,
                }) => jresp(
                    202,
                    &json!({ "ok": true, "status": "pending_approval", "role": pending.role.slug(), "pending_id": pending.pending_id, "code": pending.code, "proposed_name": pending.proposed_name, "claim_secret": claim_secret }),
                    None,
                ),
                Err(why) => err(401, why),
            }
        }
        ("POST", "/api/phones/pending") => {
            match store.poll_pending(&req.pending_id, &req.claim_secret, now, secure_cookie) {
                PendingPollOutcome::Waiting { pending } => jresp(
                    200,
                    &json!({ "ok": true, "status": "waiting", "code": pending.code, "pending_id": pending.pending_id }),
                    None,
                ),
                PendingPollOutcome::Approved {
                    phone, set_cookie, ..
                } => jresp(
                    200,
                    &json!({ "ok": true, "status": "approved", "role": phone.role.slug(), "phone": phone }),
                    Some(set_cookie),
                ),
                PendingPollOutcome::DeniedOrExpired => {
                    jresp(403, &json!({ "ok": false, "status": "denied" }), None)
                }
            }
        }
        ("GET", "/api/phones/me") => caller.map_or_else(
            || err(401, "authentication required"),
            |p| jresp(200, &json!({ "ok": true, "phone": p }), None),
        ),
        ("POST", "/api/phones/me") => caller.map_or_else(
            || err(401, "authentication required"),
            |p| match store.rename_phone(&p.id, req.name.as_deref().unwrap_or("")) {
                Ok(u) => jresp(200, &json!({ "ok": true, "phone": u }), None),
                Err(e) => err(400, e),
            },
        ),
        _ => handle_phones_admin(store, caller, role, method, path, &req, now),
    }
}

/// Whether `caller` may let a waiting phone in: only a phone lumap remembers, with the Full
/// remote. The first of those always comes from a person at the computer (**Allow** there, or a
/// PIN made there), and a link's token, which any program can hold, makes none. A phone that
/// waits has no key yet, so it is never the caller. One removed since its request began is not
/// remembered any more.
fn may_let_in(store: &PhoneStore, caller: Option<&KnownPhoneSummary>) -> bool {
    caller.is_some_and(|p| p.role == RemoteRole::Full && !store.is_revoked(&p.id))
}

fn handle_phones_admin(
    store: &PhoneStore,
    caller: Option<&KnownPhoneSummary>,
    role: Option<RemoteRole>,
    method: &str,
    path: &str,
    req: &PhoneReqBody,
    now: u64,
) -> HttpReply {
    if role != Some(RemoteRole::Full) {
        return jresp(403, &json!({ "error": "forbidden" }), None);
    }
    match (method, path) {
        ("GET", "/api/phones") => {
            let mut pending = store.list_pending(now);
            // The two digits are what a person compares before Allow. A program that could read
            // the real phone's would ask again until it had the same, and turn the real one away.
            if !may_let_in(store, caller) {
                for p in &mut pending {
                    p.code.clear();
                }
            }
            jresp(
                200,
                &json!({ "ok": true, "phones": store.list_phones(now), "pending": pending }),
                None,
            )
        }
        ("POST", "/api/phones/party-over") => jresp(
            200,
            &json!({ "ok": true, "revoked": store.party_over(now) }),
            None,
        ),
        ("POST", "/api/phones/allow") if !may_let_in(store, caller) => {
            jresp(403, &json!({ "error": ONLY_A_PERSON_LETS_IN }), None)
        }
        ("POST", "/api/phones/allow") => match store.approve_pending(&req.pending_id, now) {
            Ok(p) => jresp(200, &json!({ "ok": true, "phone": p }), None),
            Err(e) => jresp(404, &json!({ "error": e }), None),
        },
        ("POST", "/api/phones/deny") => {
            let ok = store.deny_pending(&req.pending_id);
            jresp(if ok { 200 } else { 404 }, &json!({ "ok": ok }), None)
        }
        ("POST", "/api/phones/remove") => {
            let r = store.remove_phone(&req.id);
            jresp(
                if r.is_some() { 200 } else { 404 },
                &json!({ "ok": r.is_some(), "revoked": r }),
                None,
            )
        }
        _ => jresp(404, &json!({ "error": "not found" }), None),
    }
}
