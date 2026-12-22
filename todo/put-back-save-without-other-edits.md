---
id: put-back-save-without-other-edits
title: A put-back's scan agrees with the autosave and survives Save As to a new place
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/put_back_keep.rs, crates/lumap-session/src/scan/store.rs]
depends: []
added: 2026-12-20
---
A repair no longer saves other unsaved edits: the show is saved with it only when nothing else was unsaved, otherwise the carried scan (and the one an Undo or Redo of the repair brings back) is written at the person's next save, and a camera-only repair follows Undo too. Two gaps are left. The autosave (crash recovery) can hold the moved surfaces while the scan folder still holds the old scan until that save: recovering it would move the surfaces twice at the next check; keep the pending scan beside the autosave, or note in it which scan it goes with. And ScanStore::relocate changes a scan's folder only through Arc::get_mut, which fails while put_back_keep.rs holds the scans it follows: after Save As to another folder a pending write still goes to the old folder. Write to the folder the output names at the moment of writing, or relocate by rebuilding the Arc.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `crates/lumap-app/src/editor/put_back_keep.rs`
(tests in `put_back_tests.rs`), `ScanStore::relocate` in
`crates/lumap-session/src/scan/store.rs` (559), the autosave in
`crates/lumap-session/src/autosave.rs`, Save As tests in
`crates/lumap-session/src/scan/save_as_tests.rs`.

UI/UX: the person should never meet either gap. What they would see if it goes wrong today:
after a crash and "recover", every surface sits twice as far off as before the repair; or after
"Save As" to a new folder, the show there has the old scan. So:
- Recovering an autosave after a put-back brings back the surfaces and the scan that belong
  together, with no question asked.
- If lumap cannot tell which scan an autosave goes with (an older autosave), it says so before
  anything moves: "This recovered show was saved in the middle of putting the picture back.
  Check the picture on the wall; if it is off, press Put the picture back again." No silent
  double move.
- Save As writes the pending scan into the new folder; the old folder is left as it was.
- Undo and Redo of a repair keep working as they do now.

Done looks like: (1) a test that puts back, autosaves, "crashes", recovers and checks again:
the check says Unchanged and no surface moved twice; (2) a test that puts back, does Save As to
another folder, saves, and finds the carried scan in the new folder and the old folder
untouched; both driven through the editor's own save and recover calls, not by writing files by
hand. CHANGELOG line under fixes.

Size: one change (two small gaps in one area).

## Docs & ADRs to update

- docs/rig/alignment.md and docs/adr/0009-bumped-put-it-back.md; CHANGELOG.md if a person would notice.
