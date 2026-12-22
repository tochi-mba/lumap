# lab-pause-really-pauses-and-mcp-keys-stay: Pause stops every program at once, and an AI's key stays until it is revoked

Written by reading only: nothing here was compiled or run.

What Pause does to each thing a program can do. "Dropped" means answered `423` (lab) or
`isError` (MCP) and never run on Resume.

| What | New while paused | Waiting or under way when Pause is pressed |
| --- | --- | --- |
| Every `POST /lab/act` action (`open` to `illusion_viewpoint`, all of them, `recording` and `go_live` included) | refused | the rest of the list is dropped; the answer names the step |
| `scan`, `align_check`, `scan_closer`, `across_room`, `realign` | refused | the lab's scan is cancelled, the check or close-up stops, the wall is given back |
| `show_pattern`, `preview`, `preview_clip`, `schedule_preview`, `projector_check`, `outline_check`, `closeup`, `glare_check`, `proof` | refused | dropped, the pattern leaves the wall |
| `POST /lab/ui` (clicks, keys, typing) | refused | queued events are thrown away; a held button comes up without a click |
| `GET /lab/camera.png`, `GET /lab/camera/drift`, `GET /lab/vision/camera.png` and `spot.png`, the companion's view when it is the live camera | refused (new) | dropped, the lab's camera hold ends |
| `recording` started by the lab | refused | stopped, the film is kept; one that waits for the film before it is dropped |
| `locate_controller` | refused | dropped, its beacon goes off |
| Screenshots, widget tree, state, scans, logs, rig, activity, frame lint, vision reads | answered | answered |
| MCP command and companion tools | refused | dropped and answered |
| lumap's own Co-Pilot | its commands are refused; a question is answered | the run ends, its card, steps and questions are dropped |
| MCP `tools/list`, reads, `lumap_preview` (tries without running) | answered | answered |

Left as they are: edits already made, a cue, game, show or ambient scene already started,
projector windows already open.

## Files changed

- `crates/lumap-app/src/editor/lab/pause.rs` (new), `lab/{mod,act,activity,plugin,progress,rig}.rs`,
  `frame.rs` (the one call), `live.rs`, `scan/closer/mod.rs`
- `crates/lumap-app/src/editor/panels/{lab_pill,show_mode,command_palette}.rs`,
  `panels/steps/companion_connect.rs`
- `crates/lumap-control/src/web/mcp_gate.rs` (new), `web/{auth,batch7_routes,mcp_route,mod}.rs`,
  `mcp.rs`, `lab/mod.rs`
- `crates/lumap-session/src/state/private_here/mcp_keys.rs` (new), `state/private_here.rs`,
  `this_computer.rs`, `state/control.rs` (one line in `set_remote_port_in`)
- `docs/developers/{lab,mcp,companion}.md`, `docs/interactive/co-pilot.md`, `CHANGELOG.md`. The
  generated pages under `site/docs` are stale until `cargo xtask docs` is run.

## Tests written (name, and the exact command that runs them)

`cargo test -p lumap-app lab_pause_tests`

- `pause_in_the_middle_of_a_list_drops_the_rest_for_good`: project, recorder, pattern and windows
  after Pause, Resume and five minutes. Without the change the list runs on.
- `pause_ends_a_photo_and_refuses_the_next_and_keeps_a_persons_camera`: photos were let through.
- `a_running_show_has_the_pill_and_pause_works_there`: show mode had no pill.
- `the_pill_pauses_and_revokes_an_ai_app_that_comes_in_over_mcp`: MCP had neither.

