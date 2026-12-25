---
id: surround-live-after-restart
title: Calibrated surround is live after a restart
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/panels/speakers_start.rs, crates/lumap-app/src/editor/panels/speakers_card.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-20
---
Speakers calibrated yesterday are not in use after a restart: sound is plain stereo.

Written 2026-12-22, not built or run (docs/plans/untested/surround-live-after-restart.md): the
function `speakers_start::use_saved_speakers`, which reads `speakers.toml`, asks the system for
its outputs on a thread and plays through the set-up that fits; the Speakers card now publishes
the set-up it finds (before, opening Settings published plain stereo and never the saved one),
and says when the saved surround speakers were not found.

What is left: nothing calls it yet. In `crates/lumap-app/src/editor/mod.rs`, in `run`, right after
`clean_unsaved_scans(&settings);`, add

    panels::settings::speakers_start::use_saved_speakers();

and delete the `#[expect(dead_code, ...)]` above that function, which then no longer holds.

The outputs are read by a program that takes a moment, so sound in the first moment after start is
still stereo. Holding the first frame for it would freeze the window; that is not wanted.

Done looks like: the line is in, the tests of `speakers_start` pass, and on a real surround set a
sound played after a restart comes from the right speaker with Settings never opened. The cast
files that were part of this task are `cast-files-cleaned-at-remote-stop`.

## Docs & ADRs to update

- docs/get-started/window.md, "Settings -> Speakers": say that the set-up is in use from the start,
  once the line is in. CHANGELOG.md: one line under Fixed. No ADR.

Note (2026-12-22, crew4-surround-live-after-restart): Written 2026-12-22, not built or run: see docs/plans/untested/surround-live-after-restart.md
