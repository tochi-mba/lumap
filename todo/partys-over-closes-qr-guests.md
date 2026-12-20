---
id: partys-over-closes-qr-guests
title: Party's over also ends the guests who came by the QR code
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/phones.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). Party's over leaves QR guests connected (phones.rs 585-587; session state/control.rs 541-560; app controllers.rs 537). Make new Guest and Game tokens and close their streams, with a test through the real action.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
