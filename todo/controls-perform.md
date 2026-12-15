---
id: controls-perform
title: Perform: one bright button, one name for storing and updating a look, and a recording can be deleted without a right-click
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/cue_menu.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/panels/steps/music_menus.rs, crates/lumap-app/src/editor/panels/steps/playlist.rs, crates/lumap-app/src/editor/panels/steps/live_setlist.rs, crates/lumap-app/src/editor/panels/steps/record.rs, crates/lumap-app/src/editor/panels/steps/record_cut.rs, crates/lumap-app/src/editor/panels/show_mode.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
| Where | Now | Should be |
| --- | --- | --- |
| bus.rs:187-198 | "Panic blackout" under a top bar that has "Blackout" | Gone here: black is always in the top bar (`controls-top-bar`). Show mode keeps its own big one |
| soundtrack.rs:273,411 and the top bar | Three bright buttons: Add songs, Make the show, Go live | One: the next step. No song: Add songs. Songs, no show: Make the show. A show: Go live |
| show.rs:630, cue_menu.rs:19 | "Update cue" / "Update with the live look": takes everything that is on, also an accident | "Save what is on now into Chorus"; hover lists what would change ("door: snow to stars, master 80 to 100 %"); greyed with "Nothing has changed" when so |
| show.rs:300, cue_menu.rs:27 | "Store this look" / "Capture the live look as a cue" | "Keep this look as a new cue" in both |
| show.rs:601 | Undo reads "Toggle cue follow" | "Cue goes on by itself" / "Cue waits for GO" |
| soundtrack.rs:256-262 | "Move song up", "Remove song" on screen | Seen: an arrow up, an arrow down, "Remove"; spoken with the song's title |
| playlist.rs:101, live_setlist.rs:48 | "Show playlist" here, "Setlist" there, "Save setlist" under "Show playlist" | "Setlist" (`one-word-for-one-thing`) |
| playlist.rs:185,199 | "Gap (s)", "Countdown (s)" | "Pause between shows", "Count down before each", with "s" after the number |
| record.rs:117,155; show_mode.rs:169 | "Record the show" (now), "Record shows" (every time), "Record show" | "Record now", "Record every show by itself" |
| record.rs:96 | ">" and "v" as letters | The shared section header |
| record.rs:206, record_cut.rs:320,445 | Delete, copy and show a take only by right-click | A "..." on the take |
| show.rs:127,131; show_mode.rs:131 | Frameless Cues / Layers, Wall Sim | `choice`, `toggle` |
| bus.rs:604 | "Last change: /surface/logo/opacity = 0.00" | "Last change: Logo, 0 %", with the function of `controls-hands-and-lamps` |

Leave "Stop all" (bus.rs:124) as it is: it says what stops, what stays, and when nothing runs.

Done when: never more than one bright button on the page in any state of a new show (test: no song, songs,
made show, live), and a test reads the change list of a cue before saving into it.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
