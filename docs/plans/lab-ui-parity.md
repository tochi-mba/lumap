# The lab, seen: lab actions and the editor's controls as one

Status: built, kept as the design record. The presenter, the activity list, the Lab pill and
the show-mode guard are in `crates/lumap-app/src/editor/lab/` (`presenter.rs`, `activity.rs`,
`guard.rs`, `plugin.rs`); [docs/lab.md](../developers/lab.md) is the reference for what the lab does today.
The inventories below describe the tree as it was when the plan was written (PR 29).

## Why

When Claude drives lumap through the lab, the owner watches the projector and the editor window.
Today the editor shows nothing of it: the state changes and the next frame draws the result. There
is no move to the step or the thing concerned, no sign of the button that would have been pressed,
no line saying what happened, and the undo step has no name. Some lab actions have no button at
all, and some buttons have no lab action. The goal is for the lab to act the way a person using the
app does, visibly, and for every lab action and every control to map to each other.

## What is there today

- **The lab runs before the UI.** `LumapApp::frame` → `tick_camera` → `tick_lab`
  (`editor/live.rs:617`) drains the server (`lab/mod.rs:177`). It runs an `act` list up to its
  first `wait`, then this frame's UI pass draws the result. `act::apply` (`editor/lab/act.rs:38`)
  calls the same `Editor` and `LumapApp` methods the panels call, but separately from them.
- **There is already a synthetic-input path.** `POST /lab/ui` (`UiEvent`: `click` by accessible
  label, `click_at`, `type`, `key`, `drag`, `scroll`) is injected as real `egui::Event`s by
  `LabPlugin::input_hook` (`editor/lab/plugin.rs:65`). It works on the root viewport only, one
  batch per frame. `GET /lab/ui/tree` returns the AccessKit tree (role, label, value, rect).
  AccessKit is switched on only in lab mode (`lab/mod.rs:141`). The show skill uses this path for
  "Scan anyway" and "Recover", and warns that two widgets with one label break it.
- **The panels have an intent struct already, but only partly.** `panels::Actions`
  (`panels/mod.rs:118`) carries what panels cannot do themselves: save, open, scan, cancel, follow
  camera and so on. `LumapApp::run_actions` runs those after the UI pass. Most controls call
  `editor.*` directly.
- **Status and toasts.** `Editor::status` becomes a corner toast (`panels/shell.rs:409`, 4 s, at
  most 3). `journal.rs` logs status, error, camera, mode, step, windows, scan and dirty, but never
  who did it. Lab requests are logged at debug with method and URL only.
- **Undo has no names.** `lumap_core::undo::Command` has `apply`, `revert`, `coalesce_key`,
  `merge` and `as_any`, nothing else. The Undo button cannot say what it will undo.
- **Show mode** draws only `show_mode_screen` in the editor window, plus dialogs when something is
  pending. Projector windows draw no handles, hide the cursor and ignore close. Most edit methods
  refuse while live: `edit`, `set_param`, `set_warp`, `set_crop`, `set_masks`, `undo` and `redo`
  return `false`. **[ambient]** `edit_ambient` is the one edit path allowed live.
- **Nothing raises or focuses a window.** No `ViewportCommand::Focus` and no
  `RequestUserAttention` anywhere.
- **Long tasks.** A lab scan or re-align opens the scan sheet like the button does. Close-ups,
  projector checks, outline checks and `/lab/record` show nothing in the editor; only the patterns
  on the wall give them away.

## 1. Inventory and parity

Paths are under `crates/lumap-app/src/editor/`. "Presenter" says where the lab's work would be
shown: the step, what is selected, and the control that gets the ring (its accessible label).

### 1a. Lab actions (`POST /lab/act`, `{"do": ...}`)

