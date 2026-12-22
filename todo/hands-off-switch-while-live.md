---
id: hands-off-switch-while-live
title: Hands: one switch turns them off in a live show, and off stays off
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/panels/hands_pill.rs, crates/lumap-session/src/state/hands.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/show_mode.rs]
depends: []
added: 2026-12-22
---
Part 1 is written: a switch on the LIVE LOCK bar ("Hands on" / "Hands off", panels/hands_pill.rs), kept in the show file, `/camera/hands`, the line on the go-live sheet. What it did and what to check: docs/plans/untested/hands-off-switch-while-live.md.

The other parts are to-dos of their own: hand-signs-never-record-and-black-out-only-if-ticked, camera-off-stays-off-after-a-restart, hands-are-slow-and-the-covered-lens-are-said, the-phone-switches-hands-on-and-off.

**The rule for hands in a live show**, which other to-dos cite: no sign blacks out unless the owner ticked it; no sign ever records (D2); a weighty sign (Blackout, GO, stop the show) is held 1.5 s, an ordinary one 0.8 s (signs-are-held-and-say-why-not builds that).

**Left here** (the files were held by another crew):
- The **H** key in a live show, in crates/lumap-app/src/editor/shortcuts.rs: it calls `Editor::toggle_hands` with the show clock, beside the Blackout key, after the check that a text field has the keyboard. H does nothing in a text field, and B always works.
- H in the list of keys (`SHORTCUTS` in crates/lumap-app/src/editor/panels/widgets.rs), in docs/reference/shortcuts.md (made from it), and in the hover text of the switch.
- Its place: it stands first on the bar, not beside the camera pill, because show_mode.rs was held. Look at it on a narrow window and move it if the bar is crowded.
- A picture of a hand on it, crossed out when off. The words are there already.

**Done looks like:** a UI test through `LumapApp::frame`: go live, press H, feed a fist: nothing happens; H in a text field types a letter; B blacks out with hands off.

## Docs & ADRs to update

- docs/interactive/hands.md and docs/perform/go-live.md (the keys that stay live), docs/reference/shortcuts.md.
- docs/ordinary-names.txt: "Hands off" and "Hands on", with part 1.
- No ADR expected.

Note (2026-12-22, crew4-hands-off-switch-while-live): Written 2026-12-22, not built or run: see docs/plans/untested/hands-off-switch-while-live.md
