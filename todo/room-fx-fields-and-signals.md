---
id: room-fx-fields-and-signals
title: Build shared RoomFields geometry cache (DT, Relief gradients, Steps, Unreached, Clutter) and LiveSignals bus for Next-Gen Room FX
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/project/camera.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-core/src/project/params.rs, crates/lumap-vision/src/lib.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-13
---
Unlock all rich `ScanData` layers (`features`, `off_wall` relief, `steps`, `unreached` cast shadows, `black`/`photo`, `sharp`) plus live controller/audio/WallSim signals for the next-gen Room-Aware FX suite.

What & Why:
- Currently `lumap-session/src/room.rs` only feeds coarse 1/3-res Canny `edges` and optional live camera shadows to Room FX -- leaving shelves (`Ledge`), 3D depth relief gradients, cast-shadow blind spots (`unreached`), `Clutter` keep-dark regions, beat envelopes, and controller beacon locations unused.

Changes:
1. Schema (`lumap-core`):
   - Extend `RoomEffect` (`camera.rs`) with metadata helpers (`uses_live_camera_bonus()`, `uses_audio()`, `uses_controller()`, `scan_tags()`), keeping `needs_camera() == false` for all 8 new FX so they run offline with no webcam!
   - Add backward-compatible `#[serde(default)]` fields on `SourceKind::Room` (`source_def.rs`): `intensity` (`0.75`), `audio_react` (`0.5`), `respect_clutter` (`true`), `camera_react` (`false`), and expose `/source/<id>/{intensity,audio_react,respect_clutter,camera_react}` in `params.rs`.
2. Precomputed `RoomFields` (`crates/lumap-vision/src/room_fields.rs`, exported from `lumap-vision/src/lib.rs`):
   - Cached once per `Arc<ScanData>` pointer (~4-8 ms total on the `lumap-room-*` worker): Chamfer Euclidean `edge_dt` + `edge_grad`, smoothed `relief` + Sobel `relief_grad`, projected `steps_proj`, `unreached_mask`/`edges`/`dt`/`grad`, soft-feathered `clutter_keep`, `albedo_luma`/`darkness_pref`, coarse `blur_px`, and structured `RoomAnchors` (`Ledge`/`Lip`/`Corner`/relief peaks).
3. `LiveSignals` in `lumap-session/src/room.rs` (`Inputs`):
   - Zero-alloc `LiveSignals` struct carrying pinned `controller_pos`, `controller_rgb`, trigger pulse, `audio_peak`/`beat_pulse`/`bar_energy`/`bpm` (fed from `Soundtrack` `Heard` beats or adaptive onset detection on `NowPlaying` OS peak meter), and Wall Sim offline `sim_pointer`.

Done looks like:
- Headless tests verify `RoomFields` computation (accurate Chamfer distance & outward normals, smoothed height gradients, feathered `Clutter` keep-dark attenuation = 0 inside clutter objects, `RoomAnchors` extraction from `features`), TOML backward-compatibility for `SourceKind::Room`, and OSC/param round-trips.
