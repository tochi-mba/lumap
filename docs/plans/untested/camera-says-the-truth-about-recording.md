# The camera says the truth about recording

Written 2026-12-22, not built or run.

## Files changed

- `crates/lumap-app/src/editor/camera_use.rs`: what keeps pictures now, and where a scan's are.
- `crates/lumap-app/src/editor/panels/camera_pill.rs`: says it; the one switch, used everywhere.
- `crates/lumap-app/src/editor/panels/scan/mod.rs`: the scan's window says it too (it is a modal over
  the mark). `scan/tape_ui.rs`: the hint of *Keep this scan's photos*.
- `crates/lumap-app/src/editor/panels/lab_progress.rs`, `steps/camera.rs`, `steps/rig_menus.rs`,
  `lab/presenter.rs`, `panels/mod.rs`, `live_gamepad.rs`: the switch's name. The action
  `camera_release_busy` is gone: the toggle does it.
- `crates/lumap-app/src/editor/live.rs`: `BUSY` in words. `lab/mod.rs`: `keeps_pictures`.
- `crates/lumap-session/src/borrow_ring.rs`, `panels/steps/borrow_colour_ui.rs`: `ring_words`; a
  branch for a live show that is never drawn is gone.
- `docs/rig/camera.md`, `scan.md`, `calibration-studio.md`, `CHANGELOG.md`. Site docs not regenerated:
  run `cargo xtask docs`.

The switch had these names: *Turn the camera off* / *on again* (the mark's list), *Camera busy* (a tick
box on the Camera card, and the note in the corner), *Release* (the note's button), and *Mark it busy
for another app* / *Release it back to lumap* (the card's menu).

## Tests written

New, in `ui_tests/camera_use_tests.rs`:

- `while_a_scan_runs_the_mark_says_what_it_keeps_and_where_and_not_that_nothing_is_kept`
- `a_scan_of_a_show_never_saved_says_its_photos_stay_in_a_temporary_folder`
- `a_scan_asked_to_keep_its_photos_says_so_before_it_takes_the_first` (second reading)
- `after_a_scan_the_mark_says_where_its_photos_are_and_a_drift_check_keeps_none`
- `a_program_that_keeps_the_cameras_pictures_is_named_and_not_called_nothing`
- `the_switch_has_one_name_on_the_card_in_its_menu_and_on_the_note`
- `what_needs_a_camera_that_is_off_says_so_in_words`

New, in `ui_tests/borrow_ring_tests.rs`: `once_the_show_is_over_the_card_no_longer_says_that_one_runs`.

Changed because they pinned the old names, which are the fault: `lab_batch3_tests.rs`
(`lab_progress_card_stop_and_camera_hold_busy_pills_work`,
`lab_check_buttons_and_adapt_to_room_light_controls_exist`) and the unit test in `rig_menus.rs`.

```text
cargo nextest run -p lumap-app --all-features -E 'test(/camera_use_tests|borrow_ring_tests|lab_batch3_tests|rig_menu|record_tests|scan_first_tests|layout_tests|tape_tests|presenter|lab::rig|proof/)'
cargo nextest run -p lumap-session --all-features -E 'test(/borrow_ring|taping/)'
cargo nextest run -p lumap-control --all-features -E 'test(/lab/)'
cargo xtask check-site-docs
```

## To check by hand in the app

- Start a scan: the sentence stands under *Stop scanning* and does not push it off a small window.
- Tick *Keep this scan's photos* and scan: it says "every photo it takes".
- Turn the camera off from the card, its menu and *Camera on*; turn it on from the note.

## To check on the real rig

- After a scan with a real camera, the folder that *Camera on* names holds the photos.

## Least sure of

- That a fake camera's scan is still running when the tests read the screen.
- That `ScanStore::sync` keeps a scan put in with a folder that is not on the disk (modelled on
  `lab_batch3_tests.rs`), and that a drift check starts with such a scan.
- That the label counts of two (list and window, card and menu, card and note) are right.
- That `show_mode = true` set by hand and drawn sends the ring away as `enter_show_mode` would.
- The scan window's extra line at the smallest window: `layout_tests.rs` measures it.

## Left on the to-do

*Do not keep photos*, showing and deleting them from the list, telling a screen reader, and the
first-light window. See the to-do.

## Second reading

Read, not built or run. Every sentence about kept photos was held against the code that writes them:
`ScanData::save`, `save_aux_views`, `scan/taping.rs`, `scan/home.rs`, `walkaround_store`, `lab/proof.rs`
and `lab/progress.rs`.

Said less than is kept, and put right:

- "in a temporary folder until you save the show": the first save copies and removes nothing
  (`scan/home.rs`, `bring_home`), and photos of *Keep this scan's photos* are never copied. It now
  says "for at least 30 days, also after you save the show"; `docs/rig/camera.md` too.
- With *Keep this scan's photos* on it said "a few photos" until the first pattern was up, and when
  only the last of several projectors lost its photos. New: `ScanSession::keeps_every_photo`.
- A proof sheet writes the camera's photos (`lab/proof.rs`, `save_local_photo`) while the list said
  "Nothing is recorded." It is named now, with the lab's folder, which a recording did not say.
- The list named the folder of one scan only, picked from a hash map, and only of a loaded scan. It
  now looks on the disk: every folder, undone and unreadable scans, walkaround spots, also while a
  scan runs, and a line for what waits in the temporary folder after a save.

Said wrong the other way, and put right: a walkaround spot of an unsaved show is in memory only, and
a scan whose show is saved while it runs is still in the folder it started in (`ScanSession::root`).

Checked and right: a drift check and a stopped or failed scan leave nothing. All switches raise
`camera_busy_toggle`; the film ends as before, and nobody new may stop one or use the camera. `BUSY`
keeps "camera is busy" (`lab/errors.rs`) and "busy" (`lab/rig.rs` tests). `lab/mod.rs`: one function.

Doubts:

- `scan/session_tick.rs`, `LUMAP_SCAN_DEBUG`: with that developer variable set, every photo goes to
  `captures`, also of a drift check and of a stopped scan, and no sentence says so.
- Stopped while a worker writes: its files can come back after `discard_staged` and stay until the
  scan's window is closed (`scan/workers.rs`, `hand_back`). Older than this change.
- A finished recording or proof sheet stays in the lab's folder, and a saved room holds a copy of its
  scan's photos; the list names neither afterwards.
- The result window of a finished scan does not say what was kept; the mark does.
- `BUSY` for one camera lent through the lab says to turn the camera on, but only the lab can give
  that one back.
- The open list reads a few folders in every frame.

The sentence of old names in `docs/rig/camera.md` is true and helps whoever knew them. When it goes,
these lines of `docs/ordinary-names.txt` go with it: 300 `Camera busy`, 1135 `Mark it busy for another
app`, 1612 `Release`, 1613 `Release it back to lumap`.

Not of the never-written-first kind: it only reads what is on the disk. The part left on the to-do is.

Verdict: ready to build. Run `cargo xtask docs` first: the site's pages are stale.
