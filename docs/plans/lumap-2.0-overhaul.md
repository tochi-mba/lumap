# Plan: lumap 2.0 Full Architectural, UX & Systems Overhaul

Status: design, 2026-12-12. Tracked on the to-do list as the 45 `overhaul-p*` tasks across Phases 0-9.

---

## Executive Diagnosis

Across 438 Rust files (180,214 LOC), six systemic root causes explain the complexity, mode collisions, windowing bugs, and frame-time spikes observed in daily use:

1. **Four-step wizard hosting ten unrelated products**: `Step::{Setup, Map, Content, Show}` (`editor/panels/shell.rs`) traps daily creative editing, Ambient living-room lighting, arcade gaming, multi-camera recording, and AI Companion inside a sequential show-authoring corridor. Step 4 (`controllers.rs`) crams `Show`, `Room`, `Interactive`, and `Control` into a 250 px right inspector that disappears whenever a surface is selected (`inspectors.rs:169-171`), while Layers only exist in Step 2 (`frame.rs:198-236`) and Readiness gates block non-cue workflows (`state/readiness.rs`).
2. **No single stage arbiter (mode wars & persistence corruption)**: Five subsystems (`outputs.rs`, `helpers.rs`, `canvas.rs`, `shell.rs`, `shortcuts.rs`) maintain independent precedence orders. Transient play state (`project.game.enabled`) is written into `Project` TOML and Undo history, so saving during Room Breaker traps reopened files in Spout Mode and a single `Ctrl+Z` after clicking Snow Settle resurrects Game Mode. Over six content/show actions omit `yield_stage_for_content()`.
3. **Projector window, focus theft & live-safety bugs**:
   - Mixed-DPI bounce in `initial_pos_for_root_scale` (`outputs.rs:131-136`) pulls projector windows back onto 150-250% scaled laptops, leaving projectors showing desktop wallpaper.
   - Toggling `.with_active(false)` or `.with_taskbar` (`outputs.rs:358-369`) recreates the OS window without clearing `OutputUiState::fullscreen`, so `SetMonitor` stops firing.
   - Unplugging a projector dumps an unclosable always-on-top borderless window onto the operator display; `winit`'s `set_fullscreen` steals OS focus on frame 3; and `shortcuts.rs:43-71` freezes Room Breaker physics and gamepad polling whenever any UI input is focused.
   - Inside Show Mode (`show_mode.rs:172,212`), `Master` and `Ambient level` sliders are silent no-ops (`Editor::set_param` returns `false` when `show_mode` is true), cue snapshots overwrite `/show/blackout` back to `false` (`cues.rs:94-95`, `autoshow/mod.rs:672-673`), `edit_on_wall` handles and `Jukebox` audio leak through Blackout, and playlists break out of Show Mode on show switch (`editor/playlist.rs:125-130`).
4. **Preventable 64 ms UI frame-time & scan-gating spikes**:
   - Unconditional `invalidate_frame_scenes()` (`frame.rs:154,317,375`) defeats canvas-to-projector `frame_scenes` reuse every frame and forces `remote_dirty = true` at 60 Hz (`state/mod.rs:500-505`).
   - `check_widget_surface_spot()` (`ambient_widgets.rs:40-96`) scans 2+ million pixels per frame on the UI thread; `best_text_hint()` (`content_features.rs:121-177`) cache-misses every frame when `None`; `thumbs::downscale()` CPU box-filters 1080p frames; Step 3 wakes dormant videos/room threads every 200 ms (`frame.rs:17-27`); stopping Room Breaker leaks `GAME_SOURCE_ID` at 60 FPS; disk I/O runs inside panel draws (`dialogs.rs`, `assistant.rs`, `readiness.rs`, `widget.rs`); and `Pace::slow_for_scan()` (`pace.rs:258-281`) flags idle rest frames as `< 20 fps`.
