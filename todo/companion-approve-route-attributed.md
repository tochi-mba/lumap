---
id: companion-approve-route-attributed
title: A Co-Pilot card cannot be approved by a program holding the full link
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/routes.rs]
depends: []
added: 2026-12-20
---
RemoteCommand::AssistantApprove (the phone's Ask panel, Full only) is not attributed. A full token with no paired phone, which is an outside AI since the companion fixes, can still approve a Co-Pilot card, including a companion run's card, and that approval now feeds dispatch_approved. Attribute it like the companion requests (routes.rs about line 518, lumap-app editor/frame.rs about line 108): only a paired phone or lumap itself approves. Test through the real route. Also decide whether a spoken yes should only answer an ask raised by voice or in lumap.

## Docs & ADRs to update

- docs/developers/companion.md, docs/interactive/phone-remote.md; ADR 0007; CHANGELOG.md.
