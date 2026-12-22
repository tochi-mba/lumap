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