5. **Fragmented command & LAN security surface**: Nine separate dispatch paths (`Actions`, `Shortcuts`, `CommandOp`, dead `intent.rs`, 37 Lab HTTP routes, 24 double-parsed Phone Remote routes, 8 MCP tools, OSC/MIDI, and a broken `python -m lumap_assistant` sidecar), while Phone Remote (`0.0.0.0:8080`) and OSC (`0.0.0.0:9000`) accept unauthenticated LAN traffic.
6. **Orphaned & half-wired subsystems**: `ActionCamBackend`/`actioncam_wifi`, `PlaceByLight` & `Walkaround` (stubs), `merge_projector_views`, `LensInfo::to_lens`, stereo `depth.rs`, two-view `touch.rs`, side-cam `BeamMask`, `classify_two_camera_move`, `follow_wizard`, GUI `wall_lint`, `PresenceFlow`, 7/14 IFTTT triggers, 6/8 `Widget` renderers, `ambient-room.toml` persistence, `Mote Pet` & `3D Illusion` creation UI, `AvatarRig`/`CompanionMic` UI, `Playlist::to_toml`, and `multicam.rs`/`card_film.rs`/`cut_music.rs` recording UI.

---

## Part 1 -- North Star Mental Model & Information Architecture

### 1.1 One Shared Spatial Scene Graph
All modes operate on **one unified Room database** (`Project` + persistent `ambient-room.toml`):
- **Hardware Rig**: Projectors/Outputs (hardware fingerprint/EDID, edge blend, linear gain/WB), Cameras (`Main`, `SecondView`, `AudienceView`, `FilmOnly` across USB + ActionCam Wi-Fi + per-camera `CameraView` + `LensDistortion`), Controllers (multi-device registry with explicit `Player 1..4 | Spatial Room Lamp | Show Remote | Off` roles), and Audio Bus (`MixedAudioOut`).
- **Spatial Geometry & Scans**: Single/merged/stereo scans (`ScanData`, `MergedProjectorMap`, `StereoRoomCloud`, `SafeMap`), unified `Viewpoints`, and per-output **Scene Tree** (`Groups -> Surfaces [Quad | Bezier | FullRoomFX | CameraRoomView] -> child UV Masks & Pins`).
- **Content & Wall Residents**: One catalog covering 47 Looks, 16 unified Widgets, Whole-Room FX, Wall Residents (`Mote Pet` + `AI Companion`), 3D Illusions, and Project Media, with explicit `"Shared by N surfaces -> Make unique"` indicators.
- **Orchestration & Runtime (strictly outside saved `Project` TOML)**: `StageArbiter`, Ambient Living Room (`PresenceFlow`, Solar schedules, Rules), Interactive Games/Creatures, and Perform Console (`Cues`, `Soundtrack/Score`, `Setlists`, `Multi-Cam Takes & Beat-Cuts`).

### 1.2 Five Cohesive Peer Workspaces + Invariant Shell
Replace `Step 1..4` with **5 task-oriented workspaces** sharing an invariant outer frame (inspired by DaVinci Resolve Pages, Blender Workspaces, Figma UI3, Ableton Live, Lightform, MadMapper, OBS, QLab, and Apple Home):

```text
+---------------------------------------------------------------------------------------------------+
| [Home] [Room Name *] |  Rig  *  Design  *  Ambient  *  Interactive  *  Perform | [Ctrl+K] [Starter|Studio] | [* LIVE: Disp 2 v] [Hold] [B] [LIVE LOCK] |
+--------------------+----------------------------------------------------------+-------------------+
| LEFT RAIL          | VIEWPORT HEADER: [Output: P1 | Room Cam: Main | Stage]   | RIGHT INSPECTOR   |
| (240-280px fixed)  |                  [Overlays v] [Snap] [100%]              | (260-310px fixed) |
|                    +----------------------------------------------------------+                   |
| Workspace-scoped   | [Active Wall Mode Banner -- ONLY when overridden/held]   | Polymorphic &     |
| Outliner / Cards / |                                                          | Tabbed -- NEVER   |
| Asset Browser      |               CENTER STAGE: LIVE VIEWPORT                | wipes out active  |
|                    |          (Shared GPU texture + direct tools)             | workspace panels! |
|                    |                                                          |                   |
|                    |       [Floating Bottom Tool Pill (Select/Quad/Wand)]     | (Optional slide-  |
|                    +----------------------------------------------------------+  over: Co-Pilot)  |
|                    | COLLAPSIBLE BOTTOM DOCK (Effect Chain / Timeline / Pads) |                   |
+--------------------+----------------------------------------------------------+-------------------+
| [i] Info View (hover-anywhere plain-English help)  |  Dynamic Keys (Drag Move * Shift Snap) | 60fps |
+---------------------------------------------------------------------------------------------------+
```

