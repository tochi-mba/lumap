---
id: show-av-sync-osc-address
title: The sound and picture sync mode can be set from OSC, MIDI and the phone
status: open
priority: 3
area: remote
files: [crates/lumap-session/src/state/av_sync.rs, crates/lumap-core/src/project/params.rs]
depends: []
added: 2026-12-20
---
Audio and video sync (Music card) lives in project.extra and has no parameter address, so a controller cannot switch to 'Never pause audio (live DJ)' during a show. Decide whether it is meant to be changed live; if so give it an address in get_param and apply_patch (the crossfade has none either, /music/outside has one). Done when the address reads and sets the mode in a test and docs/reference/osc.md lists it.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- The mode and its words: `crates/lumap-session/src/state/av_sync.rs`: "Keep audio and video locked (wait on buffer)" and "Never pause audio (live DJ)". The switch on screen: Perform, the Music card, `crates/lumap-app/src/editor/panels/steps/sync_mode_ui.rs`.
- Addresses: `crates/lumap-core/src/project/params.rs` (`get_param`, `apply_patch`); `/music/outside` is there and tested in `crates/lumap-core/src/project/tests.rs`. The list a person reads: `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs` and `docs/reference/osc.md`.

## The decision, and a proposal

Somebody must decide whether this is changed live. Proposal: yes, with one address, because the case in the task is real (a DJ takes over mid-show and the film must not stop the music). `/music/sync` taking `locked` or `free` (and 0 or 1), readable. Switching to "never pause" while lumap is waiting on a buffer lets the music go on at once; switching back never pauses a song that is playing, it only applies from the next wait. If the owner says no, close this task with a line in `docs/reference/osc.md` saying the mode is set in the editor only.

## UI/UX

- The Music card's switch shows the state whoever set it (controller, phone, cue), and its hover gives the address for an expert. MIDI learn on the switch like other mapped controls. One undo step per change made in the editor; a change from a controller during a show is not an undo step, as for other live values.
- Phone remote: the host page gets the same two choices in plain words ("Wait for the film" / "Never stop the music"); a guest link cannot change it (`crates/lumap-control/src/web/roles.rs`).
- A cue can carry it, since it has an address. Feedback goes out on OSC so a controller's light follows.
- Wrong value: refused with "Use locked or free", and nothing changes.
- During a show the change shows nothing on the projector; the status line says "Playing on without the music." as today when that is the result.
- Guide: `docs/perform/music.md` and `docs/reference/osc.md`. CHANGELOG under Added.

## Done looks like

A core test reads and sets the address; an OSC test sends it to the server and reads the mode back; a UI test sees the Music card's switch follow; a remote test (`crates/lumap-control/tests/remote/`) that the host may and a guest may not.

## Docs & ADRs to update

- docs/perform/cues.md or docs/perform/music.md where a person would notice; docs/terms.json for new names; CHANGELOG.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: lost sound is told three ways: the-live-hand ('cues keep time on the clock, lights carry on'), music-mute-volume-and-songs-that-moved (lost speakers freeze the show up to 8 s, locked while live) and show-av-sync-osc-address ('decide whether it is meant to be changed live'). the-live-hand's sentence is the wanted behaviour.
