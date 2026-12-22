---
id: make-from-blocks
title: Make your own, step 5: room effects and looks built from blocks - what appears, how it moves, what it answers to
status: open
priority: 2
area: library
files: []
depends: [make-your-own-one-door, roomfx-every-effect-gets-the-kit]
added: 2026-12-22
---
Owner 2026-12-22: 'we should have a way for users to make their own masks and room fx ... from the simple user to the most complex dev should be able to use it and customise as they want'. Part of one ladder (make-your-own-one-door): every made thing - look, room effect, face mask, game, Wall app - is made the same way, at whichever step suits the person, and a thing made at one step can be opened at the next. A stack of layers, each a sentence of blocks, no wires: WHAT (sparks, lines, petals, snow, rings, letters, a picture, smoke), WHERE (on the room's edges, on this surface, round people, from a hand, from lamps, everywhere), HOW it moves (falls, drifts, follows, grows, orbits, bursts), WHEN (always, on the beat, on a loud part, when a hand is raised, when someone comes in, when a face smiles), LOOK (colour, glow, afterglow, size, how many). The blocks are the room_fx kit's parts (crates/lumap-vision/src/room_fx/fx_kit.rs: Afterglow, light_edges_near, easing, BigMoments; paint/light.rs Bloom) made reachable, so a made effect is as good as a built-in one, and every room effect is re-expressed as recipes where they can be, which is also their documentation. Saved as the shared TOML recipe. UI/UX: each layer is one readable line ('Petals fall from the top edge, more on loud parts'); every word in it is a menu; the wall shows it live; a meter shows the time a frame takes against the budget and names the layer that costs most; 'Fewer, cheaper' fixes it in one press. Expert: every value has an address and can be driven by OSC, MIDI or a cue; a recipe can be edited as text and reloads on save. Done: three built-ins rebuilt from blocks match their films, a UI test builds a two-layer effect by choosing words, a recipe that cannot run says why on the line at fault.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: 'all fifteen' / 'the fifteen built-ins' now reads 'every room effect'; more are being added.