1. **`Rig`** -- Unified Hardware Inventory (Projectors, Cameras, Controllers, Audio), interactive scaled Monitor/Stage Canvas with `(Editor)` & DPI badges, `"Identify Displays"`, linear white-balance calibration, and 1-click **`Calibrate Room`** launching the focused **Room Calibration Studio**.
2. **`Design`** -- Merges Map & Content! Left Rail switches cleanly between **Scene Outliner** (Groups, Surfaces, child Masks, accurate full-row drag-to-reorder, pinned right-edge `Eye`/`Lock`, `Alt+click` pick behind, `Ctrl+]`/`[`) and **Unified Asset Browser** (stable non-jumping sections, `WHOLE ROOM` badges, Magic Wand `Pick Surface`, all 16 Widgets, Mote Pet, 3D Illusions, Project Media). Center Viewport offers 3 honest spaces: `Output Space`, `Room Camera Space` (live interactive GPU room feed fixing `SeenFrom` & `WholeRoom`), and `Stage Layout`. Right Inspector uses 3 clean tabs (`Content` with inline video transport, `Transform`, `Masks & Pins`).
3. **`Ambient`** -- Effortless Philips-Hue-style Living Room: 3-state switch (`On Now | Auto | Off`), smart auto-layout **Atmosphere Cards** (adapting cleanly to 1, 2, or 3+ surfaces), Direct-Manipulation Room Canvas (click pieces directly; drag widgets onto sharp wall bands), 24-hour Solar strip, Presence & Manual Override (`"Resume Auto"`), built-in soundscapes, unified Room Lamp/Light Bridge, and **`WHEN -> AND IF -> THEN DO`** Automation cards with Live Trace Debugger, persisted in `ambient-room.toml`.
4. **`Interactive`** -- Always-visible workspace (no selection hijack): `Arcade & Games` (tile launcher, active canvas banner, pointer steering, live Spout dropdown + FPS/OSC monitor, turnkey **Game Kit Export** modal with Unity URP/HDRP/Built-in & Godot 4), `Wall Residents` (unified Mote Pet + 4-tab Companion Studio wiring `AvatarRig`, `CompanionMicConfig`, polygon `SafeMap`, and inline MCP server), and `Controllers & Haptics Lab` (per-controller Role cards, `[Identify]`, deadzone rings, `HapticClip` envelope designer).
5. **`Perform`** -- Merges Step 4 & Show Mode: `LIVE LOCK (F10)` locks structural edits without throwing away Cue Table, live Projector Mini-Monitors, fade/follow/countdown bars, true Panic `BLACKOUT` (zero handles/music, never overwritten by cues), working `Master` & `Music` faders + Stereo VU, persisted `Score` Beat Timeline (`MixedAudioOut` replacing `ffplay`, drag-drop audio), persisted Setlists preserving `LIVE LOCK`, and end-to-end Multi-Cam Capture, ActionCam SD Pull & `-c copy` Beat-Cut Studio.

### 1.3 Chrome Discipline & Design System
- Fixed 40 px single-row top bar; max 2 sidebars around canvas (slide-over Co-Pilot, renamed from AI Assistant); additive `Starter | Studio` disclosure; Ableton Info View + Blender Dynamic Status Bar; single `OverlayStack` modal gate; universal `ScrollArea` on modals; `DesignTokens` + Clippy `hex_color` ban distinguishing `SIGNAL` (focus/selection), `WARNING` amber (`#F0B429` for unsaved/FPS < 30/Hold Wall), `LIVE` coral (on-air/rec), and `DANGER` crimson (panic blackout/lost display/FPS < 20).

---

## Part 2 -- Engine, Output Lifecycle, Render Graph & Protocol Architecture