`cargo test -p lumap-app pause_between_press_and_release_clicks_nothing`: without `stop_now` the
release is a click (the test's first round shows that it is one).

`cargo test -p lumap-control mcp_key_tests`

- `while_paused_an_ai_may_read_and_changes_nothing_then_or_later`
- `what_an_ai_sent_before_pause_is_dropped_and_answered`
- `a_revoked_key_is_refused_with_what_it_sent_and_the_others_go_on`

`cargo test -p lumap-session mcp_keys`

- `a_key_is_the_same_after_a_restart_and_is_in_no_show`
- `a_revoked_key_stays_dead_after_a_restart_and_the_others_live`
- `a_damaged_or_shared_key_in_the_file_is_never_used`

## To check by hand in the app

- With `lumap --lab`, send a list with a long wait, press **Pause the lab** on the pill: the
  answer names the step, and nothing more happens after **Resume**.
- Go live: the pill is in the show's bar, its card opens inside the window and Pause works.
- Companion studio, Connect AI: a line and **Revoke key** for each key. Restart lumap: an AI set
  up before still gets in. Revoke: it gets `401`.

## To check on the real rig

- Pause during a lab scan, a close-up and a `show_pattern`: the pattern leaves the wall at once.
- Pause while a recording the lab started runs: it stops and the film plays.
- Pause during a lab photo: the phone camera is let go after its usual time.

## Least sure of (...)

- A recording the lab started is stopped by Pause, with the film kept. How it starts (D2) is
  untouched.
- A check a person pressed that runs through the same lab code (close-up, glare, proof) goes on
  and may be started while paused (fixed in the second reading).
- Not stopped, as decided: phones, and a program with a phone link's token on the HTTP companion API.
- Actions with no wait between them all run in one frame, so Pause cannot come between them.
- A proof run dropped half way leaves the cue it had gone to.
- A kept key lives longer than one that was new at each start. It is in `this-computer.toml`
  (owner only), never in a show, a log line or an answer, but still in the argv and URL of the
  copied set-up.
- If the settings file cannot be written, a revoked key is back after a restart; the status line
  and an error card say so and what to do. A second lumap window keeps the old key until its remote starts again.
- A held button is let up without a click by moving the mouse 12 points away and back, which
  relies on egui's rule of 6 points.
- The pause tests clear `open_outputs` before they click, because the harness draws the
  projector's window over the panels.

## Left on the to-do

- **End**, a title that names the assistant, and assistants listed by their own names.
- The key out of argv and the URL (secrets-leave-the-show-file-and-the-rules-panel).

## Second reading 2026-12-22

By reading only: nothing was compiled or run.

### Fixed

1. **The camera could still be opened while paused.** `GET /lab/vision/camera.png` (and `spot.png`)
   and the companion's view in *live camera* mode call `CameraHub::latest`, which opens the camera.
   All answer `423` now. An MCP call no longer asks for a new companion picture while paused
   (`mcp_route::respond`); `companion_view` gives the last one there was.
2. **A recording could start after Pause.** One the lab asked for while the film before it was being
   finished waited in `live.record_next` and began by itself, paused or not. It is dropped
   (`LabUiState::recording_next`); one that a person or the show has waiting is kept.
3. **Pause undid a person's work.** The editor's own Close-up, Check glare, Proof sheet and *Apply
   fix* go through `lab.submit`. They use `submit_from_screen` now, which marks the request
   `Pending::by_person` unless the lab pressed the button; Pause neither drops nor refuses those.
4. **A revoked key could come back in the same run.** When the file could not be written, the book in
   memory kept the old key, and turning the remote off and on put it back. The revocation is an
   `answer` now: held in memory, written with the next change that can be. The person gets an error
   card as well, with what to do.
5. **Resume took any click.** In the pill and the command palette it now refuses the lab and a phone's
   trackpad or keyboard (`refuse_all_but_a_person`). Pausing is open to all of them.

Tests added: `what_a_person_asked_for_goes_on_and_may_start_while_the_lab_is_paused`,
`a_recording_the_lab_has_waiting_is_dropped_and_a_persons_is_not`,
`a_revoked_key_stays_dead_when_it_cannot_be_written_and_is_written_later`; two assertions in
`activity_route_and_is_mutating_classification` and `while_paused_an_ai_may_read_...`.

### Checked

- **The gates.** Lab: `LabCore::handle`, one place, before anything runs; every `Action` comes in as
  `LabRequest::Act`, which is refused whole. MCP: `McpGate::take`, reached from the one caller of
  `mcp_route::respond`; the preview tool passes through it too and runs nothing. An MCP key opens no
  other route (`resolve_caller_at`). Refusals are answered at once: `423`, or `isError` with "Paused at
  the editor".
- **Dropped, not queued.** Lab waits, the preview queue, typed input and the MCP queue are emptied.
  What `Wait::Busy` hands back to the inbox, and what the server took meanwhile, meets the gate in
  the next frame. MCP does not use the OSC queue. An action list stops at its next wait.
- **Who can resume.** `paused` is set false in two places, the pill and the palette. No OSC, MIDI,
  rule, phone route, lab action or MCP tool reaches it.
- **The key.** In the clear in `this-computer.toml` in the settings folder, written by
  `platform::write_owner_only`. A hash will not do: *Copy set-up* shows the key again after a restart.
  `Debug` of `ThisComputer` leaves it out. No log line, status, error, show file or phone state holds
  it. Compared with `ct_eq`. It is in argv and `?token=` of the copied set-up (`mcp_config.rs`).
- **What the unchanged-after-Resume test compares**: the master level, that there are no cues, no
  recorder ask or film, no pattern and no open window. Not the whole project.

### Not decided by reading

- With a phone link's token a program can still do all that link's role may, up to cues, levels,
  Blackout and the companion for the full link. Decided: left as it is.
- A countdown that a program's GO began goes on. `lab_scan` stays true after the lab's scan is done,
  so Pause can also end a reveal a person then plays again (a few seconds of picture).

### Where it meets secrets-leave-the-show-file-and-the-rules-panel

Both keep their keys in `this-computer.toml` through `Here::change`, which reads the file again under
its lock and changes only its own part, so neither drops the other's. That change adds `hook_keys` and
`shortcut_keys` inside each show's entry, this one `mcp_keys` at the top. The lane must check:

- `this_computer.rs`: all three fields are there, each with `skip_serializing_if`, and `Debug` of
  `ThisComputer` and `ShowHere` prints none of them. The head comment names both.
- `private_here.rs`: both `mod keys;` and `mod mcp_keys;`, and both `pub use` lines.
- `control.rs`, `set_remote_port_in`: `keep_uploads_in` before the bind, `bring_mcp_keys_back` after
  `self.remote = Some(server)`.
- Its tests that expect an empty or missing file still hold: this change writes the file when a remote
  starts on a port.
- As it stands it does not touch `mcp_config.rs`, so the key stays in argv and in the URL after both.

### For the lane

Run first:

```
cargo check -p lumap-control -p lumap-session -p lumap-app --all-targets
cargo test -p lumap-control mcp_key_tests
cargo test -p lumap-control activity_route
cargo test -p lumap-session mcp_keys
cargo test -p lumap-app lab_pause_tests
cargo test -p lumap-app lab_pill_tests
```

Most likely to fail to compile: `lab/pause.rs` (`stop_everything`'s moves out of `Wait`),
`private_here/mcp_keys.rs` (`remote` borrowed beside `self.here`), `web/mcp_gate.rs` (who may see
`McpGate`). `web/mod.rs` is at 999 lines: one more is all it takes.

### The lead's decisions after the second reading

By reading only: nothing was compiled or run.

- **A pause outlives a restart.** `programs_paused` stands beside the keys in `this-computer.toml`,
  written in the frame Pause or Resume is pressed, and again every 3 seconds without waiting while
  it cannot be (an error card says so). lumap starts paused when it is set. It also starts paused
  when the file is there and cannot be read, or made no sense: whether an AI key exists stands in
  that same file, so it cannot be asked. The pill's card says which of the two it was. The MCP gate
  is closed as the remote starts, before an old key is put back.
- **The Co-Pilot is paused.** Its commands reach the editor in one place,
  `AssistantState::service_tools`. The one other thing it does is `save_note`, on the run's own
  thread after a yes to its card: Pause ends the run, and no yes is taken while paused.
- **Phones are left alone.** The pill's card and hover text, and three guide pages, say so and name
  *Stop remote* and *Remove*.
- **The pill is on home and in first light**: the same widget, from one more place in `frame.rs`.

Tests: `cargo test -p lumap-session mcp_keys` (`a_pause_outlives_a_restart_and_an_ai_is_refused_from_the_start`,
`a_file_that_cannot_be_read_or_made_no_sense_starts_paused`), `cargo test -p lumap-session assistant_pause`,
`cargo test -p lumap-app lab_pause_tests` (four new at its end). The pause tests have a settings
folder of their own now: with the shared one, a Pause in one test would start the others paused.

By hand: pause, end lumap from the task manager, start it: the pill says *paused* and why. Ask the
Co-Pilot for a change, press Pause while it works: its panel says that you paused it.

### For the last reader

Mine, so not yet read by anybody else: `eeb279af`, and the commit with the subject "the lead's
decisions after the second reading". Lines are as of that commit.

- `lumap-app/src/editor/lab/pause.rs`: `paused_as_left` and `keep_pause` 26-68, the error card for a
  key 74-77, `keep_programs_paused` 88-97, kept waits 127-130, `by_person` 192-214, the waiting
  recording in `give_back` 234-240
- `lab/mod.rs`: `submit_from_screen` 269-278, the gate 377-378. `lab/activity.rs` 43-46, 77-78, 239.
  `lab/act.rs` 449, 453. `lab/images/mod.rs` 704-709. `live_gamepad.rs` 346-375
- `copilot.rs` 27-28, `frame.rs` 790-792, `editor/mod.rs` 468
- `panels/lab_pill.rs`: `PHONES_GO_ON` and `strip` 11-36, words 75-78 and 121-130, Resume 107-110.
  `panels/command_palette.rs` 604-608, `panels/assistant.rs` 250-259
- `lumap-control/src/lab/mod.rs` 404-414, 693-712. `web/mcp_gate.rs` 157-161, `web/mcp_route.rs` 93-100
- `lumap-session/src/assistant_pause.rs` (all), `assistant.rs` 359-360, 666-669, 797-799
- `state/private_here/mcp_keys.rs` 11-59, 64-69, 93-107, `store.rs` 134, `this_computer.rs` 147-150

Three ways it could still be wrong:

1. **What the Co-Pilot or a program already started.** Only steps are stopped. A scan the Co-Pilot
   began goes on using the wall, and a note whose card got its yes just before Pause may still be
   written by the run's thread.
2. **Two lumap windows share one note.** Resume in one writes "not paused" while the other still is:
   if that one restarts, it starts unpaused. A pause in one does not reach the other either.
3. **Who asked.** `submit_from_screen` calls a request a person's unless the lab made the last input.
   If a program's click and the button's effect are frames apart with a person's input between
   them, its request counts as the person's and goes past Pause.

## Last reading 2026-12-22

By reading only: nothing was compiled or run. No code was changed.

**STOP.** Two faults in behaviour that the sections above do not name. Both go to a builder who
writes the failing test first.

1. **An AI still gets new camera pictures of the room after Pause.** `mcp_route::respond` no longer
   asks for a picture while paused, but `live.rs` `tick_camera` (777-800) never looks at Pause. It
   makes the companion's view for 15 s after the last request (`recent_view_request(15)` in
   `companion_view.rs`), up to twice a second, and with the view on *live camera* it takes each one
   through `CameraHub::latest`. An AI that called over MCP just before Pause can call
   `companion_view` while paused and is given pictures taken after it. With a phone, or a program
   with a phone link's token, reading `/api/companion/view.png`, this has no end: both read the same
   picture. So "the last picture there was" (above, `docs/developers/mcp.md`, the comment in
   `mcp_route.rs`) is not true yet. `while_paused_an_ai_may_read_...` misses it: no call comes
   before its Pause. Test wanted: live camera view, one MCP call, Pause, a new camera frame, and
   `companion_view` must not hold it; again with a phone reading the view.
2. **What is under way waits for the disk before it stops.** `keep_programs_paused` (`pause.rs`
   72-103) shuts the MCP gate, then writes the note (`keep_pause`, line 96), and only then calls
   `stop_everything` (line 101), all on the draw thread. A lock another lumap holds costs up to 2 s
   (`LOCK_WAIT`); a write also waits for `sync_all`; a disk that does not answer has no limit. Until
   then the program's pattern stays on the wall and its recording films on. The retry every 3 s
   does not wait for the lock, but reads and writes on the draw thread too. A revoke in the same
   frame writes even before the MCP gate shuts. Wanted: stop first, and write where no frame waits.
   Test: hold the lock file, press Pause, and the pattern is gone before the note is tried.

What was read and found to hold:

- **Starts paused.** A missing file is not paused; one that is there and cannot be read, or made no
  sense, is. The note is written in `keep_pause` alone, from `lab.paused`, which only the pill and
  the palette set to false.
- **Two windows.** Only a person's own Resume in one window lets the other start unpaused. No lab
  action or MCP tool starts a lumap or presses Resume. It can wait on the to-do, which does not
  name the restart yet.
- **The Co-Pilot.** Commands reach the editor through `service_tools` alone. What it may do while
  paused is `lumap_query`, `preflight_check` and `hand_over` (whose yes is refused). None attaches
  a picture: `BusTools` always answers with `attachment: None`. The scan it started and
  `lumap assistant` are on the to-do, (3) and (4).
- **Who resumes.** `LabPlugin::input_hook` marks a frame as the lab's when the lab's events are in
  it or came after a person's last press. A click or Enter counts in the frame its event comes in,
  so the lab's is refused, also with a person's input in the same frame. A person's press in a
  later frame counts as theirs; the lab can wait for one and cannot make one. Input another
  program sends through the operating system looks like a person's.
- **The gates.** Every lab request goes through `LabCore::handle`, every MCP call through
  `McpGate::take`. The way round them for the camera is fault 1.
- **The key.** `McpGate`, `Held` and `Key` have no `Debug`, that of `ThisComputer` leaves the keys
  out, and no log line, status or phone state was found with one. It is still in argv and `?token=`
  of the copied set-up, and in `this-computer.bad.toml` when the file made no sense. The Revoke
  card does not say that another open window still takes the old key; the to-do does, (2).
- **Lengths.** `web/mod.rs` 999, `panels/mod.rs` 997, `assistant.rs` 990. The limit is 1000 and
  1000 passes.
- **As the compiler:** nothing found that certainly fails.
