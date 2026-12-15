---
id: ui-labels-old-step-names
title: Buttons and messages that still name the old Setup, Map and Step 4 places
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-14
---
Found while writing docs/troubleshooting.md. The app still says Setup, Map or Step 4 where it means Rig, Design or Perform: the go-live fix buttons 'Open Setup' and 'Open Map' (crates/lumap-session/src/state/readiness.rs:110-111), 'Scan this projector in Setup first, so lumap knows where the ledges are.' (crates/lumap-app/src/editor/panels/steps/pet_ledge.rs:110), 'OSC port {port} is already in use by another app. Change it in Step 4 -> Control.' (crates/lumap-session/src/state/control.rs:509), the camera Wi-Fi section's 'Setup' (steps/camera.rs:256), and command meta place: Some("Setup") (crates/lumap-core/src/command/meta.rs). Rename them to Open Rig, Open Design, 'in Rig', 'in Perform > Control', update the ui tests that click them, then drop the line 'Some buttons still use the old names' from docs/troubleshooting.md and fix docs/widgets.md:189.

Also: presence says 'Pick a camera in Setup' (crates/lumap-app/src/editor/panels/steps/ambient/presence.rs:82), where the place is Rig.
