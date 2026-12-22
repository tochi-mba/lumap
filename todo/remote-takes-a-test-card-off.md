---
id: remote-takes-a-test-card-off
title: The phone can take a test card or a tool off the wall
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/tool_stage.rs, crates/lumap-session/src/state/wall_says.rs, crates/lumap-control/assets/remote.js]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The computer has *Take it off* beside the line about the wall (`wall_says.rs`, `WallFix::TakeOffTool`; the tools are in `tool_stage.rs`). Nothing in `crates/lumap-control/src/web` or in the phone's page knows that a tool is up.

**What a person meets.** Somebody stands at the wall with the phone, a grid over the picture, and has to walk back to the computer to get rid of it.

**Done looks like.** While a test card or tool is on the wall, the phone says which one and where and offers the button. A test in `tests/remote/` shows the card from the state and presses it; a Rust test sends the same request through the remote's route and sees the tool gone and the show's picture back. A guest or player link does not get the button and is refused if it asks.

**UI/UX.** Words as on the computer: "On the wall: Grid, on projector left." and *Take it off*, a button with that accessible name, at least 44 px tall. After it: "Taken off." It is no undo step. In a live show the tools are taken down already, so the line is not there. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/interactive/phone-remote.md`, `docs/rig/test-patterns.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
