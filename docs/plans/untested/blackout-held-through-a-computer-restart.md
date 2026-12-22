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
- Go live, close lumap with its X, start it: lit, no line.
- While held: Blackout off from the phone, from OSC and from a MIDI button. The wall stays black and the phone's switch goes back.
- Edit the time in `held-black.toml` to days ago: the question and both answers.
- Save while held, and open the file on another computer: not blacked out.

## To check on the real rig
- A real restart of Windows and a real power cut with *Keep the room running* on: no frame of picture before the black, on every projector.
- Shut Windows down normally with a live show: Windows is expected to end lumap without closing its window, so the mark stays. If it closes the window instead, the next start is lit.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)
- **A choice for the owner:** a room that starts with Windows is always live, so every power cut or Windows update now leaves it black until somebody presses `B` at the computer. The task's rule says so ("or while a show was live"); the to-do speaks of Blackout only. To hold for Blackout only, return `None` for `show_mode` in `black_after_a_stop` and drop the `r.show` arm in `Held::at_start`.
- Ways the wall could still light by itself after a restart, open: the mark could not be written (a full disk, no settings folder: only the log says so); lumap died within the first frame of a show or within the 2 s before a change is written (the older mark still holds then); something closed the window in the ordinary way (a system logging out, an update being installed), which counts as closed by hand; another lumap with its own `LUMAP_CONFIG_DIR`, or another program, on the same projector; the desktop shows until the projector window opens.
- Ways closed: OSC, MIDI, phone and dock, shortcuts, rules, AI and lab, cues and follow-ons, the playlist's next show, a party, Undo, a recovered autosave, and a second stop while held.
- Not only a person's Blackout is kept: one that a rule or a desk put on is held as well.
- A `B` pressed right after the lab or a phone used the pointer is refused as theirs, and the status line says so.
- `held_black_tests.rs` (app): the labels are looked up by their whole text; `B` waits 0.4 s for the 0.3 s guard of `blackout_key`; the third test expects the start page to stay up with `panels.home` set.
- `LumapApp::frame` is at the 100 lines clippy allows, by counting. `command_bus.rs` is at exactly 1000 lines, as before.
- The music is muted while the wall is held, as Blackout does today, although D3 says it plays on.

## Left on the to-do
- Build, run, review by a second agent, the rig checks above, and the owner's answer about rooms that start with Windows.
