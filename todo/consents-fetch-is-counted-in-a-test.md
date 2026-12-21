---
id: consents-fetch-is-counted-in-a-test
title: A test counts that no fetch leaves before a tick
status: open
priority: 3
area: session
files: [crates/lumap-session/src/state/consent_review_tests.rs]
depends: []
added: 2026-12-21
---
a_stored_atmosphere_in_a_sent_show_never_fetches_before_a_tick checks the switch is off, not that no request was made, because the weather fetcher can only be swapped inside lumap-sources. Add a fetcher seam there and count. Also: docs/developers/companion.md should say the lab cannot turn the camera on for a saved show; a failed tick still counts as touched, so saving writes off over the file's yes; each Atmosphere recall that drops an ambient widget writes the consents book once.

## Docs & ADRs to update
docs/developers/companion.md
