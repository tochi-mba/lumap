---
id: a-show-made-to-be-filmed
title: A creative show made to be filmed: every 10 seconds is a shot worth cutting into a promo video
status: later
priority: 2
area: media
files: [.claude/skills/lumap-show/SKILL.md]
depends: []
added: 2026-12-15
---

The owner's wish (2026-12-15): a creative show that looks superb on his wall, so that shots from it make more promo videos.

What it is: a show of three to five minutes built for the camera. Each scene is one clear idea that reads in a second without sound and has a start, a turn and an end inside about 10 seconds, so that it can be cut out whole. The real things in the room play the parts (the door, the switch, the egg box, the cupboard), because that is what no render can copy.

How:
1. Before drawing, write the shot list: for each scene what is filmed, from where, wide or upright, close or whole, and the one thing a viewer tells a friend. At least ten shots, four of them upright, two that loop without a seam.
2. Use different strengths of lumap: depth that looks real from the camera's place, light that keeps to real edges, something that goes behind a real edge and comes out again, a hit on the beat, a room effect on the ledges, a game or a controller lamp, and one blackout.
3. Make it for the lens: thick shapes, strong colour, no thin white lines that burn out, a dark room, content sharp where the projector is sharp. In the first videos pale daylight shots and a small bright figure read worst, and the Christmas door and the tree with its roots read best.
4. Our own music and sound, made to the same clock, so that nothing needs a licence.
5. Follow the lumap-show skill: scan, fit, prove the outlines on the wall, then draw. Keep each scene as a cue of its own, so one shot can be run again alone.

Film it with the owner there and only when he asks for it: shows are not recorded otherwise. Use the phone's normal camera at its best setting, propped still, beside lumap's own recording. No people, reflections, readable labels or screens in the picture.

Done when: the show runs on his wall, the ten shots are filmed sharp, and he has picked the ones for the next videos.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
