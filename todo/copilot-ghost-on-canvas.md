---
id: copilot-ghost-on-canvas
title: Draw the Co-Pilot's pending ghost on the main canvas and stage, not only in the approval card
status: open
priority: 3
area: ai
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-session/src/assistant.rs]
depends: []
added: 2026-12-14
---
The Co-Pilot's approval card (panels/assistant.rs approval_preview) draws each touched surface as a translucent ghost over a small picture of its projector, from PendingApproval.ghost (normalised output outlines, GhostKind Added/Changed/Removed). Paint the same ghost over the real surface on the Map canvas and the Stage view while an approval is pending (SIGNAL fill at 25 %, LIVE for removed), so the person sees it in place. canvas.rs and stage.rs were off-limits to the Co-Pilot change. Done: a ui_test that a pending approval with a ghost paints a shape on the canvas, and none after Approve or Deny.
