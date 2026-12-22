---
id: keys-that-act-in-a-live-show
title: Decide which keys may act during a live show: M writes into the saved show, R starts a recording
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-21
---
Decided 2026-12-22 (owner, D3 in todo/owner-decisions-2026-12-22.md): in a live show M mutes all sound and is not saved, R records and says so on the laptop, a game restarts by a hold and not by R, Blackout darkens the wall and the music plays on, *Stop the show* silences it.

Written, not built or run: the table (`crates/lumap-app/src/editor/live_keys.rs`), M, Blackout and the music, R in a live game, the list on the live screen and the test of every key. See docs/plans/untested/keys-that-act-in-a-live-show.md, which also has the text `shortcuts.rs` needs after the merge with the Escape fix.

**What is left:**

- **A hold that restarts a game in a live show.** R no longer does; only *Restart* on the game's banner and the phone do. The wall still says "press R or Restart game" when a game is over (crates/lumap-core/src/arcade/words.rs): in a live show it must not name R. See also todo/games-pause-restart-and-blackout.md.
- **Save room spot stays open when a phone, OSC or a timer starts a show**, and is drawn live once Help or the closing question opens (`if state.save_mapping_open` in crates/lumap-app/src/editor/panels/dialogs.rs). Close it in `put_sheets_away` (shortcuts.rs), keeping what was typed (`mapping_name` and `mapping_note` stay in `PanelState`); with a test.
- **The phone's Mute and `/ambient/sound`** still switch the ambient sound alone and write it into the show. They should reach `Editor::toggle_show_mute` in a live show (todo/music-mute-volume-and-songs-that-moved.md, which still says that a blackout silences the music: decision D3 says it does not).
- **The jukebox's comments and a test name** say "blackout" for what is now the show's mute (crates/lumap-sources/src/jukebox.rs and jukebox/tests.rs).
- A reviewer who did not write it (show mode).

## Docs & ADRs to update

- CHANGELOG.md, docs/perform/go-live.md and docs/interactive/game-mode.md with what is left.

Note (2026-12-22, worktree-agent-a127a24346a57aed6): Written 2026-12-22, not built or run: see docs/plans/untested/keys-that-act-in-a-live-show.md

Note (2026-12-22, worktree-agent-a127a24346a57aed6): Last reading: STOP. Under M any line given to the companion's voice while a safety alert is said (or just before it in the same frame) is heard too: alert_spoken in state/quiet.rs marks the voice, not the sentence, and Say, speak_companion_fragment and speak_companion_filler in state/companion.rs do not ask the mute. Can wait: music_rests keeps the song strip silent after a muted show (state/beat.rs), and a projector plugged in during a muted party lifts the mute and stops the song. See the plan's Last reading.

Note (2026-12-22, worktree-agent-a127a24346a57aed6): The fault of the last reading is mended, not built or run: every line for the companion's voice goes through speak_line in crates/lumap-session/src/state/spoken.rs, which asks the mute and marks a safety alert's own words. See the plan, The mend after the last reading 2026-12-22. The two that can wait are the-song-strip-lifts-a-rested-song and a-projector-plugged-in-while-muted-keeps-the-mute.
