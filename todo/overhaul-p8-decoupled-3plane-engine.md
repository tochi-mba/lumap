---
id: overhaul-p8-decoupled-3plane-engine
title: Enforce 3-plane Engine/UI decoupling, Mailbox UI, 3-slot camera texture rings & OpticalScan UI suspend
status: open
priority: 3
area: perf
files: [crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/pace.rs, crates/lumap-app/src/editor/idle.rs]
depends: [overhaul-p8-linear-gpu-render-graph, overhaul-p1-command-bus]
added: 2026-12-12
---
Eliminate multi-window VSync stalls and lock UI/Engine frame budgets at <= 2.5 ms UI / locked 60 FPS projector.

What & Why:
- Sequential `PresentMode::Fifo` multi-window rendering can halve FPS (60 -> 30 Hz); idle UI repaints unnecessarily; camera feeds stall waiting on `egui` locks; and structured-light capture shares queue/CPU bandwidth with heavy panels.

Changes:
1. Adopt 3-plane architecture: UI reads lock-free `ArcSwap<EngineSnapshot>` & dispatches over bounded `CommandBus`; Editor window runs reactive `PresentMode::Mailbox` (`0 Hz` idle, `<= 30 Hz` live preview, `60 Hz` drag); Projector outputs keep DX12 Independent Flip (`PresentMode::Fifo`, `desired_maximum_frame_latency = 1`).
2. Move camera feeds onto pre-allocated 3-slot `wgpu::Texture` rings via `queue.write_texture` + `register_native_texture` (0 CPU `ColorImage` conversion).
3. Under `EnginePhase::OpticalScan`, short-circuit `egui::Context::run` to a lightweight progress modal (`4-8 Hz` repaints) and pause thumbnailers/telemetry.

Done looks like:
- Frame-budget telemetry verifies `<= 2.5 ms` UI frame time under active 2-projector 1080p Ambient + Companion + Remote load and `0%` CPU repaint rate when idle.
