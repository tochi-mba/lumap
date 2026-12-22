---
id: automations-the-dead-wifi-card-goes
title: The ready-made Wi-Fi idea, which always says it needs something, is gone
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/rules/suggest.rs, crates/lumap-core/src/rules/suggest_cards.rs, crates/lumap-core/src/rules/presets.rs, crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `RoomCapabilities::from_project` in `rules/suggest.rs` sets `has_wifi` to false, and `room_capabilities` in `state/rules.rs`, which raises the others, never raises it. So the idea "When Wi-Fi drops, ..." (`wifi_lost_card` in `rules/suggest_cards.rs`) is never ready. It is listed among the further ideas with what it lacks. The trigger *Wi-Fi lost* itself is separate: a rule made by hand has it, and `state/rules_watch.rs` listens for it.

**What a person meets.** An idea that says "Needs Wi-Fi status" on every computer, also one with Wi-Fi, and nothing they can do about it.

**Done looks like.** Remove now. No to-do asks for it back, so nothing replaces it. `wifi_lost_card`, the ready-made sentence that needs `PresetNeed::Wifi`, that need and `has_wifi` go. The trigger *Wi-Fi lost* stays. A kittest opens **Automations** with its further ideas and finds nothing with "When Wi-Fi drops" or "Needs Wi-Fi status" in the accessibility tree; a rule made by hand with *Wi-Fi lost* still fires in its session test. A saved show that has such a rule keeps it.

**UI/UX.** The idea is gone, the others close up in the same order, and nothing else moves. The guide lists the trigger, which stays, and does not name the idea. The phone and the wall do not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: a control that does nothing is a lie on screen, so it goes now.

## Docs & ADRs to update

- `docs/ambient/automations.md` only if it names the idea; the card room-runs-for-a-week.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, w4/automations-the-dead-wifi-card-goes): Written 2026-12-22, not built or run: see docs/plans/untested/automations-the-dead-wifi-card-goes.md
