---
id: looks-wrong-realign-two-photos
title: Realign from the scan panel tries the two-photo put-back first
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/put_back.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-20
---
The two ways in from "It looks wrong" ask for the two-photo put-back first and offer the re-align
scan as a button when it could not tell; no scan starts by itself (`LumapApp::ask_realign` in
`put_back.rs`, asked with `Actions::realign`). Left: the scan panel's own Re-align, the button under a drift check's results
(`fn drift` in `crates/lumap-app/src/editor/panels/scan/done.rs`), still starts a full scan. Replace
`actions.scan = Some((Kind::Realign, None));` there with `actions.realign = true;`.

Mind: the put-back needs the projector's window open. A drift check started with the window closed
closes it again, and then Re-align says "open it, then put the picture back" where the scan opened it
by itself. Decide whether that is good enough for the scan panel.

Done looks like: a UI test presses Re-align under a drift result with the fake camera and sees a
put-back run, not a scan. The rig check is `tryout/bump-the-projector-and-put-it-back.md`.

The refit of one moved surface is its own task: fit-one-moved-surface-from-two-photos.

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md (decision 11 names
  *It looks wrong*); CHANGELOG.md.

Note (2026-12-22, crew4-looks-wrong-realign-two-photos): Written 2026-12-22, not built or run: see docs/plans/untested/looks-wrong-realign-two-photos.md