- **`StageArbiter`**: Single runtime FSM (`Calibration > Blackout > LiveGame > Perform/Show > Ambient`) with OBS/Disguise **`Hold Wall`** (freeze projector snapshot during private edits) and unified `request_owner` transitions so no surface/cue/ambient action can ever stay stuck under Game Mode.
- **Per-Output Window FSM**: `Closed | Floating | Warming { monitor_key, frames } | Fullscreen { monitor_key } | WaitingForMonitor { saved }`. Uses immutable `.with_active(false)`, distinct `ViewportId`s for floating vs fullscreen (never triggering `ViewportBuilder::patch` recreation), fresh synchronous monitor lookup, fixed physical-pixel placement (killing DPI bounce), Wayland `with_monitor`, non-Space macOS handling, Black Curtain by default (`#000000` held open on Blackout), mid-show unplug window-hiding + auto-reattach, cross-viewport shortcut/game-input forwarding, and unified `output.overlay` test patterns.
- **3-Plane Decoupled Architecture + Linear `Rgba16Float` GPU Render Graph**:
  - Plane 1 (Reactive `egui` UI `<= 2.5 ms`, dirty repainting, `PresentMode::Mailbox`, `ArcSwap<EngineSnapshot>`, `show_rows`, `FrameCache`, `EnginePhase::OpticalScan` UI suspension).
  - Plane 2 (Authoritative 60 FPS Engine + DX12 Independent Flip projector outputs `<= 4.0 ms` GPU).
  - Plane 3 (Async camera grabbers, NV12 video decode, bounded LRU `SequenceSource`, `MixedAudioOut`, Tokio HTTP/SSE/MCP/AI).
  - One shared GPU composite per projector feeds swapchain, canvas, Stage, GPU Whole-Room shader, Show mini-monitors, `FocusBlur` compute mips, in-shader `style_pack`/`room_light` uniforms, WGSL procedural looks/Room FX, and `R8Unorm` side-camera `BeamMask` dimming in `post.wgsl`.
- **Unified `CommandBus` (`lumap-core::protocol`)**: Single `Command`/`Query` + `CommandMeta` + `schemars::JsonSchema` powering UI widgets, shortcuts, Command Palette, dry-run Canvas Ghost AI staging, Actor-tagged coalescing Undo, SSE EventBus (replacing Phone Remote triple polling), Lab HTTP, full MCP, OSC, and MIDI -- secured with QR session/PIN cookie auth on Phone Remote, loopback/opt-in OSC, `SO_EXCLUSIVEADDRUSE`, streaming Updater SHA-256 + OS gating, in-process Rust Anthropic Co-Pilot (purging `python -m lumap_assistant` & `weftai`), and headless `lumap-session` extraction shrinking `lumap-app` from 91k to ~30k LOC.

---

## Part 3 -- Phased Master Roadmap (45 Tasks in `todo/`)

