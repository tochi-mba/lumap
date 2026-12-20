---
id: remote-keeps-a-place-for-the-owner
title: A full room cannot shut the owner's phone out
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/intake.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). Four workers, 24 streams, 128 connections and 64 secure connections are shared with nothing kept for the owner (web/mod.rs 751, 336-363; intake.rs 150-210; stream.rs 25, 143; tls/mod.rs 27-29, 138-168). Keep places for Full and Show, cap per address, add an idle deadline. Also: one limit across all addresses for the six-digit PIN (auth.rs 160-208, phones.rs 458-483).

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
