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
- `consume_press` trusts egui's `repeat` flag. For `B` a bounce is answered in `blackout_key.rs`.
- The confirm-delete sheet is drawn only by Perform's show step.
- `a_show_started_from_elsewhere...` opens projector windows, which the harness draws inside the
  editor; they may take a key the test means for the editor.
- The phone part of the OSC test sends raw HTTP and assumes the owner's token may set a parameter.

## Left on the to-do

- B in a focused text box is a letter outside a live show. Live it is Blackout (second reading).
- With a built-in game running, Space launches the game and is not GO, as before.
- Enter, first focus, focus on close, Tab and the announced title of the seven sheets.
- The example show has `go_guard = 0.3` too now, as `lumap new` writes it (second reading).

## Second reading 2026-12-22

Read only: nothing was built or run except `rustfmt --check` on the files touched. egui, egui-winit
and egui_kittest 0.37.0 were read in the cargo registry for what the keys really do.

### Found and fixed

1. **B was dead live whenever anything had the keyboard, a button included.** `typing` is
   `egui_wants_keyboard_input()`, which is true of any focused widget. Ways to get there live: Tab;
   the number beside *Master*, *Music level* and *Ambient level* once clicked; *End the party now?*,
   which gives *Not yet* the keyboard; and closing Help, which gives focus back to the box that had
   it last. B is now read first in a live show, before every early return, and its letter is not
   typed. No box for words was found on the live console, only numbers.
2. **B, GO and Escape were dead live while `panels.home` was set.** Nothing in
   `enter_show_mode` or `Command::GoLive` clears it, so a show started from outside with the start
   page up drew the live console and took the start page's keys. That branch is now `home && !live`.
3. **B did nothing with the detached Practice wall window in front** (`wall_sim.rs`). It does live.
4. Three sheet tests would have failed: the delete question, the unused scans and the earlier
   versions focus their safe button, so the helper's Space pressed it and closed the sheet. The
   helper leaves Space out when something is focused.
5. The `C` test looked for *Cue name* in the Storyboard, which has none: it opens the cue list.
6. The projector Space test dropped a `TexturesDelta` that was not cleared, which panics in debug.
7. The example show has `go_guard = 0.3`. Two tests added in `live_safety_tests.rs` for 1 and 2.
   Nothing tests 3.

### The questions, one by one

1. B live: a dialog, a menu, a drag, a projector window in front, a running game and hands
   switched off do not stop it, by reading. A relaunched show goes live before its first frame and
   takes the same path; whether Windows gives the new window focus cannot be read. Still not
   reachable: another program or a native file window in front (*Open a setlist* opens one live).
   The guide says so.
2. Twice from one press: there is no latch of lumap's own. egui sets `repeat` from its set of keys
   that are down, for each window. Two windows never get the same key event. A key that bounces,
   and B held while the focus moves to another lumap window, are answered by the rule below.
3. Stuck: egui clears that set when a window loses focus, minimising included, and a dialog inside
   the window does not take key-ups away. A key-up lost with the focus kept (a macro tool that sends
   only key-downs) would leave B dead until its next key-up or a change of focus, not a restart.
4. Editor UI on the projector, or focus taken from it: nothing in the diff draws in an output window
   or sends a focus command.
5. GO: once for each press, and the guard holds a second within its time. With a box or button
   focused Space is not GO: it types, or presses that button, which can be a destructive one if
   somebody tabbed to it. With nothing focused, Space behind *A show is running* is GO and answers
   nothing. With a game running Space is the game's.
6. The guard: `#[serde(default)]` is 0 and `Project::default()` is still 0, so an old file keeps
   none and saves none. 0.3 is written by `Project::new_show`, the starting demo and `lumap new`.
7. The owner's decisions: this change contradicts none and carries out none. The code still differs
   from D3 in ways that were there before: M switches only the ambient sound and saves it in the
   show, Blackout takes the music down (`sync_music_mute`), and R restarts a game at once.
9. The two doubted tests: the editor reads its keys before the embedded projector windows are drawn,
   so B and Escape reach it. The phone request matches the ones in `lumap-control`'s `web/tests.rs`;
   its Host header is now the real address. The other new tests send keys through `LumapApp::frame`,
   except the projector Space test, which calls `projector_go` alone, so no test proves
   `outputs.rs` calls it. *B in a text box is a letter* passes without the change: it is a guard.

### The lead's rule for a key that bounces

- In a live show `B` darkens at once, whatever came before. A `B` that would bring the light back is
  ignored for 0.3 s after the wall went dark, by whatever darkened it.
- 0.3 s alone does not cover a key held for longer while the focus moves to another lumap window,
  so a press that follows one whose key-up never came does not bring the light back either. The
  key-up Windows sends to a window that loses the focus is not counted as one. The cost: after `B`
  is let go in another program, the next `B` may be ignored once when it would lift a blackout.
- It lives in `crates/lumap-app/src/editor/blackout_key.rs` (`heed`), which the editor's window, the
  projector windows and the Practice wall window call. What it remembers is in egui's own memory,
  not in the show. The time is `editor.sources.time()`, which its tests set.
- Paths. Through `heed`, so held: `B` in those three windows, and a `B` the lab sends as a key.
  Not held: a phone, OSC, MIDI and a rule (`Editor::dispatch`, `SetParam`, `handle_control`); the
  Blackout buttons (`toggle_blackout` or the command bus); a home shortcut (`toggle_blackout`,
  after its own cooldown, which is older than this). Outside a live show nothing is held.
- Not covered by a test: that the projector and Practice wall windows call `heed`. The window test
  draws `heed` alone in a second window.
- Two limits stay: with another program or a native file window in front no key reaches lumap; and
  while a button has the keyboard, Space presses that button and is not GO.

### Escape: how this joins the uncommitted change in the main checkout

That change puts "an open menu or list closes first" at the top of `if k.escape`. Keep both blocks,
this branch's first:

```rust
        if sheet {
            // Nothing behind a sheet answers a key: Delete, Space, R and M are for the sheet or
            // for nobody.
            return;
        }
        if k.escape {
            // An open menu or list is on top of everything else. `read_keys` took the key, so
            // egui never sees it and would leave the menu open.
            if egui::Popup::is_any_open(ctx) {
                egui::Popup::close_all(ctx);
                return;
            }
            if panels::dialogs::help_topics::is_sheet_open(ctx) {
                // ... unchanged from here
```

The order a person sees is still menu, sheet, dialog, show. With a sheet open `read_keys` leaves
Escape alone, so egui closes a list inside the sheet itself, and `Modal::should_close` refuses while
a popup is open; the next Escape closes the sheet. The live Blackout block stays above both, so a
menu closing in the same frame cannot swallow B. In a live show an Escape that closes a menu does
not count towards the two that leave.

### For the lane

Run first, then the longer command above:

```
cargo check -p lumap-app --all-features --all-targets
WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/blackout_key|live_safety|sheet_keys|scan_again|live_space_b|shortcut|projector_window|hold_the_keys|holds_the_keys|film_kit/)'
cargo xtask docs
```

`cargo xtask docs` is needed: the Markdown changed and `site/docs` was not made again.

Most likely to fail to compile: `blackout_key.rs` (the closure in `heed` changes `heard` while it
reads the events, and the tests' `run_ui` borrows `self.editor` beside `self.ctx`); `heed` called
inside the window closure in `outputs.rs`; `consume_press` in `shortcuts.rs` (the pattern inside
`retain`). Most likely to fail when run: the number box test, which finds
the box as a `SpinButton` called *Master*.