| `do` | UI control today (label · where) | Calls | Presenter (step · select · ring) | Gap → plan |
|---|---|---|---|---|
| `open` | "Open…", "Recent shows" · Menu | `perform(Pending::Open)` (the lab skips the prompt) | toast only | The lab discards unsaved work without asking, and a failed open answers `ok`. Add `discard` to mirror "Open without saving"; answer the error. |
| `demo` | "Start from the demo" · start page | `Editor::new(demo)` | toast only | – |
| `new` | "New show" · Menu | `rig::new` / `perform(Pending::New)` | toast only | `keep: "outputs"` has no UI. Add a "New show, keep the projectors" menu item. |
| `save` | "Save", "Save as…" · Menu, Ctrl+S | `Editor::save_as` | ring "Menu" | The lab does not `note_recent`. |
| `step` | "1 Setup" … "4 Show" · top bar; keys 1 to 4 | `panels.step` | the tab itself | – |
| `select` | tree rows, projector cards, canvas click | `editor.selection` | – | `what: "cue"` silently clears the selection. Map it to `selected_cue`. |
| `add_surface` | "+ surface", "Add surface", "Add your first surface" | `Editor::add_surface` | 2 Map · new surface · "+ surface" | Live with no sources it **panics** (`objects.rs:90`). Refuse instead. |
| `straight_screen` | "Straight screen" ▸ "Whole picture" / "Clear wall only" · Map toolbar | `wall::add_straight_screen` | 2 Map · new surface · "Straight screen" | – |
| `outline_surface` | none (closest: "Pick an object" ▸ "Make a surface") | `wall::add_guarded_outline_surface` | 2 Map · new surface · none | Point lists come from vision and scripts. Exempt from a control; shown by navigation and toast. |
| `balance_levels` | "Balance levels" · Map toolbar | `levels::balance` | 2 Map · – · "Balance levels" | – |
| `follow_camera` | "Re-align" · status bar, after a camera move | `LumapApp::follow_camera` | – · – · "Re-align" | – |
| `square_surface` | "Square to the object" / "Square, with a checkerboard" · surface context menu | `square::square_surface` | 2 Map · surface · its tree row | Context menus can't be ringed; ring the row. |
| `seek` | "Position" · content inspector | `sources.seek` | 3 Content · source · "Position" | – |
| `across_room` / `share_picture` / `own_picture` | "Across the room", "Share one picture (n surfaces)", "A picture of its own" · context menu | `square::picture::lay` / `own` | 2 Map · surfaces · rows | – |
| `pin` / `unpin` | "Pin a point" tool + click; "Remove {pin}" | `square::pins::pin` / `unpin` | 2 Map · surface · "Pin a point" / "Remove {pin}" | – |
| `set_corners` | handle drags; "Corner 1"–"Corner 4" drag values · Precise | `Editor::set_warp` | 2 Map · surface · the surface on the canvas | "Corner n" labels are not linked to their fields (accessibility gap). |
| `apply_look` | "Look" + "Apply look" · Surface ▸ Looks; library tiles; start-page looks | `looks::apply` / `apply_look_everywhere` | 3 Content · surface · "Apply look" | – |
| `param` | sliders and toggles: "Master", "Opacity", "Level", "Visible", "Brightness", blend widths, "Order (z)" … | live: `handle_control`; editing: `set_param` | by address (see 2f) | Addresses without a field (for example **[PR 29]** `crop/*`, which only has the "Crop preview" drag) ring the nearest card. |
| `store_cue` | "Cue name", "Fade", "Store this look" · Show | `Editor::store_cue` | 4 Show · – · "Store this look" | Answers `ok` with a cue id even when refused live. |
| `go` | "GO", "GO {name}", Space | `cue_go_id` / `cue_go_next` | 4 Show · – · "GO" (live: none) | – |
| `stop_show` | "Stop show" | `Editor::cue_stop` | 4 Show · – · "Stop show" | – |
| `add_songs` | "Add songs" (file dialog) | `Editor::add_songs` | 4 Show · none · "Add songs" | – |
| `make_show` | "Show length", "Make the show" | `Editor::make_show` | 4 Show · none · "Make the show" | – |
| `clear_show` | "Remove made show" | `Editor::clear_show` | 4 Show · none · "Remove made show" | Live it says "no made show", which is wrong. |
| `identify` | "Identify", "Identify on the projector", I | `Editor::identify` | – · – · "Identify" | – |
| `overlay` | Calibration rows "Off", "Grid", … and "Gamma match" · projector | `Editor::set_overlay` | 1 Setup · projector · the row | Live it says "No projector", which is wrong. |
| `show_pattern` | none | sets `scan_pattern` directly | 1 Setup · projector · new "Test pattern" | No UI, and **no live guard**: it can replace the live show. Add UI, and refuse unless the wall is free. |
| `open_window` / `close_window` | "Open window" / "Close window" | `open_outputs` | 1 Setup · projector · the button | – |
| `go_live` | "Go live" → sheet → "Go live now" / "Go live anyway"; F10 | `enter_show_mode` | the go-live sheet for a moment | The lab skips the readiness check. Run it; refuse with the fixes unless `anyway: true`. |
| `leave_live` | Escape twice | `exit_show_mode` | – | – |
| `undo` / `redo` | "Undo" / "Redo", Ctrl+Z / Ctrl+Y | `Editor::undo` / `redo` | ring "Undo" / "Redo" | Answers `ok` when nothing happened. Report it. |
| `wait` | – | – | – | Exempt: pacing. |
| `camera` | "Camera" combo · Setup ▸ Camera | `rig::camera` | 1 Setup · – · "Camera" | `hold` and **[PR 29]** `busy` have no UI. Add "Keep the camera open" and "Camera busy" toggles. |
| `recording` | "Record the show" / "Stop recording", R | `editor.record_ask` | 4 Show · – · "Record the show" | `name` has no UI (minor). |
| `ambient` **[ambient]** | "Room: Auto Between Shows", "Comes back after", "Fades in over", "Ambient brightness", "Room: On Now", A | `ambient_settings` / `ambient_show` | 4 Show · none · the field | `hold` and `hour` have no UI. Add "Hold it off" and "Preview an hour". |
| `ambient_put` **[ambient]** | "Ambient surface", "Ambient content", "Add to ambient"; per-piece time combo | `Editor::ambient_put` | 4 Show · none · "Add to ambient" | `from`/`until` hours, `blend` and made-for-the-piece `content` have no UI. |
| `ambient_remove` **[ambient]** | "Remove {piece}" | `ambient_remove` | 4 Show · none · that button | – |
| `ambient_clear` **[ambient]** | none | `ambient_clear` | 4 Show · none · new "Clear ambient" | Add the button. |
| `ambient_keep_wall` **[ambient]** | "Use what is on the wall" | `ambient_keep_wall` | 4 Show · none · that button | – |
| `add_source` **[ambient]** | "+ media", "+ generator", "Add Spout receiver", room and camera tiles, "Add frame folder…" | `edit` + `open_new_sources` | 3 Content · – · the matching "+" | Kinds such as a clock have no "+". Add "+ clock". |
| `set_content` **[ambient]** | "Content" combo · surface; library tile click | `edit` | 3 Content · surface · "Content" | – |

