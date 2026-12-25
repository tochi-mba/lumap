---
id: game-lamp-games
title: Lamp games: Keep the flame, and Hot and cold, with a controller as the only lamp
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

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-session/src/scan/beacon.rs (finding a controller by its light), crates/lumap-session/src/state/pad_live.rs and lamps.rs exist; `arcade/lamp.rs` does not. Games are listed in `GameKind` (crates/lumap-core/src/arcade/games.rs) and shown on the Game card (crates/lumap-app/src/editor/panels/steps/game.rs). "C" in the text above is the controllers work, merged since.

**On the wall:**
- *Keep the flame*: a dark wall, a warm round glow about a hand wide where the pad lies, moths drifting to it. Lift the pad and the glow sinks to an ember; put it down and after about a second it "takes root" there. It ends when the moths are all home, about three minutes.
- *Hot and cold*: the whole wall goes from deep blue to warm orange as the seekers come near (slowly, never a flash), and the pad hums. It ends when somebody lifts the pad: a burst of soft sparks and the time taken.
- *Pass it on*: a ring on the wall ticks faster; at the bang (a swell over a quarter of a second, not a flash) the holder's colour drops out. It ends with one left.

**UI/UX:**
- Where: Interactive workspace, Game card, three tiles: "Keep the flame", "Hot and cold", "Pass it on", each with how many play.
- Tiles say what they need on the tile: "Needs a controller with a light bar and a camera" (the first two); *Pass it on* needs only controllers. Xbox pads: "This controller has no light, so it can play Pass it on".
- Words while playing: "The lamp is taking root" (the wait is said, not hidden), "I cannot see it. Put it where the camera can" with the last place kept. No jargon: never "beacon" or "locate".
- Looking for the pad dims the wall for a moment: only inside these games, only for that pad, never in a live show outside the game. `Stop game` and Esc stop it at once; Blackout works.
- Phone remote: start and stop like the other games.
- Spoken names for the tiles and for the state ("lamp found", "lamp lost").

**Safety:** the pad's light bar and the wall's glow stay low (no full white); warm to blue changes take two seconds or more; the tick of *Pass it on* is sound and a moving ring, not a flashing wall; the bang is never more than one swell a second.

**Frame time:** a glow and a few moths: 8 ms at 960x540, measured as for the other games. Looking for the pad runs on the camera's worker, never on the frame.

**Done looks like, besides the test above:** `every_built_in_game_has_a_tile_that_plays_it` covers the three tiles; a UI test sees the greyed tile and its reason with an Xbox pad only; docs/interactive/each-game.md has the three; CHANGELOG.md has a line.

**Written 2026-12-22, part 1: *Pass it on*** (crates/lumap-core/src/arcade/pass_it_on.rs). One
controller goes round; whoever is handed it presses to take it, which is how lumap knows who holds
it. It needs no camera, no light bar and no motion sensing. After a bang the next round waits for
that press, and no press changes the wall within 0.6 s of the last change.

**What is left, in this order:**
1. `BeaconScan` finds one lamp for a running game (`locate_one(id)`), with its test: never while
   the controller is carried, found again in under 2.5 s with a 0.5 s camera. Read in the code
   2026-12-22: finding a controller today turns every light bar off, not only one
   (`Lighting::Only`), is refused while `show_mode` is on (`beacon::tick`), and the projectors are
   already wholly black while it runs (`beacon_running` in crates/lumap-app/src/editor/outputs.rs).
   So for audit C27 the one behaviour is the one that exists, a black wall for the two looks: a
   game needs no dimming of its own, only to say "The lamp is taking root" on the laptop. This
   part changes light and what the wall shows in a show: build and review it, never written-first.
   Nothing may be lit by the camera's search but the light bar, and it is full white for up to 2 s:
   weigh a softer light for a controller in somebody's hand.
2. *Keep the flame*, with a plain round glow. Whether the controller was lifted comes from
   crates/lumap-session/src/state/pad_carried.rs; it takes 3 s of lying still before it counts as
   standing there (`STANDS_AFTER`), not the half second the plan above assumes.
3. *Hot and cold*.
4. For 2 and 3: the greyed tile with its reason when no controller with a light bar is on.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: Find the controller 'blacks out the wall' in what-this-camera-is-good-for and locate_one(id) runs 'with the wall dimmed' in game-lamp-games; both are scan/beacon.rs. One behaviour: say which.

Note (2026-12-22, crew4-game-lamp-games): Written 2026-12-22, not built or run: see docs/plans/untested/game-lamp-games.md

Note (2026-12-22, crew4-game-lamp-games): Reworked after the second reading 2026-12-22, not built or run: see the last section of docs/plans/untested/game-lamp-games.md
