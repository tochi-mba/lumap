---
id: widget-the-next-train
title: New widget: The next train, it reaches the platform when your appointment starts
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/agenda.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: A small lit train runs along your real shelf and pulls into the platform at the far end
exactly when your next appointment starts.

The moment: You look up from a conversation, see it nearly at the platform, and know you have ten
minutes without reading anything.

How it works: The shelf is the next two hours. The train's place on it is the time left, so half
way along is an hour. At the platform there is a lamp and the time of the event. It stands there
with its doors lit while the event lasts, then leaves into a dark tunnel mouth at the door frame
and the next one comes out. Five minutes before, the signal changes. Second thing: it has one
coach for each thing left today, so the last train of the day has a single coach. After that the
line is dark but for one signal lamp. Music makes the lamps sway a little. No people needed. No
scan: the line is the surface's bottom edge.

What a guest sees: A toy train that stops at your plant.

Where the information comes from: A calendar file (`.ics`) on this computer or typed `14:30-15:00
Dentist` lines, as the *Day agenda* reads now. Not fetched: Google or Outlook online, since their
private calendar links are as good as a password.

Private: By default only the time is shown. *Show titles* is a choice. Places, notes and the
people invited are never shown.

Missing or stale: An exported file is a snapshot. Once it is over a week old the coaches run with
their lights off and the platform says TIMETABLE OF 3 DEC. No file and no lines: an empty platform
with NO TIMETABLE.

Settings: *Shelf shows* 1 to 6 hours, default 2; *Show titles*, default off; *Platform end* left
or right, default right; *Whistle*, default off.

Built from: `events_for_day` and `now_and_next` in `crates/lumap-sources/src/widget/agenda.rs`,
`widget/files.rs` (it already reads a file's modified time), `Rail::at` in
`room_fields/anchors.rs`.

Hard part: At this size detail dies. The train is a row of bright windows, 50 projector pixels
tall, with a dark body: windows and wheels only.

Done when: With an event in 60 minutes and a two-hour shelf the engine is at 50 % of the rail to
within 2 %; overlapping events do not make two trains; a file dated eight days ago renders the
dark coaches.

Size: medium. Wow: 4

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-next-train.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
