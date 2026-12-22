---
id: what-the-wall-gives-back
title: Measure how much red, green and blue every spot of the room gives back
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-vision/src/room_fields/mod.rs]
depends: []
added: 2026-12-15
---
Groundwork for Fade the Room, Try a Paint and colours that stay true on a coloured wall.
ScanData::photo and RoomFields::albedo_luma are a first version: brightness only, from one photo.

Do: take six more photos at the end of a scan (red, green, blue, white, half grey, black), all
with the same camera exposure or scaled to each other by a part of the picture the projector does
not light, and work out for every projector pixel how much of each colour comes back, with the
room's own light taken off. Save it beside the scan. Cameras and projectors mix colours, so the
three photos of one spot give a 3 x 3 mix and not three separate numbers. Spots that are too dark,
clipped or glossy are marked as unknown, never guessed.

Done when: on the synthetic room with coloured walls the result is within 5 % for matte surfaces,
unknown where it should be, and a saved scan without it still opens.

Where it lives (checked 2026-12-22): crates/lumap-session/src/scan/data.rs (`ScanData::photo`),
crates/lumap-vision/src/room_fields/mod.rs (`RoomFields::albedo_luma`), the scan's photo list in
crates/lumap-session/src/scan/session.rs and session_tick.rs, the saved scan in
crates/lumap-session/src/scan/store.rs, the time a scan says it takes in
crates/lumap-session/src/scan/how_long.rs. It feeds `light-try-a-paint` (which depends on this).
`scan-shot-list` is the open to-do that owns which photos a scan takes: the six photos here
should be asked for through it, not as a second list.

UI/UX: No new controls. A person notices only two things:
- The scan ends with six plain pictures (red, green, blue, white, half grey, black), a few
  seconds in all. Each is held still for at least a third of a second and they are never
  repeated, so it stays under 3 whole-picture changes a second; the white one is the scan's own
  white, not brighter. Count them in `how_long` so the time said stays true, and the progress
  line says in plain words "Measuring the colours of your room".
- Scans made before this still open and everything that worked still works; things that need the
  colours say what to do: "Scan again to measure your wall's colour."
Spots lumap could not measure (too dark, burnt out, shiny) are unknown, never guessed; whatever
uses the result must show them as "not measured", not as grey. Not during a live show (it is
part of a scan). Guide: one sentence in docs/rig/scan-details.md; CHANGELOG line.

Done looks like, added: a session test runs a synthetic scan to the end and finds the result
saved beside it and loaded again; an old saved scan (a literal fixture without it) opens.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-daylight.md` -- bright-room / direct-light scan behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-what-the-wall-gives-back.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C26: every scan stage adds photos of its own (six here or eight or nine greys) while scan-at-a-steady-beat wants the scan under half of today's time. Ask for these photos through the door of one-second-pass (at most 20 extra) or say here why not; scan-shot-list is where the one budget of photos and seconds per pass belongs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
