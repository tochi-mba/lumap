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
  not in the show. The time is real time since the third reading (it was the show clock).
- Paths. Through `heed`, so held: `B` in those three windows, and a `B` the lab sends as a key.
  Not held: a phone, OSC, MIDI and a rule (`Editor::dispatch`, `SetParam`, `handle_control`); the
  Blackout buttons (`toggle_blackout` or the command bus); a home shortcut (`toggle_blackout`,
  after its own cooldown, which is older than this). Outside a live show nothing is held.
- Not covered by a test: that the projector and Practice wall windows call `heed`. The window test
  draws `heed` alone in a second window.
- Two limits stay: with another program or a native file window in front no key reaches lumap; and
  while a button has the keyboard, Space presses that button and is not GO.

### Escape: how this joins the uncommitted change in the main checkout

Replaced by "The merged text of `shortcuts.rs`" in the third reading, at the end of this file.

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

## Third reading 2026-12-22

Read only: nothing was compiled or run except `rustfmt --check` and a trial `git merge-file`. egui,
egui-winit and egui_kittest 0.37.0 and winit 0.30 were read in the cargo registry.

### Found and fixed

1. **The 0.3 s ran on the show clock, which can stand still.** `AvSync::held_source_time` freezes
   `sources.time()` while a film or a song is waited for: up to 2 s after GO, up to 8 s in a stall. A
   wall darkened then could not be lit with `B` until the wait ended. `heed` now takes the frame's
   `Instant`. The test helper `later` really waits 0.4 s, as moving the show clock no longer counts.
2. **Two presses in one slow frame, on a dark wall, ended lit.** Taken one by one the first lifts and
   the second darkens, so by the rule it stays dark. Now it does.
3. **A held key let go in the first frame of the window that took the focus lifted the blackout**: the
   key-up later in that frame wiped out that the key was down. It is now asked at the press.

### Which focused widgets stop B

`typing` is `egui_wants_keyboard_input()`, which is `memory.focused().is_some()`: any focused widget.
No egui widget takes a `B` out of the events (a button only looks for Space and Enter, a slider and a
number box take arrows, a modal takes Escape, `TextEdit` reads without removing). What stops it is
`read_keys`, which returns early.

| Window | Before this branch | On this branch, live |
|---|---|---|
| Editor | dead with **any** focused widget: button, switch, slider, checkbox, combo box, number box, selectable label, link, text field | none stops it |
| Projector | none stopped it (`consume_key`, focus not asked) | none stops it |
| Practice wall, own window | `B` was never read there, focus or not | none stops it |

Outside a live show nothing changed: a focused widget still keeps `B`.

**Text fields a person can reach live: two**, *Spot name* and *Placement reminder* in *Save room
spot*. That dialog is not closed when a phone, OSC or a timer starts a show, and `live_frame` draws it
once Help or the closing question is opened. `B` darkens there and its letter is not typed; left as it
was found: the lead keeps it so. Everything else that is typed in live is a number: *Master*, *Music level*,
*Ambient level*. Cue names are locked, and the film kit's boxes are closed when a show starts.

### The key-up that is never heard

- **It cannot delay or stop a darkening.** `held_on`, the 0.3 s and the two-presses rule meet in one
  branch of `heed`, taken only when `project.blackout` is true already. On a lit wall a
  fresh press darkens in the frame it arrives in, whatever is remembered.
- **Light can always be got back.** Normal case: a second `B`, 0.3 s or more after the wall went dark.
- **Key-up lost once** (B down, then Alt+Tab, let go in the other program): back in lumap the first
  `B` is taken for the held key and does nothing; its own key-up is heard, and the second `B` lifts.
- **Worst case 1, a tool that sends only key-downs:** `B` never lifts. *End blackout* on the live
  console does, at once, and so do a phone, OSC and MIDI; the tool's next `B` darkens again. With the
  closing question open, answer it first: it covers the button.
- **Worst case 2, `B` jammed or held down** with a lumap window in front: whatever lifts the blackout,
  the next repeat darkens again, so there is no light until the key is let go (one flash for each
  try, no strobe). Letting go and pressing once lifts. Another program in front stops it too.
- **A key that bounces on every press** ends dark on every press, by the lead's rule: use the button.

