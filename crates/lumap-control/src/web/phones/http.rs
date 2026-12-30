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

fn handle_phones_admin(
    store: &PhoneStore,
    caller: Option<&KnownPhoneSummary>,
    role: Option<RemoteRole>,
    method: &str,
    path: &str,
    req: &PhoneReqBody,
    now: u64,
) -> HttpReply {
    if role != Some(RemoteRole::Full) || caller.is_none() {
        return jresp(403, &json!({ "error": "forbidden" }), None);
    }
    match (method, path) {
        ("GET", "/api/phones") => jresp(
            200,
            &json!({ "ok": true, "phones": store.list_phones(now), "pending": store.list_pending(now) }),
            None,
        ),
        ("POST", "/api/phones/party-over") => jresp(
            200,
            &json!({ "ok": true, "revoked": store.party_over(now) }),
            None,
        ),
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::web::phones::InviteLifetime;

    #[test]
    fn unpaired_full_token_cannot_call_phones_admin_endpoints() {
        let store = PhoneStore::new_in_memory();
        let inv = store.create_invite(RemoteRole::Full, InviteLifetime::TenMinutes, 100);
        let InviteOutcome::PendingApproval { pending, .. } = store
            .redeem_invite(&inv.code, Some("Owner"), 101, false)
            .unwrap()
        else {
            panic!("expected PendingApproval");
        };
        let approve_body = json!({ "pending_id": pending.pending_id }).to_string();
        let remove_body = json!({ "id": "phone-1" }).to_string();

        for (method, path, body) in [
            ("GET", "/api/phones", ""),
            ("POST", "/api/phones/allow", approve_body.as_str()),
            ("POST", "/api/phones/deny", approve_body.as_str()),
            ("POST", "/api/phones/remove", remove_body.as_str()),
            ("POST", "/api/phones/party-over", "{}"),
        ] {
            let (status, _, _, cookie) = handle_phones_http(
                &store,
                None,
                Some(RemoteRole::Full),
                method,
                path,
                body,
                102,
                false,
            );
            assert_eq!(
                status, 403,
                "{method} {path} must reject unpaired Full token"
            );
            assert!(cookie.is_none());
        }

        // A paired/remembered Full phone is allowed to administer phones.
        let paired = store.approve_pending(&pending.pending_id, 103).unwrap();
        let (status, _, text, _) = handle_phones_http(
            &store,
            Some(&paired),
            Some(RemoteRole::Full),
            "GET",
            "/api/phones",
            "",
            104,
            false,
        );
        assert_eq!(status, 200, "{text}");
    }
}
