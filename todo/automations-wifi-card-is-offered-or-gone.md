---
id: automations-wifi-card-is-offered-or-gone
title: The ready-made Wi-Fi automation is offered where it can work, or it goes
status: open
priority: 3
area: ambient
files: [crates/lumap-core/src/rules/suggest.rs, crates/lumap-session/src/state/rules.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `RoomCapabilities::from_project` in `rules/suggest.rs` sets `has_wifi` to false, and `room_capabilities` in `state/rules.rs`, which raises the others, never raises it. So the ready-made card that needs Wi-Fi is never offered.

**What a person meets.** They never see it. Its try-out sheet (room-runs-for-a-week) sends people looking for it.

**Done looks like.** Decide first: wire it or remove it, and say which in the change. Removed means the control, its hover, its sentence in the guide and its entry in `docs/terms.json` go, and an old file that still holds the value opens with no error and no warning. Never leave it greyed with no reason. Check first that the trigger itself works on Windows. Wired: `has_wifi` is true when lumap can read the network, and a test with a fake network sees the card, keeps it, and sees the rule fire when Wi-Fi is lost for a minute (`RuleTrigger::WifiLost`).

**UI/UX.** The card says in plain words what happens and when. It names the network only on this computer: never in the show file, on the phone or on the wall. Where it cannot work it is not shown.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/ambient/automations.md`, the card room-runs-for-a-week.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
