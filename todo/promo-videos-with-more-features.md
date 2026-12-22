---
id: promo-videos-with-more-features
title: Two more promo videos that show everything lumap does, with a miniature room of our own made in Blender, and more features in the first six
status: later
priority: 2
area: site
files: [docs/reference/whats-new/0-15.md]
depends: []
added: 2026-12-15
---
The owner's wish (2026-12-15): the promo videos show as many features and as much striking graphics as they can, with assets made in Blender. He says when: after the other work on the laptop is done. Six videos (two of 20 s, two of a minute, two upright) come first, without this.

What to make:
1. A wide video of about 60 s and an upright one of about 20 s whose point is everything lumap does, held together by one idea and not by a list. One to beat: a single camera move through a miniature room, where each thing the light touches is another feature and hands over to the next: the scan's stripes, edges lighting up, snow on the ledges, a clock, a message, Mote on a shelf, a controller as a lamp, players painting the wall, a show that drops on the beat, blackout. Cut to the same thing filmed on a real wall wherever there is footage.
2. The first six again, with a feature added only where it helps the story.

Rules: only features that exist and are proved on a real wall, or shown as the app's own screens. A modelled room looks like a model (paper, clay, a doll's house) and says "rendered" on the picture, so nobody takes it for a filmed one. What is projected in it comes from lumap's own renders. Every model is our own. No em dashes. Nobody in the pictures, nothing that tells where the room is. Nothing is published without the owner.

Measured on the owner's laptop (4 cores, Intel UHD graphics, 2026-12-15): Blender 5.3 with Eevee, 32 samples, a room of 60 boxes at 1920x1080 took 13.5 s a frame with the processor at 99 % from other work, after 87 s for the first. At that rate 60 s at 24 frames a second is about 5.5 hours. Measure again with nothing else running and with the real scene, then render overnight, one file a frame, so that a stop costs nothing.

Done when: the owner has seen and heard both new videos and the six, and said they are right.

## Docs & ADRs to update

- User documentation pages:
  - `docs/reference/whats-new/0-15.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided and agrees with this to-do: nothing is recorded unless the owner asks; nobody in the pictures.
