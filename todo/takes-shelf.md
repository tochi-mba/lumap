---
id: takes-shelf
title: Your films as pictures on the Recording card: play, trim, send to the phone
status: open
priority: 2
area: record
files: [crates/lumap-app/src/editor/panels/steps/record_cut.rs, crates/lumap-sources/src/recorder/takes.rs, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-15
---

The plan: The takes shelf.

**What:** your films as pictures, newest first, on the Recording card: length, date, show, music
or not.
**Why you would notice:** you find last night's film, play it, cut it and send it without opening
a folder.
**How:** each take gets a small picture from its brightest tenth, made by ffmpeg when it finishes.
Buttons: **Play** (the system's player), **Trim** (two handles on a strip of ten pictures;
`Encoders::trim`), **Send to phone** (a code for one file, gone after an hour), **Rename**, **Show
in folder**, **Delete** (to the recycle bin). The beat cut becomes a button on a take. Nobody has
to open a header: the shelf is open when there is a take.
**Files:** `record_cut.rs` (split: `takes_shelf.rs`), `recorder/takes.rs`, `record/mod.rs`,
`live_input/os.rs`, `lumap-control/src/web/`.
**Needs:** nothing.
**Risk and fallback:** quick trims start at a whole second (a key picture is written each second):
say "cut to the second".
**Done when:** a UI test plays, trims and renames by accessible name; the shelf of 200 takes opens
without a stutter.
**Size:** medium. **Value** 5. **Sure** 5.

Read from the code on 2026-12-15, before the camera worker's changes were merged, and not run on
the rig: line numbers may have moved. The sums for the patchwork come from a made-up model, not
from real pictures.

Where it lives (checked 2026-12-22): the Recording card is
crates/lumap-app/src/editor/panels/steps/record.rs (its section line is "Recording"); the takes
are under a fold named "Takes and beat cut" in record_cut.rs, with a "Take" combo box, *Make the
beat cut*, *Look for takes again* and a delete that asks ("Delete <name>?", "Delete its beat cut
too"). Takes are found by `scan` in crates/lumap-sources/src/recorder/takes.rs. `Encoders::trim`
is in crates/lumap-sources/src/record/mod.rs with a fake in record/fake.rs. The UI tests are
crates/lumap-app/src/editor/ui_tests/record_tests.rs and beat_cut_tests.rs; the phone remote's
tests are tests/remote/*.test.mjs.

UI/UX:
- Where: Perform, the Recording card. The shelf is open by itself when there is at least one
  take; no fold to open. Newest first.
- Each take is a picture with its words under it: "Tuesday 21:14 - 3 min 12 s - My show - with
  music". The whole tile is one button named by those words; the actions are a row under the
  selected take and in its right-click menu.
- Buttons, exact words: **Play**, **Trim**, **Send to phone**, **Rename**, **Show in folder**,
  **Delete**, and **Make the beat cut** (the existing words).
- Empty: "No films yet. Press Record during a show and it will appear here." with the Record
  button beside it.
- Trim: two handles on a strip of ten pictures, each handle also a drag value in seconds for the
  keyboard and the expert; the note "Cuts to the whole second". It writes a new file and keeps
  the original ("Trimmed copy saved as ..."), so there is nothing to undo. A failed trim says why
  and keeps the original: "Could not trim: the disk is full. Free some space and try again."
- Send to phone: shows a QR code and a short address, "Open this on your phone, on the same
  Wi-Fi. It works for one hour." and a *Stop sharing* button. One file only; the link dies after
  an hour or on *Stop sharing*. If the remote is off: "Turn on the phone remote first" with the
  button that does it.
- Delete goes to the recycle bin and keeps the existing question; the note after says "Moved to
  the recycle bin" so the way back is known.
- Play with no player for the file: "Windows has no player for this film. Show in folder."
- 200 takes: pictures are made once when a take finishes and read lazily; a take with no picture
  yet shows a plain tile with its words, never a spinner that blocks.
- Live show: playing, trimming and sending are allowed (they do not touch the wall); Delete is
  greyed while recording that take. Nothing of the shelf ever reaches the projector.
- Every tile and button has an accessible name; Tab and arrows walk the shelf; no colour-only
  mark for "with music" (say it in words).
- Guide: docs/perform/recording.md; CHANGELOG under Added.

Split when taken:
1. The shelf with pictures, Play, Rename, Show in folder, Delete (one change, UI test by names).
2. Trim.
3. Send to phone (a route in crates/lumap-control/src/web/, a test in tests/remote/, and
   crates/lumap-control/src/web/roles.rs says who may fetch it: only somebody with the code).

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-takes-shelf.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
