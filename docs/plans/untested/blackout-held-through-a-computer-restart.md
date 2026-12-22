# blackout-held-through-a-computer-restart: a wall that was live or blacked out when lumap stopped comes back black until a person lifts it

Written by reading. Not built, not run, not tested. It is the dangerous kind (Blackout and the live
show): build it, run it and have a second agent review it before it lands.

## Files changed
- `crates/lumap-session/src/held_black.rs` (new: the mark on this computer, its keeper, the sentences) and `lib.rs`
- `crates/lumap-session/src/state/held_black.rs` (new: the held black of an editor) and `state/held_black_tests.rs`
- Small hunks: `state/control.rs` (`handle_control`, `toggle_blackout`, `adopt_services`), `state/editor_ops.rs` (`set_param`), `state/command_bus.rs` (`Command::ToggleBlackout`), `state/shortcuts.rs`, `state/control_room_ext.rs`, `state/consent_keep.rs` (`for_the_file`), `state/stage.rs` (`undimmed_scene`), `state/mod.rs`
- `crates/lumap-app/src/editor/held_black.rs` (new: the start, the line, the mark), hunks in `editor/{mod,frame,outputs}.rs`, `panels/{mod,golive,looks_wrong}.rs`
- `crates/lumap-app/src/editor/ui_tests/held_black_tests.rs` (new) and `ui_tests/mod.rs`
- `CHANGELOG.md`, `docs/perform/when-something-fails.md`, `docs/ambient/after-a-restart.md`, `docs/ordinary-names.txt`; run `cargo xtask docs` for the generated `site/docs` pages.
- Not touched: `editor/shortcuts.rs` and `editor/blackout_key.rs`. An ordinary B reaches the lift through `toggle_blackout` in `state/control.rs`.

## Tests written (name, and the exact command that runs them)
- `cargo nextest run -p lumap-session --all-features -E 'test(/held_black/)'`: the mark's file (at once, damaged, old, cleared); OSC, MIDI, phone, rule, AI, lab, a cue, a shortcut and the next show leave the wall black; a person lifts it once; no show file is given it.
- `cargo nextest run -p lumap-app --all-features -E 'test(/held_black_tests/)'`: started as with the computer with the mark kept, the wall is dark before the first frame, the line is there and `B` lifts it; a live show leaves a mark; an old mark asks.
- Neighbours to run too: `test(/live_safety_tests|golive_tests|looks_wrong_tests|startup_tests|resume|consent_keep|shortcuts/)`, then clippy for both crates.
- The UI tests call `wake_in_the_dark` themselves, as `run` does; none starts the real binary. That `run` calls it, and that `run` clears the mark after a close, is by reading only.

## To check by hand in the app
- Go live, end lumap in Task Manager, start it: black, the line, `B`. The same with Blackout on outside a live show, where the start page says to press the button.
- Go live, close lumap with its X and **Stop show & close**, start it: lit, no line. The same with X pressed twice, or `taskkill /IM lumap.exe` without `/F` twice: black.
- While held: Blackout off from the phone, from OSC and from a MIDI button. The wall stays black and the phone's switch goes back.
- Edit the time in `held-black.toml` to days ago: the question and both answers.
- Save while held, and open the file on another computer: not blacked out.

## To check on the real rig
- A real restart of Windows and a real power cut with *Keep the room running* on: no frame of picture before the black, on every projector.
- Shut Windows down normally with a live show: Windows is expected to end lumap without closing its window, so the mark stays. A close with no answer to lumap's question keeps it too.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- **A choice for the owner:** a room that starts with Windows is always live, so every power cut or Windows update now leaves it black until somebody presses `B` at the computer. The task's rule says so ("or while a show was live"); the to-do speaks of Blackout only. To hold for Blackout only, return `None` for `show_mode` in `black_after_a_stop` and drop the `r.show` arm in `Held::at_start`.
- Ways the wall could still light by itself after a restart, open: the mark could not be written (the laptop says so; with no settings folder at all only the log does); another lumap with its own `LUMAP_CONFIG_DIR`, or another program, on the same projector; the desktop shows until the projector window opens.
- Ways closed: OSC, MIDI, phone and dock, shortcuts, rules, AI and lab, cues and follow-ons, the playlist's next show, a party, Undo, a recovered autosave, and a second stop while held.
- Not only a person's Blackout is kept: one that a rule or a desk put on is held as well.
- A `B` pressed right after the lab or a phone used the pointer is refused as theirs, and the status line says so.
- `held_black_tests.rs` (app): the labels are looked up by their whole text; `B` waits 0.4 s for the 0.3 s guard of `blackout_key`; the third test expects the start page to stay up with `panels.home` set.
- `LumapApp::frame` is at the 100 lines clippy allows, by counting. `command_bus.rs` is at exactly 1000 lines, as before.

