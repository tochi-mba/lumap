---
id: tool-where-you-sit
title: Set-up tool: Where You Sit, lumap learns your seat for its 3D pieces
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-core/src/illusion.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

A viewpoint can only be saved through the lab today, so every 3D piece needs this or a plain Looks
right from here button.

Kind: tool, and a party trick. Goes on: the whole projector (needs a scan with something standing
off the wall).

Pitch: A broken ring lies in pieces over the wall, the door and the wardrobe; from your sofa, push
the stick until the pieces join, and now lumap knows where you sit.

The moment: The pieces click into one perfect ring floating in the air, and everyone else in the
room still sees rubbish.

How it works: The ring is one circle laid over things at different distances. The part on the main
wall stays put. Each piece on something nearer slides as you push the stick, by how far the scan
says that thing stands off the wall. Only when the stick matches your eyes do all pieces meet.
Thick pieces first, then a thin ring for the fine fit. What is saved is a viewpoint, so the Globe,
the Box hole and the 3D sprite look right from your seat and not from where the phone stood.
Afterwards it can stay up as a trick: "stand anywhere, find the spot". No scan or a flat wall: it
says there is nothing here for it to break over.

Settings: `Shape` (ring / star / arrow, default ring); `Save as` (a name, default Sofa); `Leave it
up as a game` (on/off, default off).

Built from: `ScanData::off_wall`; `SourceKind::RoomView` and
`crates/lumap-session/src/room_view.rs`; `IllusionViewpoint` in
`crates/lumap-core/src/illusion.rs`, which today is filled by a camera taken to the seat.

Hard part: The scan's distances are rough, and 2 to 8 cm of head movement is enough to break a
fine line between a near and a far door (the tables in `any-angle.md`). Use one distance per
object, not per pixel, and 14 px lines; aim for "clearly joined", not perfect.

Done when: on a synthetic room with a box, a made-up eye position is found again to within 10 cm
at 3 m; on the rig, the Globe looks round from the sofa.

Size: medium. Wow: 5.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. The distances come from the scan's off-the-wall field (`off_wall` in crates/lumap-vision/src/room_fields/mod.rs; `ScanData::off_wall` as written above was not found by grep); the room view is crates/lumap-session/src/room_view.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Where you sit** with the picture: a broken ring over a wall and a wardrobe, almost joined. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person is in their seat, so the
  stick is a controller's stick, or the arrow keys, or a pad on the phone remote.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall, large: "Sit where you always sit. Push until the pieces make one ring." When
  they meet: "That is your seat." with the name ("Sofa").
- Controls: **Shape** (*ring*, *star*, *arrow*), **Save as** (a name, default "Sofa"), **Leave
  it up as a game**. Arrow keys move by a step, with Shift by a fine step; Enter saves.
- What is saved: a viewpoint with that name (`IllusionViewpoint`, through
  `Editor::upsert_viewpoint` in crates/lumap-session/src/state/objects.rs), one undo step. A
  second seat with the same name asks: "Replace Sofa, or save as Sofa 2?"
- After saving, say what it did: "The Globe, the Box hole and the 3D sprite now look right from
  the Sofa." If the show has none: "Nothing in this show uses your seat yet."
- There is already a seat of another kind: the walkaround has **I watch from here** and **View
  from seat** (crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, `is_seat` in
  crates/lumap-vision/src/walkaround.rs). A grep on 2026-12-22 found nothing joining the two.
  Make them one seat, or say in both places which is which, before adding a third way.
- No scan, or a flat wall with nothing standing off it: the tile says "This needs a scan with
  something standing off the wall (a wardrobe, a door, a shelf)." No controller: arrow keys and
  the phone are enough.
- *Leave it up as a game* keeps it past the tool stage's 20 minutes only while somebody plays;
  it still comes off for a scan and for going live.
- Safety: 14 px lines on a dark ground, under full white, moving only when the stick moves.
- Shapes, not colours, carry it: the pieces join or they do not.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: medium, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-where-you-sit.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
