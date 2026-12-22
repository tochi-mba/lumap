---
id: help-f1-opens-the-page-you-are-on
title: F1 opens the guide page for what is on screen, and the live keys during a show
status: open
priority: 3
area: docs
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/widgets.rs, docs/get-started/window.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** F1 opens the list of keys (`editor/shortcuts.rs`); the `?` after the workspace tabs opens the guide page of the workspace you are in. `docs/get-started/window.md`, "Built-in help", says the same: "Press `F1` or `?`, while you are not typing, for the list of keyboard shortcuts."

**What a person meets.** Somebody is stuck in Rig, presses F1 as in any program, and gets a table of keys.

**Done looks like.** Outside a show F1 opens the help for the page the person is on: the page of the open workspace, or of the card the keyboard is in when it has one, from the manual beside the app when it is there and online when not. The list of keys stays reachable from the *Help* menu. In a live show F1 shows the list of live keys on the laptop and never opens a browser or a guide page. A kittest presses F1 in each workspace and reads which page was asked for (through a fake opener); another presses it in a live show, finds the list of live keys, and finds that the fake opener was never asked.

**UI/UX.** The *Help* menu says "F1: the guide page for this"; in a live show the list's title says that these are the keys that work now. The `?` buttons have an accessible name that says where they lead ("Help: Rig"). Outside a show with a projector window open, the guide opens on the laptop's screen, never over the projector. The phone does not change.

**Owner decision.** none of D1 to D14 binds it. The lead decided on 2026-12-22: live keys in a show, the page's help outside one. The lead says a live-keys change that has not landed yet already makes F1 list only the live keys in a show: check whether it is on main before starting, and keep that half as it is. `keys-that-act-in-a-live-show` is its to-do.

## Docs & ADRs to update

- `docs/get-started/window.md`, `docs/reference/shortcuts.md`, the card contextual-help-and-offline-docs.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
