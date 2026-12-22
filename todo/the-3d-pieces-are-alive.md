---
id: the-3d-pieces-are-alive
title: The globe is a planet, the hole has somebody in it, and seats work
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/illusion.rs]
depends: []
added: 2026-12-22
---
The 3D pieces are stretched to the surface's shape, only work from a seat on a full-frame surface, and a seat with too few points looks fine and does nothing. The globe is a grid ball, the box hole empty, the sprite a logo: make a lit planet with a moon, a hole somebody lives in, a paper lantern that lights the shelf. Numbers in library-audit-creatures-2026-12-21.md in the session notes (audit: 2 out of 5).

Where it lives (checked 2026-12-22): the drawing is crates/lumap-sources/src/illusion.rs (the
globe is `globe(...)`); the kinds and the viewpoint are `IllusionShape` and `IllusionViewpoint`
in crates/lumap-core/src/illusion.rs (the globe's name is "3D Globe"); the tiles are
`Tile::Illusion` in crates/lumap-app/src/editor/panels/steps/content.rs under the Library filter
*Creatures & 3D*, with their small pictures in content_previews.rs; the piece's settings are in
crates/lumap-app/src/editor/panels/steps/pet_illusion_ui.rs. Guide:
docs/design/creatures-and-illusions.md. The numbers are in an audit file in the session notes,
which is not in the repository. `tool-where-you-sit` is the to-do for saving a seat; this one
must not build a second way.

What a person notices today: the globe is squashed when the surface is not square; a seat with
too few points looks set and does nothing; the pieces look like demos (a wire ball, an empty
hole, a logo).

What is wanted, on a real bedroom wall: (1) a lit planet with a moon going round it, in a dark
sky, that looks round from the seat; (2) a hole in the wall with somebody living in it (a light
on, a small figure that moves now and then); (3) a paper lantern that hangs in front of the wall
and throws warm light on the real shelf under it. Each starts by fading in and ends by fading
out; each is calm with no music and moves a little with it; none answers people unless a seat is
known.

Done looks like: a render test per piece at three surface shapes (wide, tall, square) shows the
planet round within 2 %; a test that a seat with too few points says so (and the inspector shows
"This seat needs 4 points. It has 2.") instead of doing nothing; a UI test in content_tests.rs
puts each piece on from its tile by name; the frame time of each at 1920x1080 measured over 200
frames and written in the change (8 ms is the target).

UI/UX: tiles *Planet*, *Somebody's hole* and *Paper lantern* (names for the owner to settle) in
*Creatures & 3D*, each with a moving picture. One click puts it on the selected surface. With no
seat the piece still looks right from straight on and the inspector says "Looks right from the
middle of the room. Set your seat to make it pop." with the button that goes there. Old shows
with Globe, Box hole or 3D sprite open as the new pieces with their settings kept. Safety: dark
ground, no full white, no flashing; the lantern's glow stays under half of full light. Blackout
and live show as for any content. Accessible names on the seat controls. Guide and CHANGELOG as
below.

Split when taken: (1) the shape fix and the honest seat (small, no new art). (2) the planet.
(3) the hole. (4) the lantern.

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.
