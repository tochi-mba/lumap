---
id: release-without-the-drawn-test-rooms
title: The released app carries no drawn rooms that only tests use
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/lib.rs, crates/lumap-vision/src/scan_bench/room.rs, crates/lumap-session/src/room_stage.rs, crates/lumap-app/src/editor/wall_sim.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `lumap-vision/src/lib.rs` makes `testroom` and `scan_bench` public in every build. Their users are tests, examples and xtask, with one exception: the wall simulator (`editor/wall_sim.rs`) uses `testroom` to place its drawn person, so that part is real use. `room_stage.rs` in the session crate is public as well and used by tests and an example.

**What a person meets.** Nothing they see; the program is a little bigger and takes longer to build.

**Done looks like.** Test rooms, the scan bench and the room stage are behind a feature that only tests, examples and xtask turn on. What the wall simulator needs is a small module with a name of its own. Say the size of the release program before and after: if it does not change, the linker already drops them, and then keep only the clearer names. Test doubles such as `FakeOut` and `FakeEncoders`: check the same way.

**UI/UX.** No UI: nothing on screen, on the phone or on the wall changes.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- None expected; `CLAUDE.md` if the layout it describes changes.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
