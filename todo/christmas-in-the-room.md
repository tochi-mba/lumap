---
id: christmas-in-the-room
title: New room effect: Christmas, the whole room dressed in light
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-22
---
Asked for by the owner on 2026-12-22, for this Christmas. Real shelves, frames and doors get strings of lights and garlands that hang from their own edges, snow settles on the ledges, and a tree of light grows on the barest part of the wall. Controllers hang baubles and light the star. The big moment lights the tree. Nothing is asked for: it is beautiful by itself all evening. Several controllers and no controller, no camera, no scan, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

State: the work is on a branch on the owner's computer (see the note at the end) that this
checkout cannot see. Before anything else, get that branch pushed or its commits brought
over; do not start again from nothing. Nothing named Christmas was found by grep in
`crates/lumap-vision/src/room_fx/` here (the word is in `lumap-core/src/looks/
occasions.rs`, a look, not this effect).

Where it lives: room effects are in `crates/lumap-vision/src/room_fx/` (kit: `fx_kit.rs`,
`light_kit.rs`; vines, fireflies and lamps are the nearest relatives) and are run by
`crates/lumap-session/src/room.rs` and `room/`; ledges and corners come from
`crates/lumap-vision/src/room_fields/anchors.rs`; the tile is under *Room FX* in Design,
**Library** (`panels/steps/content_features.rs`, `room.rs`); the big moment is the `E` key
(`room/moments.rs`); stills and frame times come from
`crates/lumap-session/examples/room_fx_sheets.rs`, which times every frame it draws.

On a real bedroom wall: the wall stays dark. Warm small lights hang in swags from the top
edge of the shelf, the picture frame and the door, each bulb a soft dot. A thin green
garland follows the same edges. Snow gathers slowly as a pale line on every ledge. On the
barest stretch of wall a tree of light grows over the first two minutes and then stands.

How it starts and ends: click the tile. Lights come on string by string over 10 s; the tree
grows; it then runs all evening with slow changes (a bulb twinkles, snow slides off a
ledge every few minutes). Taking it off the surface fades it in 2 s.

Music and people: with a song, the strings breathe on the bar and one string chases on a
loud passage; with no music it twinkles by itself. A controller's light hangs a bauble
where it points and the trigger lights the star; with several controllers each has its
own bauble colour; with none, baubles appear by themselves over the evening. With a
camera a hand near a string makes its bulbs sway. With no camera and no scan it hangs the
strings along the top edges of the mapped surfaces and puts the tree in the largest one.

Done looks like:
- Tests in `room_fx`: strings hang only from real ledges or surface tops; nothing is drawn
  across a depth step; the tree is placed on the barest area and never over a mapped
  thing; the same seed gives the same room; the effect kit's own checks pass.
- A UI test in `ui_tests/room_fx_tests.rs` finds the tile by name, applies it and sees
  light in the frame; with no scan it still draws.
- The flash test: twinkles and the big moment stay under 3 flashes a second measured on
  the drawn frames, as `generator/flash_tests.rs` does for generators.
- Frame time: 8 ms a frame at the projector's size on the show laptop, read from
  `room_fx_sheets` (it prints the times) and from the status line while it runs; the
  numbers are in the pull request.
- Somebody who did not write it looks at the stills and says what they see; on the real
  wall it is a try-out card, ticked by a person.

UI/UX:
- Tile name: **Christmas**. Tile picture: a shelf edge with a string of warm lights and
  snow on it, on dark, readable at tile size.
- Settings on its card, each with a name and plain words: *Lights* (few to many), *Snow*
  (off to deep), *Tree* (on or off, and *Move the tree* to drag it), *Colours* (warm white,
  many colours). Defaults look right with nothing touched.
- Dark wall, dark things: where a ledge is too dark to show, the string still hangs and
  says nothing. No scan: one quiet line on the card, "Scan the room and the lights will
  hang from your real shelves", with the scan button.
- Leaving it running: nothing drifts, grows without end or gets brighter over hours; after
  the night hour it dims with the room as other effects do.
- In a show: it can be a cue's content; `E` gives the big moment (the tree lights from the
  bottom up, about 3 s). Blackout hides it. Nothing of the card is on the wall.
- Safety: no full white (bulbs are warm and capped), no strobe, nothing aimed at the bed's
  height more brightly than the rest.
- Docs: `docs/design/room-effects.md`, `docs/design/library.md`; CHANGELOG. It is for this
  Christmas: say in the hand-back what was looked at and what was not.

Size: one change if the branch is found. If it is lost: 1. strings, garlands and snow on
ledges; 2. the tree; 3. controllers and the big moment.

## Docs & ADRs to update

docs/design/room-effects.md and the Library page that lists the room effects.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/christmas-room at f317cb0e in the repository at the clone on the owner's PC (not pushed, not in PR 65). Asked for by the owner on 2026-12-22 for this Christmas, with the wish that it be audited and amazing. Its agent was still writing at the time of this note: check the branch for commits and Downloads\lumap visuals\christmas for stills. Then as the other effects: build lumap-session example christmas_sheet (test-sandbox), look, have someone who did not write it judge it, merge.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
