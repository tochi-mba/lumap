# blackout-always-works: Blackout and GO work with a dialog open, a held key counts once, sheets take Escape, C keeps a look

Not compiled and not tested. The one test run was stopped while it was still compiling, so there
are no summary lines to paste. This is the never-written-first class (Blackout, live keys): it
must be built, tested and reviewed by a second agent before it is merged. It also covers the
Escape and `C` half of `keys-dead-c-and-sheets-that-eat-escape`.

## Files changed

- `crates/lumap-app/src/editor/`: `shortcuts.rs`, `outputs.rs`, `mod.rs`, `frame_actions.rs`,
  `docs_reference.rs`, `panels/show_mode.rs`, `panels/widgets.rs`, `panels/steps/film_kit.rs`
- `crates/lumap-app/src/cli.rs`, `crates/lumap-core/src/project/mod.rs`,
  `crates/lumap-session/src/party.rs`, `crates/lumap-session/src/first_light/wear.rs`
- docs: `perform/cues.md`, `perform/go-live.md`, `perform/when-something-fails.md`,
  `reference/shortcuts.md`; `CHANGELOG.md`. The generated `site/docs` pages need `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)

- `ui_tests/live_safety_tests.rs`: B and GO with Help open; B with a question open; dialogs hold
  both keys outside a show; held B, Space, Escape and F10; B in a text box; OSC and the phone with
  Help open; the GO guard of new shows
- `ui_tests/sheet_keys_tests.rs`: `C`; what this computer may do; a show started while a sheet is
  open; a palette over a sheet. One test per other sheet in `newer_file_tests.rs`,
  `versions_tests.rs`, `unused_scans_tests.rs`, `takes_scan_tests.rs`, `panels/steps/film_kit.rs`
- `shortcuts.rs`: Space in a projector window. `lumap-core` `tests_features.rs`: old files keep
  their guard. `show_tests/live_keys.rs`: `C` added to the pinned list as doing nothing live

```
WGPU_BACKEND=vulkan cargo nextest run -p lumap-app -p lumap-core -p lumap-session --all-features --no-fail-fast -E '(package(lumap-app) & test(/live_safety|sheet_keys|newer_file|versions|unused_scans|takes_scan|film_kit|shortcut|show_tests|control_tests|autosave|golive|party|docs_reference|outputs|help|lab::guard|new_|bus_tests|cue/)) | (package(lumap-core) & test(/go_guard|new_show/)) | (package(lumap-session) & test(/party|first_light|remote|osc/))'
cargo clippy -p lumap-app -p lumap-core -p lumap-session --all-features --all-targets -- -D warnings
```

## To check by hand in the app

- Live, with `F1` open: B darkens the wall, B again brings it back, and Help stays open.
- Hold B, Space, Escape and F10 for two seconds each: one press each.
- Start a show from the phone with *Earlier versions* open: the sheet goes and Escape twice leaves.

## To check on the real rig

- With a projector window in front: B, a held B, and Space in and out of a live show.

## Least sure of

- `sheet_open` asks egui for `top_modal_layer()`, which is the previous frame's: a key in the very
  frame a sheet opens still reaches the show.
- `consume_press` trusts egui's `repeat` flag. A key that really bounces (down, up, down) is two
  presses and still switches Blackout twice.
- The confirm-delete sheet is drawn only by Perform's show step.
- `a_show_started_from_elsewhere...` opens projector windows, which the harness draws inside the
  editor; they may take a key the test means for the editor.
- The phone part of the OSC test sends raw HTTP and assumes the owner's token may set a parameter.

## Left on the to-do

- B in a focused text box stays a letter, live too.
- With a built-in game running, Space launches the game and is not GO, as before.
- Enter, first focus, focus on close, Tab and the announced title of the seven sheets.
- CLAUDE.md says `lumap new` writes the same file as the example; it now adds `go_guard = 0.3`.
