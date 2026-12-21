---
id: consent-quirks-to-confirm
title: Confirm or drop two consent quirks named in a review
status: open
priority: 3
area: session
files: [crates/lumap-session/src/state/consent_keep.rs]
depends: []
added: 2026-12-21
---
Two claims the fetch-count task could not confirm in the code: a failed tick still counts as touched, so saving writes off over the file's yes; each Atmosphere recall that drops a widget writes the consents book once. Confirm each with a test, fix or document, or drop.

## Docs & ADRs to update
None expected.
