---
id: hold-here-touch-here
title: Buttons of light on the wall: hold a hand on one, or touch it
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs]
depends: [things-that-answer-people]
added: 2026-12-15
---

The plan: Hold here, then touch here.

**What:** Buttons of light on the wall. First: hold your hand on one while a ring fills. Then,
where it can be trusted: touch.
**Why the user would notice:** The wall has buttons. No app, no phone, no teaching.
**How:**
- **Hold here.** A surface or a pin becomes a button with an icon and an action. Something
  covering more than a quarter of it (`what-the-camera-should-see`) starts a ring after 150 ms
  that fills in 0.8 s; 1.5 s for weighty things. lumap's own clock draws the ring, so it runs
  smoothly although the camera is late; when the camera later says the hand left, it runs back.
  After firing, the hand must leave before it can fire again. Place: at least 12 cm wide, at hand
  height, taken from the scan's sizes. With a late camera the ring also starts late, so the button
  says *Hold* from the beginning.
- **Touch here.** When covered, and the camera's delay is under 400 ms, change the button's colour
  for one or two pictures and compare. Covered cells that did *not* change are shadow; little
  shadow means touching. Ask for the same answer twice. The scan gives each button its size and
  slope, so the limit is worked out per button; VIRTOS used 8 % of an 8 to 12 cm button as its
  limit.
- With a slower camera, touch is not offered. The card says: "This camera is 1.6 s behind. Hold
  works; touch needs a quicker camera."
**Files:** new `vision/wall_button.rs` (pure); `session/vision.rs`; a button kind for surfaces or
pins in `core/project`; the card of `things-that-answer-people`.
**Needs:** `what-the-camera-should-see`, a scan, and the camera standing well to one side of the
projector, or the shadow hides behind the hand. The scan knows whether it does.
**Risk and fallback:** In a dark room the published method failed for 6 to 19 % of touches;
holding is always there as well. Dark or patterned walls: hold only.
**Done when:** Tests with drawn hands and shadows at 0, 2 and 5 cm from a wall: only 0 is a touch;
one hold is one press at delays of 0.1 and 2 s. Visible: a light switch made of light.
**Size:** large. **Value:** 4. **Sure:** hold 4, touch 2.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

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
