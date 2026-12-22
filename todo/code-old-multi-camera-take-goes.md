---
id: code-old-multi-camera-take-goes
title: The old way of recording several cameras is gone or in use
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/multicam.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `record_multi_angle_take` in `recorder/multicam.rs` is called by tests only.

**What a person meets.** Nothing: no button leads there.

**Done looks like.** Look at what replaced it. If nothing did and a to-do wants several angles in a film, say so on that to-do and keep the code for it; if not, it goes with its tests. `cargo xtask ci` passes and the coverage floor holds.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** D2 if it is kept: a recording starts only from a person.

## Docs & ADRs to update

- None expected.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
