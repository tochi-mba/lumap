---
id: room-scale-sixty-second-hook-and-demo-script
title: Explain lumap as room-scale computing without a headset, with a 15-second real-room follow-me clip
status: open
priority: 2
area: site
files: [README.md, site/index.html]
depends: [site-landing-plain-language]
added: 2026-12-17
---

First-time visitors quickly understand "projection mapping", but miss why lumap feels completely different from touring VJ tools like MadMapper or Resolume: it turns a regular bedroom or living room into a calm ambient spatial computer using an ordinary projector and webcam - no VR headset, no cloud account, no VJ tax.

The plan: Lead with the 60-second room-scale story and back it up with a crisp 15-second filming blueprint.

**What:**
1. Update `README.md` and `site/index.html` hero framing (alongside `site-landing-plain-language`) to contrast zero-friction room-scale computing (walls as coordinated surfaces, body/zones as the cursor, SafeMap legibility around real furniture) with traditional stage VJ tools.
2. Add `docs/plans/demo-reel.md` laying out a concrete 15-second phone filming script covering three instant "Aha!" beats:
   - 0-5s: Walking across the room while a Follower screen / companion glides smoothly onto the wall in front of you.
   - 5-10s: Pointing or tapping a projected wall control from the couch/bed while SafeMap keeps text off clutter.
   - 10-15s: Room Breaker or a DualShock 4 wall-bounce flashing off real mapped room edges.
3. Add a clean optional muted looping clip container (`<video>` with static poster image fallback so zero large binaries are required in git) in `site/index.html`.

**Files:** `README.md`, `site/index.html`, new `docs/plans/demo-reel.md`.

**Needs:** `site-landing-plain-language`.

**Done when:** `docs/plans/demo-reel.md` exists, `README.md` and `site/index.html` reflect the clear room-scale hook without broken media/links, and `cargo run -p xtask -- check-docs` + `cargo run -p xtask -- check-site-docs` pass.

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
