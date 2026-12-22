---
id: night-a-clock-put-back-while-off-keeps-the-room-asleep
title: A clock put back while lumap is off does not light a sleeping room in the night
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/night_kept.rs]
depends: [night-a-restart-does-not-wake-the-room]
added: 2026-12-22
---
Found 2026-12-22 by reading, not run. Editor::stay_asleep_after_restart (crates/lumap-session/src/state/night_kept.rs, line 355, 'until <= utc') forgets the kept 'asleep until' once it has passed. If the time zone or daylight saving puts the local clock back while the computer is off, and lumap starts after the kept moment while the local hour is still in the night, the room starts awake: somebody asleep sees the wall come up to the night's level (full, with Evening wind-down off) before their morning, and it goes dark again only after the still minutes. Example: asleep until 7:00, the clock goes back an hour while the computer is off, lumap starts at 6:20 by the new clock. Done looks like: such a room sleeps on to the local morning, a kept time from a night that really ended is still not believed (a_room_that_was_awake_starts_awake_and_an_old_night_is_not_believed stays as it is), and a test for each; it needs a rule for telling the two apart, for example by keeping the local morning's date beside the UTC time.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
