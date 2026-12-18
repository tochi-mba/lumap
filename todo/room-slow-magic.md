---
id: room-slow-magic
title: Four room effects made for a camera that is seconds late
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/paint/mod.rs]
depends: []
added: 2026-12-15
---

The plan: Slow magic.

**What:** A handful of things made for a camera that is 1 to 4 s late, so that lateness is the
charm.
**Why the user would notice:** The room answers people beautifully with the phone they already
own.
**How:** Four that use only what exists after proposals 1 to 3, and that I did not find on the
to-do list:
- **Warm trail:** where you walked, the wall glows like embers and cools over 20 s. Late by
  nature.
- **Echo line:** draw a line in the air; three seconds later the wall draws it back in light,
  smoothed, with a pencil's sound from the laptop. The whole stroke is known by then, so it can be
  made perfect: no shake, no lag to see.
- **The room leans to you:** whatever is on the wall brightens by a quarter on the side where
  people are, over 4 s.
- **Hold to wake:** a ring of light breathes slowly as an invitation. A still hand for 2 s opens
  it. It was moving already, so nobody sees the moment when the camera caught up. Rule for all:
  change over seconds, never in a blink; never put the light *on* a moving hand; show at once what
  lumap knows at once (sound, a ring), and bring what the camera knows later.
**Files:** `vision/room_fx/`, `vision/paint/mod.rs`; the library.
**Needs:** `what-the-camera-should-see`; a scan.
**Risk and fallback:** No camera: each has a quiet version that wanders by itself.
**Done when:** Each is judged on the wall with the pictures held 2 s late on purpose, and nothing
on the wall looks like a mistake.
**Size:** medium. **Value:** 4. **Sure:** 3.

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
