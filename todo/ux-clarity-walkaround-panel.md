---
id: ux-clarity-walkaround-panel
title: Make the Walkaround panel self-explanatory: fix mojibake, plain copy, labelled diagram
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs]
depends: []
added: 2026-12-13
---
Fix the mojibake in the Walkaround panel (the bytes showing as "~+55(A-circumflex)(degree)" and "(A-circumflex)(middle dot)" must render as a real degree sign and middle dot, or use plain ASCII "deg"). Rewrite the jargon ("100% of projector grid has < 2 views; resolves side occlusion and depth") into plain step instructions ("Walk about 2 big steps to your right, point the camera at the wall, then press Capture"). Explain each control with tooltips: Walkaround mode, Check this spot, Capture walkaround spot, I watch from here, Turntable preview; give disabled "Fly to seat" a disabled-hover reason. Add a legend to the top-down diagram (wall line, camera spots, current spot, suggested next spot ring, projector) plus a progress line like "1 of 3 spots".

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
