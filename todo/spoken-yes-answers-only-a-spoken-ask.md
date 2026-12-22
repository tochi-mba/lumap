---
id: spoken-yes-answers-only-a-spoken-ask
title: A spoken yes answers only an ask raised by voice or in lumap
status: open
priority: 2
area: companion
files: [crates/lumap-session/src/state/companion_rights.rs]
depends: []
added: 2026-12-21
---
Owner's decision. Today a spoken yes can answer any waiting companion question, including one raised by a guest phone or an outside AI. Decided (from D12: a program is not a person and cannot say yes for the owner, so it cannot borrow a yes heard in the room either): a spoken yes answers only a question the owner raised by voice or in lumap; one raised by a guest phone or an outside AI needs Yes pressed in lumap or on the owner's phone. Make may_say_yes say so. Split from companion-approve-route-attributed, whose route half is done.

Where it lives (checked 2026-12-22): the rule is `may_say_yes(asker)` in
crates/lumap-core/src/companion/rights.rs (it allows `CompanionAsker::Owner`, `Phone` and `Voice`).
It is asked in crates/lumap-session/src/state/companion_rights.rs (four places) and in
crates/lumap-session/src/state/copilot_card.rs. It looks only at who answers. It never looks at
who raised the question, so to narrow it the rule needs both: who raised the ask (`ask.asker` is
kept on the waiting ask) and who says yes.

The decision, for the owner, in plain words: "When a guest's phone or an outside AI asks for
something, may somebody in the room just say yes aloud, or must the owner tap?" The two answers:
(a) keep today's rule: any voice in the room can approve anything waiting; (b) a spoken yes only
answers what the owner asked by voice or in lumap, and everything else needs a tap in lumap or on
an owner's phone. (b) is the safer one: a guest cannot ask and then say yes themselves.

Done looks like: the owner's answer is written in docs/adr/0007-companion-rights-and-undo-tonight.md.
If (b): `may_say_yes` takes the raiser as well, and tests in
crates/lumap-session/src/state/companion_rights_tests.rs show a spoken yes approving an ask raised
by `Voice` and by `Owner`, and not approving one raised by `GuestPhone` or `OutsideAi`, each
through the real spoken-text road (the function that reads `says_yes(text)`), not by calling the
rule alone. If (a): one test that pins today's behaviour, and this to-do is deleted.

UI/UX: a yes that is heard and not allowed must not fall silent. The companion answers in the
room and on the card, in plain words with the next step: "I heard yes. This one needs a tap: open
lumap or your phone and press Allow." The waiting question stays where it is (the approval card in
lumap and on the owner's phone) and still times out as today. Nothing here may put a card on the
projector. Guide: docs/interactive/companion.md gets one sentence on who may say yes; CHANGELOG
line only if the behaviour changes.

Size: one change once the owner has answered. Until then nothing can be built: this is a decision,
not work.

## Docs & ADRs to update

- docs/adr/0007-companion-rights-and-undo-tonight.md, docs/developers/companion.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: decided by the lead as what follows from D12 (the safer answer; the owner can overturn it): a spoken yes answers only an ask raised by voice or in lumap. Title changed from 'Decide whether'.