| Phase | Focus & Priority | Tasks in `todo/` | Key Exit Verification |
|---|---|---|---|
| **Phase 0** | Perf 64 ms fixes, Show safety, DPI/Focus output FSM, Mask UV fix, Security & Updater (`P1`) | `overhaul-p0-perf-frame-cache`, `overhaul-p0-perf-sources-thumbs`, `overhaul-p0-showmode-blackout-safety`, `overhaul-p0-projector-dpi-focus`, `overhaul-p0-mask-uv-coords`, `overhaul-p0-security-trust-updater` | Idle UI `< 5 ms`, 0 remote idle publishes, DPI/hotplug/Blackout/Mask UV/Remote `401` tests pass |
| **Phase 1** | `StageArbiter`, `CommandBus`, Undo reconcile & schema v2, `lumap-session` extraction, file splits & lint hygiene (`P1`) | `overhaul-p1-stage-arbiter`, `overhaul-p1-command-bus`, `overhaul-p1-undo-reconcile-schema`, `overhaul-p1-headless-session-crate`, `overhaul-p1-file-splits-lint-hygiene` | Zero `egui` deps in `lumap-session`; multi-mode transitions & rename proptests pass; `< 1000` LOC everywhere |
| **Phase 2** | `DesignTokens`, 5-workspace shell, Output Pill + Monitor Picker, `OverlayStack` & 3-path Welcome (`P2`) | `overhaul-p2-design-tokens-primitives`, `overhaul-p2-five-workspace-shell`, `overhaul-p2-output-pill-monitor-picker`, `overhaul-p2-overlays-welcome-onboarding` | `layout_tests` 800x500..4K & all-SourceKind `a11y_tests` pass |
| **Phase 3** | Scene Outliner & groups, Multi-select & direct manip, Honest Viewport Spaces, Unified Asset Browser & Tabbed Inspector (`P2`) | `overhaul-p3-scene-outliner-groups`, `overhaul-p3-selection-direct-manip`, `overhaul-p3-honest-viewport-spaces`, `overhaul-p3-unified-asset-browser`, `overhaul-p3-tabbed-surface-inspector` | Outliner drag-to-back, `Alt+click`, Room Camera dragging, Magic Wand & live `TestPattern`/`Sequence` kittests pass |
| **Phase 4** | Room Calibration Studio & full `lumap-vision` wiring (`ActionCam`, `merge`, `lens`, `depth`, `touch`, `BeamMask`, `moved`/`follow`, `wall_lint`) (`P2`) | `overhaul-p4-calibration-studio-isolation`, `overhaul-p4-actioncam-multicam-sync`, `overhaul-p4-wire-lens-reorient-lint`, `overhaul-p4-wire-stereo-touch-beam`, `overhaul-p4-wire-multicam-moved-follow` | Multi-cam sync, ActionCam loopback, stereo light/water, touch vs hover & `BeamMask` tests pass |
| **Phase 5** | `Ambient` Studio cards, `PresenceFlow` + Manual Override, unified Notices & Widgets, 14 IFTTT triggers + Visual Trace, simplified Lamp/Bridge (`P2`) | `overhaul-p5-ambient-studio-presets`, `overhaul-p5-presence-manual-override`, `overhaul-p5-unified-notices-widgets`, `overhaul-p5-rules-triggers-visual-builder`, `overhaul-p5-lamp-lightbridge-simplify` | 1-surface layout, override resume, all 14 rule triggers, `ambient-room.toml` persistence & notice sync tests pass |
| **Phase 6** | Multi-controller Role cards & `HapticClip` designer, Arcade UX, Wall Residents (`Pet` + 4-tab `Companion`/MCP/Mic), Turnkey Game Dev Kit (`P3`) | `overhaul-p6-multicontroller-roles-haptics`, `overhaul-p6-arcade-launcher-ux`, `overhaul-p6-wall-residents-companion`, `overhaul-p6-turnkey-game-dev-kit` | 2-slot DSU demux, `HapticClip`, `stage.json` v2 Unity parsing & Companion rig/mic tests pass |
| **Phase 7** | `Perform` Console + `LIVE LOCK`, `MixedAudioOut` Jukebox & Beat Timeline, Multi-Cam Recorder, SD Pull & Beat-Cut Studio (`P3`) | `overhaul-p7-perform-console-livelock`, `overhaul-p7-mixer-autoshow-setlists`, `overhaul-p7-multicam-record-card-pull`, `overhaul-p7-beat-cut-montage-studio` | `LIVE LOCK` faders/countdown, `MixedAudioOut` VU, playlist lock retention & beat-cut export tests pass |
| **Phase 8** | Linear `Rgba16Float` GPU graph, WGSL Looks/FX + NV12 video + `BeamMask`, 3-plane Engine (`<= 2.5 ms` UI / 60 FPS Projector) (`P3`) | `overhaul-p8-linear-gpu-render-graph`, `overhaul-p8-gpu-shaders-nv12-video`, `overhaul-p8-decoupled-3plane-engine` | GPU vs software oracle parity + Criterion/headless frame-budget tests pass |
| **Phase 9** | Phone Remote 2.0 (SSE/Wake Lock/Ask), Rust Visual Co-Pilot & full MCP, CI/Perf/Coverage Gates, Single-Source Docs & Installer Sync (`P3`) | `overhaul-p9-phone-remote-2`, `overhaul-p9-native-visual-copilot`, `overhaul-p9-ci-perf-coverage-harness`, `overhaul-p9-docs-site-installer-sync` | `remote.test.mjs`, `check-docs`, `check-platforms-isolation`, coverage & installer smoke/update tests pass |