## Left on the to-do
- Build, run, review by a second agent, the rig checks above, and the owner's answer about rooms that start with Windows.

## Second reading 2026-12-22

Read, not built, not run. Fixed in the commit "fixes from the second reading".

**1. The first frames: no picture before the black.** `run` in `editor/mod.rs` calls `wake_in_the_dark` once, right after `LumapApp::new` and inside eframe's creator, which returns before any frame is drawn. A projector window opens only in `outputs::show_output_windows`, in `LumapApp::frame`. `new` can go live and list windows, but draws nothing. This one place covers `--show`, the start with the computer, a recovered autosave and a watchdog restart; a later window, the playlist's show and the Practice wall go through `Editor::output_scene` or the show's Blackout, which `whose_hands` puts back before the windows are drawn. That `run` makes the call is still by reading: no test starts the binary. The desktop until the window opens is Windows' own: agreed.

**2. When the mark is written.** It was written after the projector windows of the same frame. Now before them, so going live is on the disk (`sync_all`, then a rename) before the wall is lit, and so is Blackout. Blackout in a live show no longer waits when the show's mark is younger than 2 s. Clearing, and Blackout back to a lit show, wait 2 s. The cost is one small flushed write on the frame that goes live or black, and one every 10 minutes: normally some milliseconds, more on a slow disk, not measured. A `B` darkens after that write.
- A mark that cannot be written is now said across the top of the laptop's window until it can be.

