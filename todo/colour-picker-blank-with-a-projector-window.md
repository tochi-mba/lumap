---
id: colour-picker-blank-with-a-projector-window
title: The colour picker's gradients are blank while a projector window is open
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/wall_sim.rs]
depends: []
added: 2026-12-15
---
Rig, 2026-12-15, lumap 0.14.0: 25109 'egui_wgpu::renderer: Missing texture: Managed(n)' warnings in one evening, 2 MB of log, in bursts while a colour was being picked. n grows by 1 to 4 every frame. egui 0.37 draws the picker's gradients with Context::load_texture_cached, whose entry is evicted when a pass does not use it. Likely cause, read in the source and not yet reproduced: the projector windows and the simulator are show_viewport_immediate, so their own pass ends inside the main window's frame, evicts the picker's textures and frees them before the main window is painted. First write a kittest or lab check that shows it (open a projector window, open a colour button, look for the warning). Then keep the handles alive for the frame, or report it to egui. Done: no such warning while picking a colour with a projector window open.
