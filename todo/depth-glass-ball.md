---
id: depth-glass-ball
title: New 3D piece: Glass Ball, it rolls along your shelf with your room inside it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/physics/balls.rs, crates/lumap-session/src/room/solids.rs, crates/lumap-core/src/rules/shake.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: A big glass ball rolls along your real shelf, and inside it is your own room, bent and
upside down.

The moment: You lean in and find your own poster, the wrong way up, sliding round in the glass.
Then it drops off the end of the shelf, bounces on the one below, and you tilt the controller to
roll it back.

How it works: Inside the disc, 60 to 110 pixels in radius, each point looks up the scan photo at
the opposite side of the ball, with more bend toward the rim, so the whole room is in there, lit,
while the real one is dark. Add a thin bright rim, a highlight on the lamp's side, and the thing
that sells it: a shadow on the wall with a hot bright spot in its middle, as real glass throws. A
few bubbles inside turn with the roll. Ledges carry it, ledge ends drop it, and the room leans
slowly from side to side so it never just leaves. It goes out of sight only behind cover and comes
out the other side in its own time. Beats tap it along. A hand stops it. With no scan there is no
photo to bend, so it bends the content of the surface behind it and rolls along that surface's
lower edge.

Settings: Radius, 40 to 140 pixels (85). Lean, how far the room tips, 0 to 1 (0.4). Glass, clear,
amber or smoke (clear). Tilt with the controller, on or off (on).

Built from: `ScanData::photo`, `crates/lumap-vision/src/physics/balls.rs` with the solids from
`crates/lumap-session/src/room/solids.rs`, the controller's accelerometer (already read for
`crates/lumap-core/src/rules/shake.rs`).

Hard part: a white room gives a white ball. Lift the photo's contrast and colour, and bend hard
enough that the door frame, the poster and the lamp are always in view.

Walking away: it touches the wall and stands 8 to 12 cm out, so its outline holds to about 25 to
35 degrees. What you see in the glass should change as you move and does not, and nobody can tell.

Done when: a test sends a known photo through the ball and finds it inverted; the ball never
leaves the solids; from 3 m a person can name something of theirs inside it.

Size: medium. Wow: 5.

Added 2026-12-22 (to-do review): what the bar asks of a content piece.

Where it lives: 3D pieces are picked in Design, in the Library under the filter
"Creatures & 3D" (`crates/lumap-app/src/editor/panels/steps/content_features.rs`, `Filter::Creatures3d`; the section
header is in `panels/steps/content.rs`). The Snow dome is the pattern to copy for a piece with
its own settings card (`crates/lumap-session/src/room/snow_dome.rs`, `crates/lumap-app/src/editor/panels/steps/snow_dome_ui.rs`). Tile
pictures are drawn by `panels/steps/room_previews.rs` and `content_previews.rs`.

On a real bedroom wall: a ball of glass the size of a grapefruit sits on the edge of a real shelf, bright against a dark wall, with the room's photo bent inside it and a soft shadow with a bright spot under it. Everything else is black, so the room stays dark.

How it starts and ends: it rolls in from behind cover (or fades in over 2 s where there is none), lives on the ledges for as long as the piece is on, and when switched off rolls out of sight or fades over 2 s. Music and people are in the text above: beats tap it along, a hand stops it, the controller tilts it.

The tile: "Glass Ball", under "Creatures & 3D". Its picture: a clear ball on a shelf with a small upside-down room inside it.

UI/UX: the person finds it as a tile and puts it on the wall with one click, like every other
tile; a hover line says the pitch in one sentence. The settings named above are sliders and
choices on its card, each with an accessible name (`labelled_by`, `from_label`) and a parameter
address in `lumap-core::project` so OSC, MIDI, cues and undo work. With no scan the card says so
in one line with the next step ("Scan the room to let it use your shelf", linking to Rig) and the
piece runs its no-scan form, never an empty wall. Removing the tile is undone with Ctrl+Z. During
a show it draws only inside the projector's picture and never over the blackout. The phone
remote needs nothing new: it is reached wherever tiles already are. The ball shows the scan photo of the person's own room: it stays on this computer and is not sent anywhere; if the show is shared, say that the photo goes with it.

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim.

Safety: no more than 3 flashes a second whatever the music does (cap the beat's answer, as `validate.rs` warns for generators), no full white (cap the brightest part at about a third on pale things, as the task says), and no light aimed where a face would be when a person stands in it: it rests or dims under the beam-dimming rule (`docs/rig/beam-dimming.md`).

Done looks like, added: a UI test in `crates/lumap-app/src/editor/ui_tests/` (beside `room_fx_tests.rs` or
`content_tests.rs`) clicks the tile, sees the piece as the surface's content, changes one setting
by its label and undoes it; the software render of one fixed moment is a golden or a checked
picture; the guide (`docs/design/creatures-and-illusions.md`) gets a section with a picture and
`CHANGELOG.md` a line under Unreleased.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-glass-ball.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
