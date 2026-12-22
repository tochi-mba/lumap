//! What an invitation means for a phone lumap already lets in: it never takes a right away, and
//! a phone that opens its own link twice is not remembered twice.

use super::{ct_eq, invite_open, PhoneStore};
use crate::web::roles::RemoteRole;

/// What a phone is told for a code that lets nobody in (any more). It does not say which: a
/// code that never was and one that was closed answer alike.
pub const INVITE_ENDED: &str =
    "This invitation has ended: its time was up, or it was closed. Ask the owner for a new link.";

impl PhoneStore {
    /// The role the open invitation `code` gives, `None` when it lets nobody in.
    pub(super) fn invite_role(&self, code: &str, now: u64) -> Option<RemoteRole> {
        let code = code.trim();
        self.lock()
            .invites
            .iter()
            .find(|e| invite_open(e, now) && ct_eq(code.as_bytes(), e.invite.code.as_bytes()))
            .map(|e| e.invite.role)
    }
}

/// Whether a phone let in as `has` gains nothing from an invitation for `offered`.
/// `remembered` is whether lumap knows it by name; a phone in by a QR code's link does gain
/// that from an invitation for its own role.
pub(super) fn gains_nothing(has: RemoteRole, remembered: bool, offered: RemoteRole) -> bool {
    if has == offered {
        return remembered;
    }
    has == RemoteRole::Full || (offered.ends_at_party() && !has.ends_at_party())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::web::phones::{handle_phones_http, InviteLifetime, KnownPhoneSummary};
    use serde_json::Value;

    /// A phone opening the link `code`, as `caller` when lumap already lets it in.
    fn open(
        store: &PhoneStore,
        caller: Option<&KnownPhoneSummary>,
        role: Option<RemoteRole>,
        code: &str,
        now: u64,
    ) -> (u16, Value, bool) {
        let body = serde_json::json!({ "invite": code }).to_string();
        let (status, _, said, cookie) = handle_phones_http(
            store,
            caller,
            role,
            "POST",
            "/api/phones/invite/redeem",
            &body,
            now,
            false,
        );
        (
            status,
            serde_json::from_str(&said).unwrap(),
            cookie.is_some(),
        )
    }

    #[test]
    fn an_invitation_gives_only_its_own_role_and_says_when_it_has_ended() {
        let store = PhoneStore::new_in_memory();
        for role in [RemoteRole::Room, RemoteRole::Guest, RemoteRole::Game] {
            let link = store.create_invite(role, InviteLifetime::TenMinutes, 10);
            let (status, said, cookie) = open(&store, None, None, &link.code, 11);
            assert_eq!((status, cookie), (200, true), "{role:?}");
            assert_eq!(said["role"], role.slug());
            assert!(
                !said.to_string().contains(&link.code),
                "the code is not said back"
            );

            assert!(store.close_invite(&link.id));
            let (status, said, cookie) = open(&store, None, None, &link.code, 12);
            assert_eq!((status, cookie), (401, false));
            assert_eq!(said["error"], INVITE_ENDED);
        }
        let late = store.create_invite(RemoteRole::Guest, InviteLifetime::TenMinutes, 20);
        assert_eq!(open(&store, None, None, &late.code, 620).0, 401, "too late");
        let (_, never, _) = open(&store, None, None, "0123456789abcdef", 21);
        assert_eq!(never["error"], INVITE_ENDED, "and it says no more");

        // Full and Show wait for Allow: no cookie until then.
        let full = store.create_invite(RemoteRole::Full, InviteLifetime::TenMinutes, 30);
        let (status, said, cookie) = open(&store, None, None, &full.code, 31);
        assert_eq!((status, cookie), (202, false));
        assert_eq!(said["code"].as_str().unwrap().len(), 2);
    }

    #[test]
    fn a_phone_already_in_loses_nothing_and_is_not_remembered_twice() {
        let store = PhoneStore::new_in_memory();
        let guest = store.create_invite(RemoteRole::Guest, InviteLifetime::UntilClosed, 10);
        assert_eq!(open(&store, None, None, &guest.code, 11).0, 200);
        let phone = store.list_phones(12)[0].clone();

        // The same guest taps the link in the chat again.
        let again = open(
            &store,
            Some(&phone),
            Some(RemoteRole::Guest),
            &guest.code,
            12,
        );
        assert_eq!((again.0, again.2), (200, false));
        assert_eq!(again.1["status"], "already");
        assert_eq!(store.list_phones(13).len(), 1);

        // The owner tries the guests' link on their own phone, and stays the owner.
        for has in [RemoteRole::Full, RemoteRole::Show, RemoteRole::Room] {
            let tried = open(&store, None, Some(has), &guest.code, 14);
            assert_eq!(tried.1["status"], "already", "{has:?}");
            assert_eq!(tried.1["role"], has.slug());
            assert!(!tried.2, "{has:?}: its cookie is left alone");
        }

        // A guest given the room's link gets the room, and a QR guest gets a name.
        let room = store.create_invite(RemoteRole::Room, InviteLifetime::UntilClosed, 15);
        let up = open(
            &store,
            Some(&phone),
            Some(RemoteRole::Guest),
            &room.code,
            16,
        );
        assert_eq!((up.0, up.2), (200, true));
        assert_eq!(up.1["role"], "room");
        let named = open(&store, None, Some(RemoteRole::Guest), &guest.code, 17);
        assert_eq!(
            (named.1["status"].as_str(), named.2),
            (Some("granted"), true)
        );
    }
}