### 1b. Other lab requests

| Route | UI equivalent | Gap → plan |
|---|---|---|
| `GET /lab/state`, `/lab/ping`, `/lab/logs`, `/lab/vision/*`, `/lab/projector/<id>.png`, `/lab/ui.png`, `/lab/ui/tree` | none needed (observation) | Exempt: reads. |
| `GET /lab/camera.png`, `/lab/camera.json` | "Look through it" · Setup ▸ Camera | Exempt: reads. |
| `GET /lab/camera/drift` | the "camera moved" status-bar pill | Exempt: read. |
| `GET /lab/scan/<id>/<which>.png`, `/lab/found/<id>`, `/lab/surface/<id>/pins` | "Wall photo", "Find surfaces (n)", the pin list | Exempt: reads. |
| `POST /lab/ui` | is the UI | See 2c. |
| `POST /lab/scan` | "Scan the room", "Rescan", "Scan again" | Scanning one projector has no UI: add "Scan this projector" to the projector inspector. The lab never closes the sheet, and a finished scan left in `app.scan` makes later checks answer "A scan is running". |
| `POST /lab/realign` | "Re-align" (scan sheet, go-live) | Doesn't set `lab_scan`, so it waits for a person at the Adjust step. |
| `POST /lab/closeup` | none | Add "Look closer" (surface inspector, Map: the surface's box, with "Slowly, for daylight") and a progress card. |
| `POST /lab/projector_check` | none | Add "Check its position" (projector inspector) and a progress card. |
| `POST /lab/outline_check` | none | Add "Check the outline" (surface inspector) and a progress card. |
| `POST /lab/record` | none | Exempt (test fixtures), but show it in the progress card. Accepts 600 s while the app clamps to 120 s: say so or refuse. |

### 1c. Controls with no lab action

About 300 controls in all (`panels/`, `panels/steps/`, `panels/scan/`, `canvas.rs`, `handles.rs`,
`stage.rs`, `wall.rs`, `outputs.rs`, `shortcuts.rs`). Grouped by what they need:

| Group | Controls (labels) | Decision |
|---|---|---|
| Edits worth an intent and a lab route | "Delete surface" / "Delete projector" / "Remove from the show" / "Delete cut-out"; "Duplicate"; "Lock"/"Unlock"; "Name" and "Show" fields (rename); "Bring forward"/"Send backward"/front/back and layer drag; "Align" ▸ Flip/Rotate/Fit/Centre/Match; "Make it curved"/"Flatten the curve"/"Back to four corners"/"Reset shape"; "+ cut-out"/"Add point"/"Feather"/"Hide what is inside"; "Add projector"/"One projector per display"; "Display" placement and "Use current window position"; "Width"/"Height"; blend-curve combos; "Suggest blends"; "Use measured blends"; "Blend" mode; "Play"/"Pause"/"Restart"/"Loop"/"Speed"; generator "Pattern"/"Animation speed"/"Tint"; cue "Rename"/"Cue fade"/"Then go on by itself"/"Follow after"/"Update cue"/"Delete cue"/move; "Move song up/down"/"Remove song"/"Play music"/"Crossfade"; camera zones ("Add a zone", "Sensitivity", "Delete zone"); "Clear the paint"; room effect settings; **[ambient]** piece opacity and hours, clock "Clock face"/"Show seconds"/"24 hours"/"Wide digits"/"Clock glow"/"Clock colour" | Intent + lab `do` (PR 9) |
| Scan sheet | "Stop scanning", "Scan anyway", "Check again", "Close", "See them in Map", "Show it on the wall" | Intent + lab `do` for stop, accept and close; the rest are reachable through `/lab/ui` |
| Dialogs | "Recover"/"Discard"; "Save and …"/"… without saving"/"Cancel" | `/lab/ui` only (they answer a person's question); `open` gets `discard` |
| Controller and app settings | "OSC port"/"Listen"/"Stop OSC", "Feedback host:port"/"Apply feedback", "Remote port"/"Start remote", "MIDI port"/"Open MIDI port"/"Refresh MIDI ports", "Record every show", "Recordings folder", "ffmpeg path", "Show the start page…" | Intent; lab route only when a script needs it (OSC and remote ports do, for tests) |
| Hardware input | "Learn fader/button/switch", "Learn as fader/…", pinch with "Hands", dropping files, Escape twice | Exempt: they wait for a real controller, hand or file. The lab has `add_source` and `leave_live`. |
| Updates | "Check for updates", "Download", "Install and restart", "Later", "Skip", "Updates" mode | Exempt and refused to the lab: installing always asks a person. |
| View only | zoom/pan/"Fit view", "Grid", "Snap", "Stage view", "Wall photo"/"Photo", "Find surfaces (n)", "Look through it", "Edit on the wall", "Pick an object"/"Pin a point" tools, "Keyboard shortcuts", "Settings…", "Home", "Next: …", library filters, "List hits too", "Copy recordings folder", links | Exempt (view); the presenter may set some (for example "Wall photo" when showing a scan result) |

Found while taking inventory, to fix along the way:

1. Edit actions refused in show mode answer `ok: true`: `add_surface`, `straight_screen`,
   `outline_surface`, `balance_levels`, `square_surface`, the picture actions, `pin`/`unpin`,
   `apply_look`, `store_cue`, and the `camera` device. So do `undo` and `redo`, even when nothing
   was undone.
2. Wrong live errors: `set_corners` ("No surface"), `overlay` ("No projector"), `clear_show`
   ("no made show").
3. `show_pattern` has no live guard.
4. Lab checks don't exclude each other or a scan: two can share `scan_pattern`.
5. Widgets without an accessible name, which breaks the CLAUDE.md rule: "Tint", "Colour",
   "Clock colour", "Corner n", "Curve patches", the four blend-curve combos, and the visibility
   checkbox with an empty label.
6. The shortcut help leaves out A, F1, Backspace, Ctrl+Shift+S and Ctrl+Shift+Z.
7. `docs/lab.md` leaves out `/lab/logs` and `straight_screen`, and names `add_surface`,
   `set_corners`, `apply_look`, `store_cue`, `show_pattern`, `open_window`, `close_window`,
   `go_live` and `leave_live` only in prose.

## 2. Recommended design: typed intents, shown by a presenter, with `/lab/ui` kept for the rest

### 2a. The two ways, weighed

| | Typed intents (one vocabulary for buttons and lab) | Synthetic input (click by accessible name in the live app) |
|---|---|---|
| Exists today | Halfway: `panels::Actions` and `act.rs` both call the same methods | Yes: `POST /lab/ui`, `/lab/ui/tree` |
| Lab-only work (close-ups, checks, point lists, hours, patterns, camera busy) | Natural: the intent carries the data | Impossible until every one has a widget that takes the data (a point list never will) |
| Results (new ids, measurements, errors) | Returned as values | None: the script reads `/lab/state` and guesses; a click on a disabled button does nothing silently |
| Robustness | Typed and checked; labels are only used to show the ring | Breaks when copy changes, when two widgets share a label, when a section is collapsed, or when a step isn't showing; one batch per frame |
| Show mode | A policy per intent (allowed, wall free, refused) | Show mode has no widgets; keys like Escape and R act on a live show |
| The person at the mouse | No pointer involved | Pointer events interleave with the person's own: a drag in progress gets corrupted |
| Visible like a person | Only with a presenter (navigate, ring, toast) | Yes: widgets respond as they would to a person |
| Parity enforced | By an exhaustive `match` (compile time) and a kittest | By nothing; the label is the only contract |

**Recommendation: a hybrid with intents first.**

- Every lab `do` becomes a typed `Intent`, and the panels produce the same `Intent`s. One entry
  point runs them, and a presenter shows lab intents the way a person's clicks would look.
- `/lab/ui` stays as the way to press any control with an accessible name. That covers dialogs,
  scan-sheet buttons, and anything not yet an intent. Its `click` switches to AccessKit `Click`
  plus `ScrollIntoView` action requests instead of pointer events. egui 0.37 turns an AccessKit
  Click into a click (`context.rs:1769`; kittest's `click_accesskit`), so a lab click no longer
  moves the person's pointer and works on a control scrolled out of view. `click_at`, `drag` and
  `scroll` stay pointer-based and are refused while the person is using the mouse (2e).

### 2b. The intent layer

New module `editor/state/intent/` (egui-free, headless-tested, each file under 1000 lines):

```rust
/// One thing a person or the lab asks lumap to do.
pub enum Intent {
    // the show and its file
    Open { path: PathBuf, discard: bool }, New { keep_rig: bool }, Demo, Save { path: Option<PathBuf> },
    // where the editor looks (no edit)
    Step(Step), Select(Selection), SelectCue(usize),
    // projectors
    AddProjector, ProjectorPerDisplay, Place { .. }, Overlay { .. }, TestPattern { .. },
    OpenWindow(String), CloseWindow(String), Identify,
    // surfaces
    AddSurface { projector: String }, StraightScreen { .. }, OutlineSurface { .. },
    SetCorners { .. }, Square { .. }, Lay { .. }, OwnPicture { .. }, Pin { .. }, Unpin { .. },
    BalanceLevels, Delete(Target), Duplicate(String), Lock { .. }, Rename { .. }, Align { .. }, ...
    // content
    AddContent { id: Option<String>, kind: SourceKind }, SetContent { .. }, ApplyLook { .. }, Seek { .. },
    // live values
    Param { address: ParamAddress, value: ParamValue },
    // cues, music, the show maker
    StoreCue { .. }, Go(Option<String>), StopShow, AddSongs(Vec<PathBuf>), MakeShow { .. }, ClearShow,
    // [ambient]
    Ambient(AmbientChange), AmbientPut(Put), AmbientRemove(String), AmbientClear, AmbientKeepWall,
    // the rig
    Camera { .. }, Recording { .. }, Scan { .. }, Realign, Closeup { .. }, ProjectorCheck { .. },
    OutlineCheck { .. }, FollowCamera { .. }, ScanStop, ScanAccept, ScanClose,
    // mode and history
    GoLive { anyway: bool }, LeaveLive, Undo, Redo,
}

/// Who asked.
pub enum By { Hand, Lab, Osc, Midi, Remote, Camera }

impl Intent {
    /// Plain words for toasts, undo and the activity list: "add a surface to left".
    pub fn says(&self, project: &Project) -> String;
    /// Where it happens: the step, what to select, the accessible label of its control.
    pub fn place(&self, project: &Project) -> Place;
    /// Allowed while live, allowed only while the wall is free (only ambient live), or refused (with why).
    pub fn live(&self) -> Live;
}
```

- **One function runs every intent:** `LumapApp::run(intent, by, now) -> Result<Done, String>`
  (`editor/intent_run.rs`). It does the following, in this order:
  1. Gates the intent: the `live()` policy, the person comes first (2e), and the lab being paused.
  2. Runs the presenter for `By::Lab` (2c).
  3. Executes the intent. Every project edit goes to `Editor::apply(&Intent)` in
     `editor/state/intent/apply.rs`, the one function in `editor/state/`. Rig intents (camera,
     scans, checks, windows, recording, files) need the camera hub and windows, so they stay on
     `LumapApp`.
  4. Names the undo step.
  5. Records the activity.

  Long intents (scans, checks) return `Done::Started(task)`; the lab waits on the task with the
  existing `Wait` machinery, and the UI shows a task card (2g).
- **The lab maps every `Action` exhaustively.** `fn route(action: &Action) -> Route` in
  `editor/lab/act.rs` has no wildcard, and `Route` is `Intent(Intent)`, `Read` or
  `Exempt(&'static str)`. A new `Action` does not compile until it is mapped or exempted with a
  reason. The wire type stays in `lumap-control` and stays as documented; `Intent` is internal and
  richer (`Step`, `Selection` and `ParamAddress` instead of strings).
- **The panels push intents.** `panels::Actions` gains `intents: Vec<Intent>`. Its flags become
  intents one step at a time (PR 8); `run_actions` runs them with `By::Hand` after the UI pass.
  Drags keep calling per frame through `Intent::Param` and `SetCorners`, which coalesce in
  `History` exactly as today. Later, OSC, MIDI, the phone remote and camera zones go through the
  same path with their own `By` (they keep no undo, being live control).
- `Step` moves from `panels/shell.rs` into `state/` (it has no egui), so intents can name it.

### 2c. The presenter: going where the lab works

New `editor/presenter.rs` (egui). For a `By::Lab` intent, outside show mode:

1. **Navigate** to `place()`: set `panels.step`, the selection and `canvas.output`, close the start
   page, and, for a scan result, turn "Wall photo" on. Then bring the control into view by
   injecting an AccessKit `ScrollIntoView` request for its node through `LabPlugin` (the same
   request kittest's `scroll_to_me` sends). It doesn't navigate while the person is busy (2e).
2. **Ring the control**: once the label appears in the plugin's AccessKit snapshot (wait up to
   1 s), paint a rounded `SIGNAL` stroke round its rect on a foreground layer for about 700 ms,
   fading. A control that isn't on screen (a closed context menu, a collapsed "Precise") rings its
   card header, or the step tab as a last resort. Nothing is clicked: the intent has already run,
   so the ring only shows where a person would have clicked.
3. **Say it**: a toast "Lab: add a surface to left" (the existing toast, prefixed). Errors show as
   "Lab couldn't …" toasts, never in the error box that stays until dismissed: the person didn't
   cause them.

AccessKit is already on in lab mode, so the rings cost nothing outside it. Navigation uses only
`Place`, so it works and is tested without AccessKit.

### 2d. Undo steps with names

`lumap-core::undo::History` keeps a label beside each step: `push_named`, or `name_top` after a
push counter mark, plus `undo_label()` and `redo_label()`. A coalesced run keeps its first name.
`LumapApp::run` names whatever step the intent pushed, "Lab: add a surface to left" or "add a
surface to left" for the person. The Undo and Redo buttons show "Undo: …" on hover, and the
activity list shows it too. Core keeps its 95 % floor through unit tests of naming, coalescing,
undo/redo of names and the limit.

### 2e. Who wins: the person, always

- **Seeing the person.** `LabPlugin::input_hook` sees the platform's `RawInput.events` before it
  appends its own, so any pointer, key or text event there is the person's: it records
  `person_at`. The person counts as busy while a pointer button is held, a text field has focus
  (`wants_keyboard_input`), or a modal they opened is up (go-live, Settings, unsaved changes, scan
  Adjust).
- **Edits wait.** While the person is busy, lab intents that change anything wait up to 10 s, then
  answer `409` with the reason, for example "The person at the editor is typing in Name: try
  again." Reads never wait.
- **No moving under their hands.** For 2 s after the person's last input the presenter doesn't
  change step or selection. The intent still runs, shown by its toast alone.
- **Pause.** The Lab pill has "Pause the lab". While paused, every lab request that changes
  anything answers `423` "Paused at the editor"; reads still work. "Resume" undoes it.
- **Undo.** The person's Ctrl+Z undoes the lab's last step like any other, and its name says what
  it was. The activity list (2g) lets the script see that it happened.

### 2f. Live values: where a parameter is shown

`place_for_address(&ParamAddress)` maps each address family to a step, a selection and a label:

| Address | Shown at |
|---|---|
| `/show/master` | "Master" |
| `/show/blackout` | "Blackout" |
| `/surface/<id>/{opacity,level,visible,z}` | 2 Map, select the surface, then "Opacity", "Level", "Visible" or "Order (z)" |
| `/surface/<id>/corner/*` | the surface on the canvas |
| `/surface/<id>/crop/*` **[PR 29]** | "Crop preview" |
| `/surface/<id>/fit` | "Fill" |
| `/surface/<id>/focus/*` | "Point to keep in view" |
| `/output/<id>/{brightness,contrast,gamma,sharpen,enabled}`, `/output/<id>/blend/*` | 1 Setup, select the projector, then the slider |
| `/source/<id>/*` | 3 Content, select the source, then the field |

An address with no field rings its card. A unit test checks every address `get_param` accepts on
the demo project against this table.

### 2g. Activity and the Lab pill

- **The Lab pill.** A top-bar pill appears in lab mode, beside "Go live", in `SIGNAL` with no new
  colour. It reads "Lab" when idle, "Lab working" (with a dot) while a request
  runs or within 3 s of one, and "Lab paused". The client can name itself with an
  `X-Lumap-Lab-Client` header ("Claude"), and the pill uses that name. The client sends only that
  name and nothing personal.
- **The pill's popover.** Clicking the pill opens it with "Pause the lab" / "Resume", the pace
  (2h), and the last 50 activity entries: time, who, what it says, ok or the error, and its undo
  name.
- **The activity record.** Kept per intent, for every `By`. The lab can read it with
  `GET /lab/state` (`activity`, last 20, with sequence numbers) and `GET /lab/activity?since=N`.
  That is the reverse direction: the script sees what the person did as named intents ("Hand:
  delete surface logo"), not as a diff of the state. It is also logged at info under the target
  `lumap::activity`.
- **Progress card for long tasks.** Scans keep their sheet. Close-ups, projector checks, outline
  checks and `/lab/record` get a small card above the toasts: "Lab: looking closer at the box on
  left", a step count ("photo 7 of 24"), time left where known, and "Stop". "Stop" makes the
  task's request answer "Stopped at the editor". Camera `hold` and **[PR 29]** `busy` show as a
  camera pill ("Camera kept open · 28 min", "Camera busy") with "Let it go" / "Release".
- **Scan sheets.** A lab-started scan closes its own sheet when it is done and the person hasn't
  touched it, so later checks aren't blocked by a finished scan.

### 2h. Pace: fast for scripts, slow enough to follow

Three paces, set with `{"do": "pace", "pace": "instant" | "watch" | "slow"}` or from the pill:

- **`instant`** (the default, and what tests use) behaves like today.
- **`watch`** spends about 0.8 s on each visible intent: navigate, ring, act, toast.
- **`slow`** first shows "Lab is about to: …" in the pill for 1.2 s, then acts the same way.

Only intents with a `Place` are paced; reads, `wait` and pure navigation are not. The pace is
shared with the server (an atomic), which stretches the `act` timeout by the pace times the number
of actions, up to 5 minutes. Pace delays don't count towards `wait`'s 20 s cap. `scripts/lab/lab.py`
and `lq.py` raise their client timeouts to match. The show skill sets `watch` when the owner says
they're watching.

### 2i. Never during a show

- **Show mode.** No navigation, no rings, no pace delays and no toasts (toasts aren't drawn there).
  The show-mode screen, which is the operator's monitor and is never projected, gets at most one
  line under its status: "Lab: put a clock on the counter". The presenter adds no continuous
  repaint.
- **Projector windows** are never drawn on by the presenter. A test renders an output frame with
  the presenter idle and busy and compares them.
- **The window never takes focus.** No `ViewportCommand::Focus`, no `RequestUserAttention`, no
  raising. Injected events need no OS focus because they enter through the plugin's input hook in
  this process.
- **`live()` is the one live policy**:
  - *Allowed* - transport and live control, which keep no undo, exactly as OSC does today: `go`,
    `stop_show`, `param` through `handle_control`, `recording`, camera `hold`/`busy`, `seek`,
    `identify`.
  - *Allowed* **[ambient]** - the ambient path: `ambient*`.
  - *Wall free* (only ambient live) - the checks, close-ups and `show_pattern`.
  - *Refused* - everything else, with the reason, never as a silent `ok`.

  This keeps the rule that nothing changes the project during a show except the ambient path.

## 3. Closing the gaps

Lab-only work that gets UI, so a person can do what the lab does (PR 7). Each new control has an
accessible name, and new code goes in new files: `map.rs` is at 948 lines, `camera.rs` 917 and
`editor/mod.rs` 988.

| Where | New control | Intent |
|---|---|---|
| Setup ▸ projector | "Check its position", "Scan this projector", "Test pattern" ▸ White / Black / Checker / Grid / Clear | `ProjectorCheck`, `Scan{one}`, `TestPattern` |
| Setup ▸ Camera | "Keep the camera open" (with time left), "Camera busy" | `Camera{hold, busy}` |
| Menu | "New show, keep the projectors" | `New{keep_rig}` |
| Map ▸ surface | "Look closer" (+ "Slowly, for daylight"), "Check the outline" | `Closeup`, `OutlineCheck` |
| Content ▸ Library | "+ clock" (and any other `SourceKind` without a "+") | `AddContent` |
| Go-live | the lab gets the same sheet; `go_live` without `anyway` refuses when not ready | `GoLive{anyway}` |
| Show ▸ Ambient **[ambient]** | "Hold it off", "Preview an hour", custom hours per piece, piece blend, "Clear ambient" | `Ambient{hold,hour}`, `AmbientPut`, `AmbientClear` |

Exempt, with the reason kept in code: `outline_surface` (point lists come from vision),
`/lab/record` (test fixtures), `wait`, and every read.

UI-only work that gets a lab `do`: the first group of 1c, plus `scan_stop`, `scan_accept` and
`scan_close` (PR 9). Once the panels push intents (PR 8), each is a short wire variant mapped to an
existing intent. Settings and controllers get routes only when a script needs them. Updates,
learning and file drops stay exempt.

## 4. Tests

1. **Compile-time parity.** `route(&Action)` has no wildcard, so a new `Action` fails the build
   until it is mapped or exempted with a reason. `Action` must never become `#[non_exhaustive]`;
   a comment on it says so.
2. **Every action has a sample and docs.** `Action::name()` is an exhaustive match. `samples()`
   gives one action per variant. A test checks that the sample names equal every name, and that
   `docs/lab.md` mentions each `do` name in backticks (this fixes item 7 of 1c).
3. **The lab moves the visible UI** (egui_kittest, demo project, presenter on, pace `instant`):
   - For each sample mapped to an intent with a control, run it through `act::run`, settle, and
     assert:
     - `panels.step` equals the place's step;
     - the selection is right;
     - the control is on screen and enabled;
     - the presenter's ring targets it;
     - a "Lab: …" toast is up;
     - the undo label is "Lab: …".
   - Named scenarios beyond the sweep:
     - `add_surface` lands on Map, with the new surface selected and "+ surface" ringed;
     - `store_cue` rings "Store this look";
     - a lab `scan` opens the sheet and closes it when done;
     - a close-up shows the progress card with "Stop".
4. **Every control is registered** (the reverse). A kittest walks the following states:
   - each step;
   - each selection kind (projector, surface, mask, source, cue);
   - the go-live sheet, Settings, a finished scan (fake) and the empty show;
   - **[ambient]** the Ambient card.

   In each state it collects every interactive AccessKit node (button, checkbox, combo, slider,
   spin button, text input, menu item) and requires its label to match the `CONTROLS` registry,
   where each entry is `Intent("…")`, `UiOnly(reason)`, `View` or, during PR 8, `Pending`. A new
   button without an entry fails with its label. The same walk fails on an empty label and on two
   enabled widgets with one label on one screen (the `/lab/ui` hazard), unless the label is
   registered as repeated.
5. **Show mode.**
   - With the show live, each lab intent leaves step, selection and canvas alone and answers its
     refusal as an error.
   - The projector frame is identical with the presenter idle and busy.
   - Allowed live intents work.
   - `show_pattern` live is refused unless the wall is free.
6. **The person first.**
   - A human pointer press held in the harness makes a lab edit wait, then answer `409`.
   - A paused lab answers `423`.
   - A lab click by label (AccessKit) during a person's corner drag leaves the drag ending where
     the person let go.
7. **Unit tests (headless).**
   - `Intent::says()` for every variant.
   - `place()` against the demo project.
   - `place_for_address` against every address of the demo project.
   - `live()` against the policy table.
   - Undo naming in core.

## 5. Risks

- **Labels become part of a contract.** The ring finds controls by accessible label, so a copy
  change can break it. Tests 3 and 4 fail with the label, and the lab's own contract stays the
  typed `do`, never a label.
- **File lengths.** `editor/mod.rs` is at 988 lines, `map.rs` at 948, `camera.rs` at 917 and
  `lab/mod.rs` at 813. Everything new goes in new modules, and `act.rs` shrinks as it becomes a
  mapping.
- **Timeouts.** Pace stretches `act` beyond today's 30 s; the server and the clients must agree
  (2h). A slow pace with a long list is still capped.
- **Show safety.** The presenter must never draw on outputs or keep the show frame repainting.
  Test 5 guards this, and so does the rule that `By::Lab` presentation is off whenever
  `show_mode`.
- **Races with the person.** The person may undo or change what the lab just did mid-sequence.
  Scripts must read each action's `ok` and the activity list; the skill says so.
- **Behaviour changes for scripts.** Silent `ok` becomes errors, `open` with unsaved work needs
  `discard`, and `go_live` needs `anyway` when not ready. The show skill, `lq.py`, `docs/lab.md`
  and `CHANGELOG.md` change in the same PRs.
- **AccessKit semantics.** An AccessKit Click is a click: fine for buttons, checkboxes and opening
  combos, but not a drag. Sliders and drag values stay pointer-driven in `/lab/ui`, or are better
  set through `param`.
- **The size of PR 8.** About 300 controls move to intents. It is split per step, and `Pending`
  registry entries keep it honest between PRs.
- **The base moves.** PR 29 lacks the ambient work, and `claude/ambient` edits `act.rs` and
  `lab/mod.rs` heavily. Stack this work after `claude/ambient` is rebased onto PR 29; until then,
  the **[ambient]** rows land with the ambient branch or right after it.
- **Coverage.** Core stays at 95 % (undo naming is unit-tested); the presenter is covered by
  kittest, keeping the workspace at 85 %.

## 6. Delivery: stacked PRs, in order

Each PR runs `cargo xtask ci` and keeps `CHANGELOG.md` current. Visual PRs rerun the ignored
`render_doc_screenshots` test and commit the images.

| # | Branch / subject (`lumap: …`) | What | Depends on |
|---|---|---|---|
| 0 | this plan | `docs/plans/lab-ui-parity.md` | PR 29 |
| 1 | `undo steps have names` | `History` labels in core; "Undo: …" / "Redo: …" on hover | – (can go first, in parallel) |
| 2 | `the lab and the editor say the same thing` | `state/intent/` (`Intent`, `By`, `says`, `place`, `live`), `Editor::apply`, `LumapApp::run`; `act.rs` becomes the exhaustive `route`; refusals become errors (1c items 1–4, the `add_surface` panic, `select` cue); undo steps named "Lab: …"; activity record in `/lab/state` and the `lumap::activity` log; tests 1, 2 and 7 | 1, and `claude/ambient` rebased onto PR 29 |
| 3 | `you can see the lab` | the Lab pill, "Lab: …" toasts, the activity popover, Pause/Resume, the show-mode line, `X-Lumap-Lab-Client`; manual and screenshots | 2 |
| 4 | `the lab goes where it works` | presenter navigation, `ScrollIntoView`, the ring, `place_for_address`; tests 3 and 5 | 3 |
| 5 | `the person at the editor comes first` | person detection in the plugin, busy and grace periods, `409`/`423`; `/lab/ui` click through AccessKit; paces and the `pace` action, scaled timeouts; the `lab.py`/`lq.py` timeouts; the show skill's "watch" note; test 6 | 4 |
| 6 | `long work shows its progress` | the progress card for close-ups, checks and `/lab/record` with "Stop"; the camera hold/busy pill; lab scans close their sheet; checks exclude each other and scans | 4 (in parallel with 5) |
| 7a | `buttons for the lab's checks` | Setup and Map controls from section 3: "Check its position", "Scan this projector", "Test pattern", "Keep the camera open", "Camera busy", "Look closer", "Check the outline", "New show, keep the projectors"; the go-live parity | 6 |
| 7b | `buttons for the lab's content` | "+ clock" and the other missing "+"s; **[ambient]** "Hold it off", "Preview an hour", custom hours, blend, "Clear ambient" | 6 |
| 8a–8d | `<Setup / Map / Content / Show> controls go through intents` | each step's controls push intents (`panels::Actions` flags retire as they go); 8a adds test 4 with `Pending` entries, each later PR removes its own, and 8d forbids `Pending`; 8d also routes OSC, MIDI, remote and camera zones through intents with their own `By`; fixes the unnamed widgets (1c item 5) | 4 |
| 9 | `lab routes for what only the editor could do` | wire `do`s for the first group of 1c and the scan stop/accept/close; `docs/lab.md` lists every `do`; the shortcut help fixed (1c item 6) | 8d |

PR 1 can start now; PRs 5 and 6, and PRs 7 and 8, can be built side by side. The first visible
change for the owner comes with PR 3: the lab says what it did. PR 4 is where the owner can watch
the lab work step by step.
