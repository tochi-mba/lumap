---
id: app-big-moment-is-in-the-command-list
title: The big moment can be found and fired from Ctrl+K
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-session/src/state/big_moment.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The big moment has a key (E) and the button *Big moment now* (`steps/room/moment.rs`). `command_palette.rs` has no entry for it.

**What a person meets.** Somebody types "big" or "moment" in Ctrl+K and gets nothing, so they think it is not there.

**Done looks like.** An entry *Big moment now* does what the button does, with the same refusal when it may not fire. A kittest opens Ctrl+K, types "moment", presses Enter and sees the moment running.

**UI/UX.** The entry shows its key (E). When it cannot fire it is listed with the reason, not greyed in silence. Opening the list in a live show follows whatever `keys-that-act-in-a-live-show` decides. The phone does not change. The list is never on the projector.

**Owner decision.** D7: a big moment stays under the three-flashes limit however it is fired.

## Docs & ADRs to update

- `docs/reference/shortcuts.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a6ae8743b76a97c22): Written 2026-12-22, not built or run: see docs/plans/untested/app-big-moment-is-in-the-command-list.md
