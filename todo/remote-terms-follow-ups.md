---
id: remote-terms-follow-ups
title: The phone's ? keeps its list between visits, and the thumb bar's words are explained
status: open
priority: 3
area: remote
files: [crates/lumap-control/assets/remote-terms.js]
depends: []
added: 2026-12-20
---
The phone remote's ? fetches the term list (about 120 KB) on the first tap of each page load: keep a copy keyed by the app version so it is instant and still there when the computer drops out. GO, Hold to Blackout and Launch in the thumb bar are explained only on nearby cards, since a ? there would be dangerous: a long press on the role tag could open a 'Words on this page' sheet from the same list. Also crates/lumap-app/src/editor/ui_tests/terms_tests.rs still parses docs/terms.json itself: use lumap_core::terms::all().

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md.