**The lead's decision: a `B` on a lit wall darkens, repeat or not, but for the repeats of the very
press that lifted the blackout.** So a long press that lifts stays lit, and a `B` held while somebody
presses *End blackout* darkens again. Ctrl+B is not Blackout, as before.

**"This press lifted it" (`Heard::lifting`) is not remembered for ever.** It only makes `heed` ignore
what egui calls a repeat; a fresh press darkens whatever is remembered. It is forgotten on any key-up
of `B`, a fresh press, any change of focus a lumap window hears, a wall that went dark, and 2 s without
a key-down (`LET_GO`; Windows waits 1 s at most before the first repeat).

- *Only key-downs ever:* press 1 darkens. Press 2 is a repeat, or fresh after a change of focus with
  the key still thought down: neither lifts. The lift is the button's, nothing is remembered, and the
  next key-down darkens.
- *The focus leaves and comes back with `B` held:* leaving forgets it, and egui forgets the key too, so
  the first key-down after coming back is a fresh press and darkens. The same in another lumap window.
- *The window that had the key is closed:* in any other window the first key-down is fresh.
- *What is left:* a tool that sends the key-up before the press that lifts and not the one after it,
  with the focus kept. Its next `B` is ignored if it comes within 2 s of the last one heard, and every
  one that does starts the 2 s again; after 2 s of silence `B` darkens. Nothing in the events tells
  this from a held key. A keyboard does not do it.

### Paths and state

Only `shortcuts.rs`, `outputs.rs` and `wall_sim.rs` call `heed`. A phone, OSC and MIDI go through
`handle_control`, rules through `dispatch` and `SetParam`, the buttons and home shortcuts through
`toggle_blackout`: none is held. `heed` keeps its state with `insert_temp`, which is never written to
disk; the show file holds `blackout` itself, as before.

Blackout does silence the songs (`toggle_blackout` and `/show/blackout` call `sync_music_mute`), where
decision D3 says they play on. Not changed; noted in `todo/keys-that-act-in-a-live-show.md`.

### The merged text of `shortcuts.rs`

**Git will not conflict**: one unchanged line stands between the two changes (tried with
`git merge-file`). What it makes is wrong all the same: its `return` drops a Space or F10 pressed in
the same frame, and outside a live show a `B`. Live, `B` is safe either way, as `heed` runs first.

After the merge, change `let k = ctx.input_mut(|i| read_keys(i, typing, game_active, sheet));` to
`let mut k = ...`, take the `is_any_open` block out of `if k.escape {`, and end with:

```rust
        if sheet {
            // Nothing behind a sheet answers a key: Delete, Space, R and M are for the sheet or
            // for nobody.
            return;
        }
        if k.escape && egui::Popup::is_any_open(ctx) {
            // An open menu or list is on top of everything else. `read_keys` took the key, so
            // egui never sees it and would leave the menu open. Only the Escape is used up: a B,
            // Space or F10 of the same frame still counts.
            egui::Popup::close_all(ctx);
            k.escape = false;
        }
        if k.escape {
            if panels::dialogs::help_topics::is_sheet_open(ctx) {
                panels::dialogs::help_topics::close_sheet(ctx);
                restore_focus(ctx);
                return;
            }
            // ... unchanged from here
```

`an_escape_that_closes_a_menu_takes_no_other_key_of_its_frame_with_it` passes with this text and must
fail, at its GO, with the text git makes. An Escape that closes a *dialog* still drops a Space of its
frame, on this branch and before it; never a live `B`.

### Tests

- New in `blackout_key.rs`: the show clock that waits, the key-up never heard; two presses in one frame
  from dark, in the bounce test. New in `live_safety_tests.rs`: a button, slider, combo box, number box
  and checkbox focused; the shared frame above; a projector window and the Practice wall's own window,
  through `show_output_windows` and `show_wall_sim`, with egui's windows drawn as `hand_tests.rs` does.
- Each fails without the change it is for, by reading, with one exception: the projector window heard
  `B` before this branch too, so that test guards the call and shows no fault.
- The four places that wait (three in `live_safety_tests.rs`, one in `scan_again_tests.rs`) lost no
  assertion. They still press `B` twice and still want the light back.
- By hand still: real focus moving between real windows, with `B` held.

Most likely to fail to compile: the closures given to `darkens_with_focus_on`; the renderer closure in
`other_windows_hear_b`. Most likely to fail when run: the combo box and checkbox, found by role alone.

