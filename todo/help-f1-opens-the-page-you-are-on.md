---
id: help-f1-opens-the-page-you-are-on
title: F1 opens the guide page for what is on screen
status: open
priority: 3
area: docs
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/widgets.rs, docs/get-started/window.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** F1 opens the list of keys (`editor/shortcuts.rs`); the `?` in the top bar does something else. `docs/get-started/window.md` says F1 or `?` jump "straight to the matching guide page".

**What a person meets.** Somebody is stuck in Rig, presses F1 as in any program, and gets a table of keys.

**Done looks like.** F1 opens the page of the workspace that is open, or of the card the keyboard is in when it has one, from the manual beside the app when it is there and online when not. The list of keys keeps a key of its own. A kittest presses F1 in each workspace and reads which page was asked for (through a fake opener). In a live show F1 does what `keys-that-act-in-a-live-show` says: the key list, and no browser. If the owner of that to-do prefers F1 as the key list everywhere, change the guide's sentence and close this.

**UI/UX.** The list of keys and the *Help* menu say the same: "F1: the guide page for this". The `?` buttons have an accessible name that says where they lead ("Help: Rig"). No browser window may open over a projector. The phone does not change.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/get-started/window.md`, `docs/reference/shortcuts.md`, the card contextual-help-and-offline-docs.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
