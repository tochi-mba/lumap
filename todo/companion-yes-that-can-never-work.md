---
id: companion-yes-that-can-never-work
title: A yes to the companion works for what the rights table says it does
status: open
priority: 1
area: companion
files: [crates/lumap-core/src/companion/rights.rs]
depends: []
added: 2026-12-21
---
The rights table (companion/rights.rs, ADR 0007) puts fifteen commands under 'Says it, waits for a yes' whose command scope is LocalUi, which no companion actor is allowed, with or without a yes: StoreCue, GoLive, LeaveLive, ApplyRoomEffect, SelectSurface, AddSurface, RenameSurface, ApplyLook, SetOverlay, OpenWindow, CloseWindow, ToggleProjectors, Undo, Redo, Save. Found when a CI test dispatched GoLive as the companion and was refused. Verify through the real path what happens after the owner's yes for each. Rule decided 2026-12-21: Go live, leaving live and Undo are Never for the companion (the guides already say a message with go live, stop show or undo in it is refused before the companion sees it); the rest must really work after a yes, or be moved to Never with a reason. A test walks every command and fails when the table promises a yes that dispatch refuses.

## Docs & ADRs to update

docs/adr/0007 (the rights table), docs/interactive/companion.md, docs/interactive/phone-remote.md.
