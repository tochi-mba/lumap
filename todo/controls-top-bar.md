---
id: controls-top-bar
title: The top bar and its menus: one name for blackout, for holding the wall and for pushing to it, and each says what it is now
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-app/src/editor/panels/lab_pill.rs, crates/lumap-app/src/editor/panels/param_menu.rs, crates/lumap-app/src/editor/canvas_dock.rs, crates/lumap-app/src/editor/wall_sim/bar.rs, crates/lumap-session/src/state/stage.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
Shares files with `quiet-screen-until-you-ask` (which controls are there) and `one-word-for-one-thing`
(the words): one worker should take all three, this one last. Where they set a word, theirs wins.

| Where | Now | Should be |
| --- | --- | --- |
| shell.rs:331, output_pill.rs:341 | "Push to wall" / "Push to Wall (Fade)": both call `push_to_wall_fade`, which says "(fade)" and does not fade; `last_push_fade_at` is read only by a test (state/stage.rs:297) | Make it fade over 1 second from the held picture to the new one, or take the word and the field away. One button, "Send to the wall", one function |
| output_pill.rs:333, shell_chrome.rs:183, param_menu.rs:538 | "Hold Wall" flips to "Resume Live" and is also drawn selected; "Resume live"; "Let the wall go live again" | Button "Hold the wall", then "Let it follow again", never selected, the same words in all places. Hover: "Guests keep seeing this picture while you change things" |
| shell.rs:333, shell_chrome.rs:191, output_pill.rs:348, command_palette.rs:373, status_bar.rs:243 | "Blackout" on and off, red alone says which; "Exit blackout"; "Blackout wall" / "Clear Blackout"; "Toggle Blackout"; "Mute beam" | "Blackout" then "End blackout" (not "Black": on a button that reads as a colour), filled when on. Always in the top bar, also under 1120 points. Not repeated above the canvas or in the list of displays |
| output_pill.rs:418 | A button that reads only "HDMI 2 (1920x1080)": it moves the chosen projector there at once, or makes projectors | The name as text; a button "Show left here". On hover that display flashes its own name. The Stage already says "Click to move projector left here" (editor/stage.rs:73): use that function |
| output_pill.rs:291 | "Show on wall" opens every projector; the same words open one in setup.rs and play a film in scan/done.rs | "Turn the wall on" / "Turn the wall off", if one-word does not decide otherwise |
| output_pill.rs:309 | "Identify (1, 2, 3)" shows names, for 3 seconds | "Flash the names" |
| output_pill.rs:317,363 | "Test Card"; "Open Wall Sim" / "Close Wall Sim" flips and is selected | `toggle` "Test picture"; `toggle` "Practice wall" |
| shell.rs:422-453 | Under 900 points one button shows the mode you are in and switches to the other | "Show more tools" / "Show fewer tools" |
| shell.rs, Co-Pilot and Wall Sim buttons | Nothing (or a fill) says the panel is open | `toggle` |
| status_bar.rs:130-187 | "snap on" switches, "OSC off" opens a page; they look alike | A switch is a `toggle`; a link is underlined |
| status_bar.rs:322 | "Rescan" | "Scan the room again" |
| command_palette.rs:257-455 | 14 rows "Toggle ...", none says what it is now; "Simulate room optics", "unreached shadows", "AI dead zones" | "Grid: on" with "turn off" at the right, from the same state the press changes. "How sharp it will look", "Where no light reaches", "Where the companion may not go". Failures (:608) through `problem` |
| lab_pill.rs:88 | "edits return 423 while reads still work" | "Paused: Claude can look, but not change anything" |
| canvas_dock.rs:230 | "Hide" | "Hide this bar", with how to bring it back in the hover |
| wall_sim/bar.rs:43,113,228,364 | "Raw", "Wipe", "Options", "Auto" and "Follow Canvas" | "As sent", "Side by side", "Room and light", "Same as the canvas" in both places |

Undo and Redo: also in the Menu and the palette, so a small window still has them.

Done when: a UI test turns each of these on and off from the same place at 900, 1280 and 1536 points; blackout
put on by OSC or the phone shows at once in every one of them; nothing claims a fade that does not happen.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
