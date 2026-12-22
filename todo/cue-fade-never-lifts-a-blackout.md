---
id: cue-fade-never-lifts-a-blackout
title: Cues: a fade to a cue that turns Blackout on never ends a Blackout pressed meanwhile
status: open
priority: 1
area: app
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/cues/tests.rs, crates/lumap-session/src/state/music.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 in the second reading of cues-edit-fast-and-keep-hand-work, read from the code, not run. A cue may hold `/show/blackout` = true written by hand. `CueRunner::go` remembers the value at GO (false), `blend_value` holds a switch at its old value until half way, and `Editor::apply_fade` (state/music.rs) applies every value on every frame. So Blackout pressed (B, phone, OSC) in the first half of that fade is written back to false on the next frame and the wall lights up again until half way. The fault is older than that change, but saving the look into such a cue used to drop the address and now keeps it, so more shows can have it.

The same way a kept `/show/master` writes over a hand on the Master fader for as long as the fade runs: `cancel_master_fade` stops only the timed Master fade, not a cue's.

Done looks like: a fade never sends Blackout off while it is on its way to on (send nothing until half way), a Blackout pressed at any time during any fade holds, and a hand on Master during a fade wins for the rest of that fade. A session test GOes to a cue with `/show/blackout` = true and a 4 s fade, presses Blackout at 1 s through `toggle_blackout` live, ticks to 1.1 s and finds the wall still black; another does the same with Master pulled to 0. NOT written-first: Blackout and light, so build, test and have it reviewed.

UI/UX: none on the screen; the wall stays as the person left it.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md`.
- CHANGELOG.md, and `docs/reference/whats-new/0-16.md` under 'New in 0.16.1'.
- UI copy, glossary & validation: none expected.
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
