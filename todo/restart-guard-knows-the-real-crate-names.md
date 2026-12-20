---
id: restart-guard-knows-the-real-crate-names
title: The restart after a graphics panic recognises egui-wgpu and eframe
status: open
priority: 1
area: render
files: [crates/lumap-session/src/recover.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (render). The guard at recover.rs 84-91 does not match egui-wgpu or eframe paths, and its test (654-665) uses egui_wgpu-0.34, a path cargo never produces (the real one is egui-wgpu-0.37.0). Normalise - and _, add egui-wgpu and eframe, test with real registry paths.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
