---
id: roomfx-glass-lagoon-answers-people
title: Glass Lagoon answers you: ripples round you, bubbles off your lamp and away from your hand
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/nature.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-session/src/room.rs]
depends: [roomfx-glass-lagoon-core]
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

## What a person sees

With *Live camera reaction* on (it is off by default, and the card says why it is worth turning on for this effect):
- **Water answers.** Where somebody stands in the light, the water ripples outward from their outline and goes on rippling after they have gone. Never a picture glued to a hand: the camera can be half a second late or more, and water and bubbles are allowed to lag.
- **Bubbles make way.** Bubbles drift aside from a person's outline and from a raised hand, and one that is touched opens into a ring.
- **The lamps breathe.** A located controller standing in the picture (what the code calls a lamp) lets out a slow string of bubbles, and the sun glow and every highlight take their direction from the brightest one, so the whole scene has one light and it is a real one.
- **Stillness is rewarded.** A room left alone for a few minutes grows dew on its ledges; movement shakes it off.

Without the camera the effect is the same as in the core task, and the pointer plays the person in the editor.

## Where and how

Hands are in `Inputs.vision` but only Paint reads them today (`crates/lumap-session/src/room.rs`, `map_hand_to_projector`); the people's mask comes from `crates/lumap-session/src/room/shadows.rs`; ripples round people exist in `crates/lumap-vision/src/room_fx/ripples.rs` (`people`). Carry hands and movement to the effect through the same `Drive` the nature effects take; add nothing to `room.rs`, which is at its length limit.

## What must be true first

- roomfx-glass-lagoon-core has landed.
- The fault that the camera finds nobody on a dark wall (written up beside Wind Tunnel as camera-finds-nobody-on-a-dark-wall, not yet on this list's main line) decides how much of this can be trusted: an effect that lights a whole wall is the hardest case for keeping light off people. Until it is mended the card must say that the reaction needs enough light to see by.

## Done looks like

A stage run with a person walking through (the *People* run of `room_stage`) shows ripples starting at the outline and bubbles parting; a test asserts both, and that a stopped camera lets the old mask fade instead of leaving a ghost; the try-out card asks somebody to walk through, wave, and stand still for three minutes.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): The owner's rule on roomfx-glass-lagoon-core applies here too: the ripples round a person are Glass Lagoon's own water, written new; the Ripples effect's code is read to learn from, never called.