```
WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features --no-fail-fast -E 'test(/blackout_key|live_safety|scan_again|wall_sim/)'
```

### For the crew that draws focus on buttons in a live show

- **Where:** `LumapApp::handle_shortcuts` in `crates/lumap-app/src/editor/shortcuts.rs` calls
  `blackout_key::heed` (`crates/lumap-app/src/editor/blackout_key.rs`) when `show_mode` is on, before
  `read_keys` and every early return. `LumapApp::frame` (`frame.rs`) calls it before any panel is
  drawn, so no focused widget sees the key first. Keep that order.
- **Only `B` is read there.** Space (GO), `A`, `M`, `R`, `E`, `?` and Escape still go through
  `read_keys`, which gives them up while anything is focused. With a focused button Space presses that
  button and is not GO: a ring that leaves focus on buttons more often makes that more common.
- **Tests that press `B` with a control focused**, in `ui_tests/live_safety_tests.rs`:
  `blackout_darkens_live_whichever_kind_of_control_has_the_keyboard` (button, slider, combo box, number
  box, checkbox) and `blackout_works_live_while_a_button_or_a_number_box_has_the_keyboard`.

## The lead's reading 2026-12-22

Read `blackout_key.rs` as it stood at 72cc30e4, not built or run. One change: the press that
brought the light back excused its repeats for as long as they kept coming (each ignored repeat
started 2 s again), so after a key-up that was lost with the focus kept, `B` pressed faster than
every 2 s never darkened. The excuse is now counted from the lift and ends after 1.5 s
(`LONG_PRESS`), whatever is pressed: the worst case is a `B` that does not darken for a second
and a half after a lift whose key-up was lost, and a `B` really held that long darkens the wall
again (it fails towards dark). `LET_GO` and the sentences above about "2 s without a key-down"
are replaced by this. New test:
`a_key_up_that_was_lost_cannot_keep_the_key_from_darkening_however_fast_it_is_pressed`.
To check by hand: lift a blackout with a long press of about a second (stays lit), then hold
`B` for two seconds after lifting (goes dark again once, no flicker).


## The last reading 2026-12-22

By reading only; nothing compiled or run but `rustfmt --check` and a trial `git merge-file`. Read:
commit 705e2321, the whole of `heed`, and every test of `blackout_key.rs` event by event against it
and against egui 0.37.0, which writes `repeat` itself (`InputState::begin_pass`: a key-down of a key
not yet heard to come up). By that reading every one passes. The repeats at 3.0 to 3.3 s are repeats
to `heed` whatever `key()` says, 1.0 to 1.3 s after the lift. The press at 4.5 s is 2.5 s after it.
The new test fails without the change: each ignored press would start the 2 s again.

Changed, no behaviour:

- `heed`: the two arms of `if !*repeat { .. } else { .. }` changed places. Clippy's `if_not_else`
  (pedantic, `-D warnings`) refuses the old order, which 705e2321 made by turning `else if` into `else`.
- `a_held_key_blacks_out_once_goes_once_and_cannot_leave_the_show` (`live_safety_tests.rs`) held the `B`
  that lifts for 61 repeats, "two seconds", and wanted light. By the new rule two seconds end dark, and
  that test runs on real time, so it would pass or fail with the speed of the machine. Now 5 repeats:
  still an odd number, so a key that toggled on every repeat would end dark and fail it.
- The comment on the 4.5 s case, and `reference/shortcuts.md` ("counts as one press")
  with the text it is written from in `docs_reference.rs`.

Left, none stops it: with a key-up lost and the focus kept, `B` stays without effect for up to 1.5 s
after a lift, as the lead chose; the guide's "`B` darkens at once, always" leaves that case out.

The merged text of `shortcuts.rs` above is right for the lead's side as it stands uncommitted today:
git merges the two without a conflict and leaves the early `return` in, so the edit by hand is needed.
`let mut k` is needed (`k.escape = false`), `Shortcuts::escape` is a plain `bool`, no closure holds `k`,
and `Popup::is_any_open` and `Popup::close_all` take `&Context`.

Most likely to fail to compile: the closure in `heed` that changes `heard` and reads `now`; the tests'
`run_ui` closure; `heed` inside the window closure in `outputs.rs`.
