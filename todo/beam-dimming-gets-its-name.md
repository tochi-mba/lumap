---
id: beam-dimming-gets-its-name
title: Beam dimming is called that on its tick box, and says once that it is a comfort
status: open
priority: 1
area: vision
files: [crates/lumap-app/src/editor/panels/steps/beam_ui.rs, crates/lumap-app/src/editor/ui_tests/beam_tests.rs, crates/lumap-core/src/project/camera_slot.rs, docs/ordinary-names.txt]
depends: []
added: 2026-12-22
---
The tick box still says 'Eye-safe beam dimming with CAMERA' (beam_ui.rs:17). D1: the name is 'Beam dimming', never 'Eye-safe'.

Done looks like: the box reads 'Beam dimming with CAMERA'; no label, hover, guide page or doc comment says eye-safe (also several-cameras.md:161, party.md:73, scene.rs:71, post.wgsl, beam.rs:1); the first tick asks 'This is a comfort, not a safety device. Do not look into the lens, and keep small children away from it.' with *I understand* before it turns on, and the sentence stays on the card. A preference remembers the answer, not the show file. UI test: ticking alone does not switch it on; I understand does; a second camera does not ask again.

Held when written: docs/ordinary-names.txt (first crew).

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`, `docs/rig/several-cameras.md`, `docs/perform/party.md`, `docs/terms.json`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
