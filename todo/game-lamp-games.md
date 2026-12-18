---
id: game-lamp-games
title: Lamp games: Keep the flame, Hot and cold, Pass it on, with a controller as the only lamp
status: open
priority: 3
area: game
files: [crates/lumap-session/src/scan/beacon.rs]
depends: []
added: 2026-12-15
---

The plan: Lamp games.

**What:** games with a controller as a real thing in the room, its light bar the only lamp. *Keep
the flame*: put the pad down somewhere, the wall glows round that spot, and moths come for it.
*Hot and cold*: one hides the pad, the others search while the wall grows warmer and the pad hums.
*Pass it on*: the pad ticks faster, and whoever holds it at the bang is out.
**Why the user would notice:** the light on the wall belongs to the real light on the shelf.
**How:** two senses for two jobs. The pad feels that it was lifted, carried or put down within
about a third of a second (C `pad_live.rs:168-187`). The camera then says **where**, once, when it
has been still for half a second. That takes two camera delays and about 0.7 s, so the games are
built in turns and the wait is part of the spell ("the lamp is taking root"). `Beacon` gets
`locate_one(id)` for a running game, dark for that one pad only and with the wall dimmed, beside
the search that is refused in a show. *Pass it on* needs no camera at all. The wall's glow is the
light of `light-lantern` with its lamp at the found place, so shadows fall away from the real pad.
**Files:** `scan/beacon.rs`, `state/{lamps,pad_live}.rs`, `arcade/lamp.rs`. **Needs:** C merged;
`light-lantern` for real shadows, a plain round glow until then.
**Risk and fallback:** Xbox pads have no light bar and no motion: they can only play *Pass it on*.
Not found: "I cannot see it. Put it where the camera can", with the last place kept.
**Done when:** a test moves a fake pad and the glow follows after it is put down, never while it
is carried; found again in under 2.5 s with a 0.5 s camera.
**Size:** medium. **Value:** 4. **Sure:** 3.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
