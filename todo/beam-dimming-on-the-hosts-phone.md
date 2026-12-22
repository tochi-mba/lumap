---
id: beam-dimming-on-the-hosts-phone
title: The host's phone shows that light is kept off people, or that the camera is lost
status: open
priority: 3
area: vision
files: [crates/lumap-control/src/web/wire.rs, crates/lumap-control/assets/remote.js]
depends: [beam-camera-lost-is-thirty-percent]
added: 2026-12-22
---
The phone page knows nothing of beam dimming. One line on the host's page only: 'Dimming on people: on' or 'camera lost'. No control. From `beam_notes` or the state beside it.

Held when written: all of crates/lumap-control (first crew). Done looks like: a page test in tests/remote/ for both words, and a guest's link does not get the line.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`, `docs/perform/` page of the phone remote; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