**3. What clears it.** winit 0.30.13 turns every `WM_CLOSE` into the same `CloseRequested`, without who asked; eframe 0.37 passes on `close_requested()` and no more. winit handles neither `WM_QUERYENDSESSION` nor `WM_ENDSESSION`, so a shutdown should end the process with the mark in place (Windows' behaviour, not tried). Before this reading every close cleared the mark. Now only:
- **Stop show & close**, or an answer to the question about unsaved work, pressed by a person at this computer;
- or nothing being on (no live show, no Blackout, nothing held).
Kept: X twice, X with *Allow closing while a show is running* on, a close another program sends, the installer lumap starts, a watchdog restart, a crash. X twice was a person's way out before, and the status line still offers it: such a person finds the wall black next time.

**4. Who lifts it.** `lift_held_black` is reached from `toggle_blackout` and the strip's button, and refuses while the lab's or a phone's hands may be on the computer. It now says that, where it said "only somebody at this computer" to somebody who was.
- OSC, MIDI, phone faders, camera zones: `handle_control`, first thing. MIDI is refused with the rest.
- Rules, AI, lab, MCP: `Command::ToggleBlackout` in `command_bus.rs`; only `Person` and `Palette` pass. `SetParam` ends in `handle_control` or `set_param`, which both refuse.
- Shortcuts: `state/shortcuts.rs`. Dock: `run_dock_command`. Both as `PhoneRemote`.
- Cues, follow-ons, Undo, a recovered draft write the show; `undimmed_scene` and `outputs.rs` ask `wall_held_black` and not the show.
- Playlist, party, any other show: `adopt_services` takes the held black along.
Tests added: Undo, a recovered draft, the dock, a party's begin and end. The playlist is covered through `adopt_services`, not by its own path.

**5. The room that is always on.** The rule is unchanged. The line now always says when lumap stopped (to about 10 minutes) and is in strong type. The phone's wall line says lumap stopped and that only somebody at the computer can bring the light back. The guide says the room stays dark until then. The question is on the to-do.

**6. Sound.** While held nothing is heard. That hung on Blackout muting the music, and a watchdog restart does start its cue's song, so with the live-keys change it would have played over a black wall. `sync_music_mute` in `state/music.rs` and the ambient scene's sounds (`tick_mix` in `state/ambient.rs`) now ask `wall_held_black` too. **For whoever merges live keys:** keep `wall_held_black()` in both places, and keep its calls in `state/held_black.rs` (`darken_held`, `lift_held_black`) and `tick_cues`. Game and companion sounds were not traced.

**7. As compiler.** `LumapApp::frame` has exactly 100 lines of code by counting (clippy refuses more than 100) and `run` 98; no file is over 1000 lines (`command_bus.rs` has exactly 1000). A mark that is empty, damaged or not text is held and asks. The file holds `why` and `at`, no path and no name.

Also fixed: `todo/owner-decisions-2026-12-22.md` had the lead's note twice; the one that says 0.16.1 and `whats-new/0-16.md` stays.

**For the lane, first:** `cargo check -p lumap-session --all-features --tests`, then `cargo check -p lumap-app --all-features --tests`, then the two nextest lines above, then `test(/ask_first|wall_says|party|music|update_tests/)`, then `cargo xtask docs` for the site pages.
Most likely to fail to compile: the `nothing_owed` closure after `event_loop::run` in `editor/mod.rs`; the new imports in `state/held_black_tests.rs`; the or-pattern with a guard in `Keeper::keep`.
Not sure by reading: that the restored demo stays unsaved-free in the new close test (`ask_first_tests` relies on the same).

**Not decided here:** D6 says the laptop asks "Carry on from here?"; this says "Press B to bring the light back" (the to-do's own words) and asks only after a day.

## Last reading 2026-12-22

**STOP.** Read, not built, not run. No behaviour was changed by this reading.

**Why it stops: the press that darkens waits for the disk.** `LumapApp::frame` calls `mark_the_black` (`editor/frame.rs:819`) before `outputs::show_output_windows` (`frame.rs:820`). `Keeper::keep` (`held_black.rs`, the arm `(None, Some(_)) | (Some(Show), Some(Blackout))`) then runs `write_whole` on the frame thread: create the folder, open, write, `sync_all`, rename (`settings_spend.rs:89` and `:115`), with no limit on time. The projectors show the old picture until it returns: some milliseconds on a good disk, as long as the system waits on a network folder or a failing disk. In a live show the guard restarts lumap after 20 s in one part of a frame (`watchdog.rs`, `LIVE_LIMIT`). A `B` pressed in a projector's own window is read after that window was painted, so it too is dark only after the next frame's write.
- In a live show the write buys nothing: the mark `Show` is on the disk already and holds the wall by itself.
- The same write stands in the frame every 10 minutes of a live show, and every 2 s while it fails.
- What the next writer needs: dark first, then the mark, for a wall that goes dark. The mark before the light is right only for a wall about to be lit (going live).

| Press | Step 1 | Step 2 | Stopped before 1 / between / after 2 |
| --- | --- | --- | --- |
| On, not live | mark written | dark | lit, unmarked / lit, marked (safe) / dark, marked |
| On, in a live show | mark rewritten, `Show` to `Blackout` | dark | marked throughout |
| On, the write fails | tried, then dark | tried again every 2 s | dark, **unmarked** until a write succeeds; the laptop says so |
| Off, not live, last write 2 s ago or more | mark removed | light, same frame | dark, marked / dark, unmarked, for less than the frame / light, unmarked |
| Off, not live, last write under 2 s ago | light | mark removed when 2 s have passed | light, marked in between (safe) |
| Off, in a live show | as Off, but the mark becomes `Show` | | marked throughout |

The file is a temporary one, flushed, then renamed: never half a mark. An empty, damaged or unreadable one is held and asks; only `NotFound` is not held. The folder itself is not flushed after the rename, so a power cut right after a first mark may lose it.

**Who lifts a held black.** Open, all at this computer, all refused while the lab's or a phone's hands may be on it (`state/held_black.rs:91`):

| Way | Where |
| --- | --- |
| `B`, in lumap and in a projector's window | `blackout_key.rs:131`, `shortcuts.rs:489` |
| **Bring the light back** on the line | `editor/held_black.rs:90` |
| **Blackout** in the top bar, its menu, the live bus | `shell.rs:347`, `param_menu.rs:513`, `steps/bus.rs:220` |
| The buttons that offer to end it | `missing.rs:578`, `camera_aim.rs:59`, `golive.rs:349`, `looks_wrong.rs:474`, `shell_chrome.rs:149` |
| The command palette | `command_bus.rs:495`, actor `Palette` |

Closed:

| Way | Where |
| --- | --- |
| A phone's switch in every role, OSC, MIDI, a rule's or a wall button's value | `control.rs:83`, `editor_ops.rs:296` |
| Rules, lab, MCP, AI, companion, phone and `Actor::Shortcut` as a command | `held_black.rs:150` |
| Dock, room shortcut | `control_room_ext.rs:178`, `shortcuts.rs:282` |
| A cue, Undo, a recovered draft | they write the show; `stage.rs:331` and `outputs.rs:371` do not ask it |
| Playlist | `playlist.rs:446` adopts before the show is put on the wall, before its first cue |
| Party, both ways | `new_show/party.rs:100` and `:201` |
| Open, New, room, demo, First light, lab | `opening.rs:274`, `mod.rs:688` and `:745`, `frame_actions.rs:807` and `:848`, `first_light.rs:334`, `lab/act.rs:83`, `lab/rig.rs:113` |

A refused MIDI button leaves "Only somebody at this computer can bring the light back" on the status line. It does not say that a MIDI button does not count, which its owner may expect.

**What can be heard while it is held.**

| Sound | |
| --- | --- |
| Songs, a rule's or a restart's cue too | silent: `music.rs:481`, before the player's tick at `:559` |
| The ambient scene | silent: `ambient.rs:421` |
| Films | silent: no sound is ever taken from one (`video/mod.rs:116`, `-an`) |
| Companion | silent: `companion.rs:323`, `:334`, `:786`; stopped at `companion_runtime.rs:64` |
| Built-in game; game sounds over OSC | silent: `editor/shortcuts.rs:211`; `game_dev.rs:475` |
| Chimes, timers, countdown pins, one-shot sounds | silent: `room_audio.rs:444` makes the gain 0 |
| Notifications | make no sound; the banner is held back at `notify.rs:729` |
| Wall loops | **open in one case**, below |
| A phone's speaker knock, bell walk and test chime; previews and speaker tests in lumap | heard, but only when a person asks: `phones.rs:336`, `:402`, `room_audio.rs:526`, `:556` |

- **The open one.** Everything but the songs and the ambient scene asks the show's Blackout and not the held black. A cue that carries Blackout off (an older or hand-written file; lumap stores none) writes it off on every frame of the second half of its fade (`music.rs:520`), and `keep_wall_loops_in_step` (`ambient.rs`) runs in the same `tick_show`, before `whose_hands` puts Blackout back. Outside a live show the wall loops are then audible for that half fade, and a rule or OSC can send the cue. In a live show `show_running` keeps them silent but for the last frame of the fade. The cure is for `effective_audio_env` to ask `wall_held_black` too.
- **What a crash leaves behind.** Not after a power cut. A web page's browser stays open and plays on, and by reading a song or loop on the fallback `ffplay` (one for each, no pipe to lumap: `audio/player.rs:206`) does too. Neither was tried.
- The companion, game and room gates rest on the show's Blackout being kept on. A merge that lets sound play under Blackout (live keys) must give each of them `wall_held_black()`.

**The first frame.** `LumapApp::new` can go live and list windows, and starts no sound (`Jukebox::play` only notes the place). `wake_in_the_dark` follows it at `mod.rs:222`, inside the creator, and is the only start (`main.rs:346`). Projector windows are made only at `frame.rs:820`. Fails open:
- a settings folder that is not there yet (a network profile not mounted): `NotFound`, so not held, and nothing says so;
- no settings folder at all: only the log says so;
- the last mark could not be written: said on the laptop before the stop, not after it.

A folder that is there and may not be read is held.

**As compiler.** Nothing found that would not compile. `LumapApp::frame` has 100 lines of code and `run` 98: under the limit. The new tests for Undo, the recovered draft, the dock, the party, the sound and the close can each fail if their guard is taken out. Most likely to fail: the `nothing_owed` closure in `mod.rs`, the guarded or-pattern in `Keeper::keep`, the `RemoteCommand::Dock` comparison in `state/held_black_tests.rs`.

**Changed here, words only.** The status line and the question that offer a second X now say the wall starts dark next time, with their test and two guide pages; the guide no longer says that nothing at all is heard; two comments on `SETTLE` and `keep` said a removal waits 2 s after the lift, where it waits 2 s after the last write. `cargo xtask docs` is owed.
