---
id: screens-a-sent-show-asks-before-showing-a-window
title: *Show it* in a show somebody sent asks which window, and never shows one by itself
status: open
priority: 2
area: security
files: [crates/lumap-session/src/state/screens.rs, crates/lumap-app/src/editor/panels/steps/screens_picker.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `show_screen_source` in `state/screens.rs`, behind *Show it* beside a surface's content (`steps/screens_picker.rs`), puts a window on the wall at once when exactly one window of the program named in the show is open. It does not ask whether the show was made on this computer. `docs/design/screens.md` promises that for a sent show "lumap does not look for its windows, and you choose each one".

**What a person meets.** Somebody opens a friend's show, presses *Show it* to see what it is, and their own mail or chat is on the wall in front of everybody, because the file named that program.

**Done looks like.** For a screen this computer has not shared from this show before, *Show it* opens the picker and shares nothing until a window is chosen. A kittest opens a show with a screen source from elsewhere, with one matching window in the fake catalogue, presses *Show it* and finds the picker open and no picture shared; the same for a show from this computer still shows it at once.

**UI/UX.** The picker opens with that program's windows and the line "This show came from somewhere else. Choose what to share." Buttons keep their names. The wall shows nothing of any window, not even a preview, until the choice is made. The phone cannot make this choice. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14; the guide's own promise decides it.

## Docs & ADRs to update

- `docs/design/screens.md` (its promise becomes true).
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
