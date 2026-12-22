---
id: companion-yes-needs-the-owner
title: Only the owner may say yes to the companion: a guest's phone may not
status: open
priority: 2
area: security
files: [crates/lumap-core/src/companion/rights.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-session/src/state/companion_rights.rs, crates/lumap-session/src/state/keyboard_companion_tests.rs, crates/lumap-control/assets/remote-companion.js]
depends: []
added: 2026-12-22
---
**Decided by the lead, 2026-12-22:** when the companion asks before it does something, only the owner may say yes: the person at the computer, or a phone that joined with the Full link. A guest's phone, one that joined with the Room link, may not.

**What is true today** (read in the code, nothing run): any phone lumap remembers may say yes, whichever link it joined with. The owner opens a Room invitation for friends, a friend's phone joins with it, and that phone can press **Yes, do it**, or type or paste "yes", for something the companion asked the owner. A program that has the code of an open Room invitation can join the same way and do it too. A phone that joined with the Guest link, and a link's token with no remembered phone, are refused already.

**Where it lives:**
- `RemoteRole::companion_asker_for` in crates/lumap-control/src/web/roles.rs makes a remembered phone a `CompanionAsker::Phone` for Full and Room alike, so the difference is lost there.
- `may_say_yes` in crates/lumap-core/src/companion/rights.rs lets every `Phone` say yes. The Co-Pilot's card uses it too, but its route takes only the Full link, so a Room phone cannot answer that card today.
- `approve_companion_ask_for` in crates/lumap-session/src/state/companion_rights.rs is where a yes takes effect. The refusal for typed words is in crates/lumap-control/src/web/trackpad_keyboard.rs (`is_a_yes_it_may_not_say`, `ERR_YES_FROM_A_LINK`).
- The page shows the two buttons to every phone lumap knows by name: crates/lumap-control/assets/remote-companion.js.
- The test `a_phone_that_joined_may_still_type_or_paste_a_yes` in crates/lumap-session/src/state/keyboard_companion_tests.rs joins with a Room invitation and expects the yes to count: it must join with a Full one, and a Room one must be refused.

A Room phone may go on asking the companion for things. Only its yes stops counting; whether its no still counts is for whoever builds this to say in the guide. What a yes said aloud may answer is spoken-yes-answers-only-a-spoken-ask, which changes the same rule: build them together or one after the other.

**Done looks like:** a friend's phone that joined with a Room invitation sees the companion's question without a Yes button, with a plain line saying that only the owner can answer it. A yes it sends all the same, by button, typed or pasted, is refused in those words and the question goes on waiting. A phone that joined with the Full link, and the person at the computer, say yes as before. Tests prove each of these over the real socket, and a page test proves what the Room phone is shown. Someone who did not write it reads it.

## Docs & ADRs to update

- docs/interactive/phone-remote.md (who may say yes, in three places), docs/developers/companion.md ("Who a request is from"), docs/adr/0007-companion-rights-and-undo-tonight.md, CHANGELOG.md.

Note (2026-12-22, worktree-agent-a178f3c9f1e2b2ddc): Written 2026-12-22, not built or run: see docs/plans/untested/companion-yes-needs-the-owner.md
