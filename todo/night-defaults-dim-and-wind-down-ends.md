---
id: night-defaults-dim-and-wind-down-ends
title: Night: a new room dims and sleeps by itself, wind-down ends, and there is one set of night hours
status: open
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the room that runs all week), read from the code, not run. Defaults never dim or sleep: schedule_enabled: false and sleep_after_minutes: 0 (lumap-core night.rs 72, 77), with the sleep time inside a closed header. Wind-down switched on by hand never ends: 'if self.enabled { return 1.0 }' (night.rs 165), so the room is still amber the next day and after restarts. Five separate 'nights' have their own hours (night mode, quiet hours, Focus, the dock, the companion). Focus has no end and re-arms at open (focus.rs 41, ambient_room.rs 442); companion 'go away' and hush are forgotten at restart (notify.rs 933). 'Keep the room running' is an HKCU Run key, so it needs a sign-in the note never mentions; an always-live room can never install an update (update/flow.rs 184). Bedside dock: Sunrise Wake only writes Last Light's setting, so it does nothing without a Last Light piece (state/bedside_dock.rs 182); Path Light says 'on the floor' but its surfaces are stored and never read (ambient_night.rs 352). Safety alert sources are a guess-the-app-name text box (ambient/focus.rs 131). docs/ambient/notifications.md 79-82 has a spliced paragraph; a pin's recurrence field is read by nothing. UI/UX: the first time a room is kept running, one question 'When do you sleep?' with 23:00 to 7:00 filled in sets every night feature at once, each still changeable; a hand-set wind-down ends at the morning; Focus asks 'for an hour / until morning / until I turn it off'; an always-on room installs updates in its sleep hours after asking once; safety sources are picked from the apps that have spoken. Split when taken. Done: a UI test answers the one question and sees all five follow it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
