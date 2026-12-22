---
id: people-welcome-on-a-surface
title: People welcome: a surface may keep its light on people, but never on their heads
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/beam.rs, crates/lumap-app/src/editor/beams.rs]
depends: [beam-patch-as-wide-as-the-camera-is-late, shadow-body-or-only-dark]
added: 2026-12-22
---
The last piece, for costumes and shadow games: a tick on a surface that leaves the light on people there, except the top quarter of each shape plus 10 cm.

This puts light on people on purpose, which D1 does not list among its exceptions (a followed face is the only one). Ask the owner before starting; until then it stays unwritten. The top quarter of a shadow is not surely the head (arms up, somebody bending, two people as one shape): where the head is not sure, the whole shape goes dark.

Done looks like: the owner's yes in this file; a drawn person with arms up, one bending and two together, none with light on the head; the tick's hover 'Light stays on people here (costumes, shadow games). Heads are still kept dim.'; an optional field in the show file.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`, `docs/ambient/presence.md`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
