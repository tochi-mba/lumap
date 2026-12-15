---
id: projector-window-fills-its-display
title: The projector window fills its display on a laptop scaled 125% beside a projector at 100%
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/stage.rs]
depends: []
added: 2026-12-15
---
Seen on the rig (laptop Display 1 1920x1080 at 125%, projector Display 2 at x=1920, 1920x1080 at 100%): the projector window opened by 'Create 1 projector(s)' sat at 1920,216 on the projector, 1920x1080, with a caption style (0x16CB0000) and the taskbar drawn over it, so the desktop showed above it and its bottom fifth was off the screen. The editor still called it 'LIVE Fullscreen'. The window is created at the monitor's origin plus a quarter (initial_pos_for_root_scale) and then sent ViewportCommand::SetMonitor, which never took effect or was undone; lumap never looks at the real window. Done: on that pair of displays the window's real rectangle equals the display's, with no caption and nothing over it; the editor says fullscreen only when the window really is (read back from the window, with a plain message and a retry when it is not); a test of the placement maths for mixed scale factors; tried on the rig.

Note (2026-12-15, angry-hermann): 2026-12-15: found it. Since 19c0b37 the window's state was thrown away on every frame (applied_locked began false, spec.locked is true), so frames never passed 1 and SetMonitor was never sent. Fixed with window_state() in outputs.rs, plus three more tries when the window says it is not fullscreen. Still to do: check the real rectangle on the rig, and make stage.rs say 'LIVE Fullscreen' only when the window really is.
