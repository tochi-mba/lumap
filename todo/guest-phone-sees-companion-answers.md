---
id: guest-phone-sees-companion-answers
title: The companion's refusal goes back to the guest's phone that asked
status: open
priority: 3
area: remote
files: [crates/lumap-session/src/state/companion_rights.rs]
depends: []
added: 2026-12-20
---
The phone page is written (see docs/plans/untested/guest-phone-sees-companion-answers.md): a guest's
page has a box to ask the companion in, says a refusal under it and counts down a wait, and the
owner's phone has Yes and No and says what became of them.

**Left: the session must hand the refusal back.** `run_asked_command` in
crates/lumap-session/src/state/companion_rights.rs answers `Ok(true)` for `CompanionTell` and
`CompanionAnswer` even when the companion refused, so a guest's phone reads "Sent. Look at the wall
for the answer." For a guest (`asker.is_guest()`) return the refusal's sentence as `Err(why)`: the
`Verdict::Refused(why)` arm of `local_intent_allowed`, and the two "Only the owner..." answers of
`answer_companion_ask_in_words`. The wall and the status line stay as they are. `Tracked` then sends
it as the `done` event to the phone that asked and to no other, and the page already reads it.

**The box is off** (`GUEST_ASK_BOX` in crates/lumap-control/src/web/wire.rs) until that is done and
the lead has decided what a guest may ask for. A guest's link can already send these to
`/api/companion/tell` without the box, and today they run: one change in 20 seconds may take any
note off the wall (`RemoveMemoryPin`), end the owner's quiet or focus (`WakeUp`, `Focus`), turn the
scene's sound on, or say any words aloud (`SayLiteral`). A question ("what time is it", or anything
the companion does not know) has no limit at all and is answered aloud each time. A phone that joins
again by the same invitation is a new guest with a new 20 seconds. The words also go into the
companion's event feed as "The person says: ...", which an outside AI reads, and nothing there says
that a guest wrote them. Then turn the box on, and put its sentences back in
docs/interactive/phone-remote.md and CHANGELOG.md.

**Done looks like:** a test over the real socket opens two guests' streams, sends two asks within
20 s from one, and reads "Guests may ask for one change every 20 seconds (wait ...)" on that stream
and not on the other. A reviewer who did not write it reads it (what a phone may do). The buttons
are for a person: a program holding the link's token cannot approve an ask (decided, D12).

## Docs & ADRs to update

- The page that explains it (docs/rig/scan-details.md, docs/interactive/companion.md or docs/interactive/phone-remote.md); CHANGELOG.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D12 decided: Yes and No on the phone are for a person; a program with the token cannot approve.

Note (2026-12-22, phone-page-writer): Written 2026-12-22, not built or run: see docs/plans/untested/guest-phone-sees-companion-answers.md
