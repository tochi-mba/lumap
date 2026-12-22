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
| `GET /lab/camera.png`, `GET /lab/camera/drift` | refused (new) | dropped, the lab's camera hold ends |
| `recording` started by the lab | refused | stopped, the film is kept |
| `locate_controller` | refused | dropped, its beacon goes off |
| Screenshots, widget tree, state, scans, logs, rig, activity, frame lint, vision reads | answered | answered |
| MCP command and companion tools | refused | dropped and answered |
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
- A check a person pressed that runs through the same lab code (close-up, glare, proof) is
  dropped by Pause too, and refused while paused.
- Not stopped: a program with a phone link's token on the HTTP companion API, and lumap's own
  Co-Pilot. Both count as something else than the lab today.
- Actions with no wait between them all run in one frame, so Pause cannot come between them.
- A proof run dropped half way leaves the cue it had gone to.
- A kept key lives longer than one that was new at each start. It is in `this-computer.toml`
  (owner only), never in a show, a log line or an answer, but still in the argv and URL of the
  copied set-up.
- If the settings file cannot be written, a revoked key is back after a restart; the status line
  says so. A second lumap window keeps the old key until its remote starts again.
- A held button is let up without a click by moving the mouse 12 points away and back, which
  relies on egui's rule of 6 points.
- The pill is not drawn on the home and first-light screens.
- The pause tests clear `open_outputs` before they click, because the harness draws the
  projector's window over the panels.

## Left on the to-do

- **End**, a title that names the assistant, and assistants listed by their own names.
- The key out of argv and the URL (secrets-leave-the-show-file-and-the-rules-panel).
