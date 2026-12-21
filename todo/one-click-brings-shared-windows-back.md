---
id: one-click-brings-shared-windows-back
title: One click brings a show's shared windows back
status: open
priority: 3
area: ui
files: [crates/lumap-session/src/state/screens.rs]
depends: []
added: 2026-12-21
---
Opening a show never starts a capture, on purpose: nothing shares a screen unasked. But then every shared window must be found and started by itself. When a show opens with some waiting, say once 'This show had 2 windows on the wall' with 'Show them again', naming the window each would use and asking which when it is unsure (a browser has many), or 'Open it' when it is closed. Never by itself, and never for a show somebody sent without choosing the window.

## Docs & ADRs to update

docs/design/screens.md.
