---
id: autosave-failing-does-not-retry-every-frame
title: Autosave: the notice about a folder that cannot be written is a card with Save somewhere else and Try again
status: open
priority: 1
area: app
files: [crates/lumap-session/src/state/safety_copy.rs, crates/lumap-app/src/editor/ui_tests/autosave_tests.rs]
depends: []
added: 2026-12-22
---
The session part is written (2026-12-22), its tests not run yet (see
`docs/plans/untested/autosave-failing-does-not-retry-every-frame.md`): a failed autosave waits 5 s doubling to 5 min
(`autosave::Backoff`, `Autosave::mark_failed`), the copy falls back to `safety-copies` in the
settings folder (`autosave::fallback_path`, found by `autosave::recoverable`), it is said once
through `Editor::problem`, and `Project::save` tries the rename three times
(`lumap-core/src/project/save.rs`). Tests: `state/safety_copy_tests.rs`. What is left is the
part a person sees in the app, and one smaller end.

Where it lives: `crates/lumap-session/src/state/safety_copy.rs` has what the UI needs:
`Editor::safety` (the `Trouble`, with `kept_in`, `tries`, `retry_at`),
`Editor::safety_notice()` (the words) and `Editor::retry_safety_copy(now)` (*Try again*).
Today the notice only goes through `Editor::problem` once, like any other problem, from the
second failure on (a first one with the work kept in lumap's folder is often OneDrive holding
the file for a moment).

Done looks like:
- A card that stays until answered (not a pop-up each time) with the words of
  `safety_notice()` and two buttons: *Save somewhere else...* (opens Save As) and *Try
  again* (`retry_safety_copy`). It goes by itself when `Editor::safety` is `None` again; the
  status line then says "Safety copy saved" (the session already sets that).
- A UI test in `ui_tests/autosave_tests.rs` sees the notice and presses *Save somewhere
  else* and *Try again* (make the folder unwritable the way `safety_copy_tests.rs` does: a
  file where the folder should be, which also stops an administrator).
- In a show: no card over the lock bar's controls; a small mark on the status line only. The
  session already holds the notice back until the show ends.
- Two windows on one show in an unwritable folder share one file in `safety-copies`: the
  second window is told its work is not kept anywhere. Give each editor its own name there
  or set the other's aside as `keep_aside` does beside the show.
- From the second reading (2026-12-22): a copy in `safety-copies` is found by the path the show
  was opened by. A folder moved, or opened by another spelling or drive letter, does not find it
  (it stays on the disk, never offered), and another stick with the same letter, folder and file
  name is offered it. The cure: the copy records
  the show's own id from inside the file when it has one, and is offered only when that matches.
- From the third reading (2026-12-22): opening a show whose folder is still away fails before
  `recoverable` is asked, so nobody hears that `safety-copies` holds its work until the folder is
  back (`first_show` and `Pending::Open` in `lumap-app/src/editor/mod.rs`). Say it, and offer it.
- *Save As* over another show's file sets aside only the autosave beside that file. The other show's
  copy in `safety-copies` has the same path in its name, so it is offered as this show's work, without
  the words that it is another's; until answered this show has no place of its own there.
- A playlist that comes round again to a show in a folder that fails opens a new editor, for which
  the copy of the first round is somebody else's: what is changed in the second round is kept nowhere.
- `write_kept` (`state/keep.rs`) puts what was changed live into another window's autosave too: it
  reads, changes and writes it whole, so a write by that window in between is lost until its next.
- Two shows never saved share one draft: `two-untitled-windows-share-one-draft`.
- Docs: `docs/get-started/files.md` (troubleshooting.md is done); screenshots if the card
  shows in one.

UI/UX: plain words, both buttons with accessible names, nothing on the projector, Blackout
and GO not slowed (the retry must not run on the draw thread for longer than a frame; see
`files-written-off-the-draw-thread`, which moves these writes to a thread).

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/get-started/files.md` (the card and its two buttons); `docs/reference/troubleshooting.md` already says the rest.
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt` if "safety copy" is new there, and rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: rerun `render_doc_screenshots` if the card shows in a screenshot.

Note (2026-12-22, prove): From the merge's reading, no test covers: an opened autosave in safety-copies being passed over by put_live_into_autosaves and not written over by keep_in_own_folder; and the single failed try, in a show, of a save over a file that does not open. The line above that nobody hears of the copy while the folder is away is true now only for a show opened from inside lumap: at the start of lumap the card offers it.
