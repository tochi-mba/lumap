---
id: app-help-opens-docs
title: Help in the app: a Help menu, a help link on each workspace and hard card, opening the right docs page
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-sources/src/live_input/os.rs, installer/build.ps1, installer/lumap.iss, docs/get-started/window.md]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: nothing in the app leads to the docs. No string under `crates/` names the
website or the manual. The only links out are "Latest releases" and "What's new" in
`crates/lumap-app/src/editor/panels/settings.rs`. `?` and `F1` open the shortcut list
(`dialogs.rs`, "Keyboard shortcuts") and that is all the help there is. A user stuck on edge
blending has to leave the app, find the site, and find the page.
What the others do: in QLab, right-clicking a cue or an inspector control opens its manual
page; Resolume's quickstart ends by pointing at the in-app Help window; Blender has a Help
menu and an "Online Manual" entry on every control.

Changes:
1. A Help group in the top bar's menu (`ui.menu_button("Menu", ...)` in `shell.rs`):
   Documentation, Your first show, Keyboard shortcuts (the existing one), Troubleshooting,
   What's new, Report a problem. Labels unique, so the UI tests can click them.
2. One table in the code: help topic to docs page and heading (for example edge blending to
   the Rig page's anchor). A test reads `docs/nav.json` and the generated pages and fails
   when a topic names a page or a heading id that does not exist, so a renamed page cannot
   leave a dead link in a released build.
3. Help where you are: a small "?" in each workspace's header (accessible name "Help: Rig"
   and so on) that opens that workspace's overview page; the same on the cards people get
   stuck on: edge blending, scan the room, the camera card, MIDI, OSC, phone remote, the show
   maker, automations, and each line of the go-live check (to its row in the troubleshooting
   table). Where the shared right-click parameter menu exists, add "Help for this" when the
   parameter has a topic.
4. The command palette (`command_palette.rs` has "Keyboard shortcuts" today): "Open the
   documentation", "Open the first-show tutorial", "Troubleshooting", and, once
   `docs-site-search` exists, "Search the docs for <what was typed>".
5. The welcome screen (`start.rs`): "New here? Follow the first show".
6. Rules, in the spirit of the updater's: never open a browser in show mode (the links are
   hidden or disabled under LIVE LOCK), because a browser window can land on a projector.
   While any projector window is open outside show mode, do not launch a browser either: show
   the address with "Copy link" (and the QR code the remote already knows how to draw) so the
   page can be opened on a phone.
7. Which copy to open. The site documents the newest release; the user may run an older one,
   or be at a venue with no internet. Bundle the generated HTML docs in the installer
   (`installer/build.ps1` copies only `docs\manual.md` today; `installer/lumap.iss` installs
   `docs\*`) and open the installed copy by default, with a "newer docs online" link. Decide
   this with the owner before building; the topic table must work for both.
8. Opening a web address goes through egui (`ui.hyperlink_to`, as `settings.rs` does), which
   needs no platform code. Opening a local file may: if it does, it goes in
   `crates/lumap-sources/src/live_input/os.rs` beside `open_in_file_manager`, not in the
   editor (`cargo xtask check-platforms-isolation`).
9. `F1` keeps opening the shortcut list unless the owner wants it to mean "help for this
   workspace"; if that changes, `SHORTCUTS` and the docs change with it.

Done looks like:
- UI tests: each Help entry exists and names a page that exists; the "?" of each workspace
  opens that workspace's page; in show mode no help link can be clicked; with a projector
  window open the link is offered to copy, not launched.
- The topic table test fails on a dead page or anchor.
- The installer carries the docs and the smoke test finds them.
- The manual's page about the window says where Help is.

Note (2026-12-15, doc-links): 2026-12-15, keyword audit: the topic table of point 2 is goes_to in docs/terms.json (docs-links-2-one-term-list), so do not write a second one: the help topics name a term there. docs-links-7-the-app-uses-the-same-list puts the term's sentence on the app's own labels and waits for this task. About 68 of the 156 terms on the app's screens have no tooltip or note where they stand; the Light Bridge page is ambient/room-lamp.md#light-bridge once docs-links-1-explain-every-name is done.
