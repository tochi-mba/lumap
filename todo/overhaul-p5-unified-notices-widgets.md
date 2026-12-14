---
id: overhaul-p5-unified-notices-widgets
title: Phone endpoint for the Message board widget (rest of the notices/widgets overhaul)
status: open
priority: 2
area: ambient
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.js, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-12
---
Done already: the one notification road (`lumap-session/src/state/notify.rs`: computer toasts,
webhook, OSC, phone, commands, test buttons and rules all go through `NoticeGate`), every
`SourceKind::Widget` renderer, style packs and room light on widgets, gallery fonts.

What remains:
- `POST /api/widget/message` (body `{"source": "<id>"?, "text": ".."}`) on the phone remote that
  sets the `text` of a Message board widget (the first one when no id is given), through the
  existing `/source/<id>/text` parameter so undo and OSC feedback work; a small box on the
  phone page to send it; a route test in `crates/lumap-control/src/web/tests.rs`.
- Photo frame: confirm the files are read off the frame thread (`widget/files.rs` watches
  mtimes; check nothing blocks a frame on a slow disk).
