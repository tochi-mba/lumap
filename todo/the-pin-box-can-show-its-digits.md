---
id: the-pin-box-can-show-its-digits
title: The phone's PIN box can show the 8 digits being typed
status: open
priority: 2
area: remote
files: [crates/lumap-control/assets/remote.html, crates/lumap-control/assets/remote-link.js, crates/lumap-control/assets/remote-window.js, tests/remote/link.test.mjs]
depends: []
added: 2026-12-22
---
Found by reading, 2026-12-22 (second reading of pairing-pins-of-eight-digits). The PIN boxes on the lock card (`pin-input`) and in a window's controls (`window-pin`) hide what is typed and have no way to show it; the one under **This phone** shows it. Eight hidden digits are easy to get wrong, and five wrong ones cost a wait. Add a button beside both hidden boxes, "Show the digits", that becomes "Hide the digits", off each time the card opens. Done: page tests that it shows, hides, and is off again after the card is opened anew. UI/UX: a touch target of the usual size, named for a screen reader, the box keeps its place. Docs: docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: docs/interactive/phone-remote.md.
- UI copy, glossary & validation: `site/` regenerated with `cargo xtask docs`.
- Architecture Decision Record (ADR / Plans): none expected.
