---
id: surround-live-after-restart
title: Calibrated surround is live after a restart
status: open
priority: 2
area: music
files: [crates/lumap-app/src/editor/panels/speakers_card.rs]
depends: []
added: 2026-12-20
---
Wiring review 2026-12-20 (153 claims sampled, 17 not true as written; 356 public items with no production caller). By reading, not run: the surround setup is published only from the Settings card (speakers_card.rs 273, 440). Publish at start-up. Also cast files are never deleted (session state/cast.rs 210): call the cleanup at remote stop.

Where it lives (checked 2026-12-22): crates/lumap-app/src/editor/panels/speakers_card.rs.
`SpeakersCardState::default()` loads `SpeakerProfiles::load()` and calls
`lumap_core::room_sound::set_active_speaker_setup`, but the state is only made the first time the
Settings card is drawn (`get_temp_mut_or_insert_with` in the card's function), and `save_setup`
publishes again. So after a restart the calibrated surround is not in use until somebody opens
Settings. The card is called from crates/lumap-app/src/editor/panels/settings.rs
(`speakers_card::speakers_section`). The cast files are in crates/lumap-session/src/state/cast.rs
(`cast_cache_dir`, `save_cast_upload_bytes`, `keep_cast_file`); a cleanup function was not found
by grep for "cleanup" or "sweep" in that file, so it may have to be written.

What a person notices: they calibrated five speakers yesterday, started lumap today, and the
sound is plain stereo until they happen to open Settings. And the folder of things cast from
phones grows for ever.

Done looks like: a test builds the app with a saved speaker profile and no Settings card opened,
and `room_sound`'s active set-up is the saved one before the first frame is drawn. A session test
casts two files, stops the remote, and the cache folder holds only what was kept with *keep*.
Both were only read, not run: run them first and say what was really true.

UI/UX: nothing new to press. Sound simply comes from the right speakers from the first second.
If the saved set-up cannot be applied (the sound device is gone or has fewer channels), lumap
plays in plain stereo, never silence, and the Speakers part of Settings says so in words with the
next step: "Your 5 speakers were not found. Playing in stereo. Plug them in and press Use again."
Deleting cast files must never delete one the person kept, and must not run while a show is live
and a cast is still on the wall. CHANGELOG: one line under Fixed.

Split when taken: these are two unrelated fixes. (1) Publish the surround set-up at start-up.
(2) Delete cast files at remote stop. Either can go first.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
