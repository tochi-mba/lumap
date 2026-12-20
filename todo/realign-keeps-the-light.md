---
id: realign-keeps-the-light
title: A re-aligned scan keeps its direct light, and the results tell bounced glow from real shadow
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/follow/realign.rs]
depends: []
added: 2026-12-20
---
follow/realign.rs builds the new scan with ScanData::build and never calls set_light, so after a re-align or a put-back 'not reached' falls back to the brightness rule and direct.png and glow.png are removed. Pass the direct light and glow that match the new photos, with a test that a glowing shadow stays unreached. Also: the results' unreached layer shades a glowing shadow and a dark one alike; a softer tint where glow.png marks it would tell the person a pale wall lights the shadow.

## Docs & ADRs to update

- The page that explains it (docs/rig/scan-details.md, docs/interactive/companion.md or docs/interactive/phone-remote.md); CHANGELOG.md.
