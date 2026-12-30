---
updated: 2026-12-30
related: [safety.md, ../design/looks.md, ../design/room-effects.md]
---
# Make your own

One door for making your own look, room effect, mask, game, or Wall app, with a way in for every
comfort level.

Every made thing uses one shared saved format, reads from the same room inputs, and obeys the same
output safety limits ([Keeping made things safe](safety.md)). Nothing you make can change a live
show until you keep it.

## Available today in lumap 0.17.1

Three ways to make or customise things are wired in the app today:

- **Change this** on a Library tile opens quick plain-word remix sliders ([Change one I like](01-remix.md)).
- **Make your own game** on the Game card builds a playable room game from a sentence ([Make your own game](../interactive/own-game.md)).
- **Make your own app** in the Library's **Wall apps** shelf builds a Wall app from a sentence ([Make your own app](../interactive/own-app.md)).

**Note:** the remaining pathways below describe the planned unified Make workflow. Their shared
file format and safety checks exist underneath, while their dedicated editor screens and quick-open
commands are not wired yet.

## The seven pathways

Each pathway is shown in plain words, plainest first.

| # | Pathway | What you do | Kinds | Status in 0.17.1 |
|---|---|---|---|---|
| 1 | [Change one I like](01-remix.md) | Move plain sliders on a tile - a minute | Looks, room effects, Wall apps | Available via **Change this** |
| 2 | [Say what I want](02-describe.md) | Tell the Co-Pilot in plain words - a minute | All | Planned (use [Co-Pilot](../interactive/co-pilot.md) today) |
| 3 | [Fill in a sentence](03-sentence.md) | Choose words to finish a sentence - two minutes | All | Games and Wall apps available today |
| 4 | [Draw or bring a picture](04-picture.md) | Sketch or bring a picture - two minutes | Look, room effect, mask | Planned |
| 5 | [Build from blocks](05-blocks.md) | Snap simple pieces together - five minutes | All | Planned |
| 6 | [Write the instructions](06-write.md) | Edit a small text file - ten minutes | All | Planned |
| 7 | [Bring another program](07-program.md) | Connect another program you built - open ended | All | Available via [developer kits](../developers/build-on-lumap.md) |

## Shared room inputs

Made things read from one shared list of room inputs:

- **Scan layers**: edges (distance, outward direction, projectable wall area, and anchors),
  surfaces, and depth (relief and occluders) when the room has been scanned.
- **People and hands**: silhouettes and hand positions when camera tracking is allowed.
- **Lamps**: placed controllers and lamps (position and colour).
- **Music**: loudness and beats from the show's music or system sound.
- **Time and mood**: time of day and the companion's mood.

A made thing with no scan or no lamps still draws something useful, and states plainly what it
needs or what makes it better.

## Saved files and safety

Each made thing lives in its own folder with `thing.toml`, `tile.png` (taken from the wall), and
optional images in `assets/` (`png`, `jpg`, `jpeg`, or `webp` only). Drafts keep up to 64 undo
steps and stay separate from a live show until you keep them.

Every made or shared thing passes through the locked limits in [Keeping made things safe](safety.md):
at most 3 flashes a second, a large-area white cap (`0.85`), eye patches always on, and an 8 ms
frame-time guard.
