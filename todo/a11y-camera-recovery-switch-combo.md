---
id: a11y-camera-recovery-switch-combo
title: Name the Pre-Flight 'Switch camera' combo for the accessibility tree
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/scan/preflight.rs]
depends: []
added: 2026-12-14
---
Pre-Flight's camera recovery row builds its camera picker with egui::ComboBox::from_id_salt("cam-recovery-switch") and no label, so it has no accessible name: screen readers and the egui_kittest UI tests cannot find it (CLAUDE.md: combo boxes need from_label, or widget_info when built from an id salt). Done: the combo has an accessible name (for example 'Switch camera'), and a ui test with two fake cameras and a failing first camera opens it by that name and picks the second, which becomes project.camera.device.
