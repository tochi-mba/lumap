---
updated: 2026-12-29
related: [safety.md, ../design/looks.md, ../design/room-effects.md]
---
# Make your own

One door for making your own look, room effect, mask, game, or Wall app, with a step for every
comfort level.

Every made thing uses the same saved form (`crates/lumap-core/src/made/`), shares the same room
inputs, and obeys the same output safety limits ([Keeping made things safe](safety.md)). Nothing
you make can change a live show until you keep it.

## The seven steps

Each step is shown in plain words, plainest first. You can jump straight to any step, and once you
make something at one step you can choose **Open at the next step** to carry it forward.

| Step | What you see | What you do | Kinds | Next step |
|---|---|---|---|---|
| 1 | [Change one I like](01-remix.md) | Move three sliders - a minute | All | Step 5 |
| 2 | [Say what I want](02-describe.md) | Tell the Co-Pilot in plain words - a minute | All | Step 5 |
| 3 | [Fill in a sentence](03-sentence.md) | Choose words to finish a sentence - two minutes | All | Step 5 |
| 4 | [Draw or bring a picture](04-picture.md) | Sketch or bring a picture - two minutes | Look, room effect, mask | Step 5 |
| 5 | [Build from blocks](05-blocks.md) | Snap simple pieces together - five minutes | All | Step 6 |
| 6 | [Write the instructions](06-write.md) | Edit a small text file - ten minutes | All | Step 7 |
| 7 | [Bring another program](07-program.md) | Connect another program you built - open ended | All | - |

In quick open (`Ctrl+K`), each kind has its own entry: *Make a look*, *Make a room effect*,
*Make a mask*, *Make a game*, and *Make a Wall app*.

## Shared room inputs

Every step reads from the same named list of room inputs (`RoomInput::fields`):

- **Scan layers**: edges (`distance`, `outward_normal`, `projectable`, `anchors`), surfaces, and
  depth (`relief`, `occluders`) when the room has been scanned.
- **People and hands**: silhouettes and hand positions when camera tracking is allowed.
- **Lamps**: placed controllers and lamps (position and colour).
- **Music**: loudness and beats from the show's music or system sound.
- **Time and mood**: time of day and the companion's mood.

A made thing with no scan or no lamps still draws something useful, and its tile states plainly
what it needs or what makes it better (`MadeThing::needs` and `MadeThing::better_with`).

## Saved files and safety

Each made thing lives in its own folder with `thing.toml`, `tile.png` (taken from the wall), and
optional images in `assets/` (`png`, `jpg`, `jpeg`, or `webp` only). Drafts keep up to 64 undo
steps and stay separate from a live show until you keep them.

Every made or shared thing passes through the locked limits in [Keeping made things safe](safety.md):
at most 3 flashes a second, large-area white cap (`0.85`), eye patches always on, and an 8 ms
frame-time guard.
