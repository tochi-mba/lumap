---
id: glass-lagoon
title: Glass Lagoon - calm aqua water, glossy bubbles and sky ribbons on real shelves
status: untested
priority: 2
area: library
gear: [projector]
session: dark-room-projector
todos: [roomfx-glass-lagoon-core]
added: 2026-12-26
last_tested: ""
---

Takes about 10 minutes. Room lights dimmed. No camera required, though a camera check verifies
nobody is lit in the face when standing in front of the wall.

## Setup

- A projector pointed at a wall with at least one scanned shelf or horizontal ledge (and a second
  pass with no scan).
- Design workspace open, **Library** tab, filter **Room FX**.

## Steps to try

1. Type `aero` and then `bubbles` in the Library search box. *See:* **Glass Lagoon** appears for
   both queries, with a calm water-line and bubbles tile picture.
2. Click **Glass Lagoon** to put it on the whole wall. Watch for 60 seconds.
3. Press **Big moment now** (or `E`) twice in a row.
4. Stand in front of the wall if a camera is watching and check whether the effect darkens over
   your shadow.
5. Repeat briefly on a bare unscanned wall.

## What good looks like

- Glass bubbles read clearly as glossy glass (thin rim, crisp upper-left glint, softer lower-right
  glow) from about 3 metres away.
- The water line stays level across the wall with a gentle swell, never slanted or jumpy.
- The slow sky ribbons and rising water feel calm and restful rather than dull or busy.
- Pressing **Big moment now** releases a gentle shoal of bubbles with zero harsh flash and zero
  saturated red anywhere on the wall.
- Dry shelves above the water show irregular short grass and dew; submerged shelves show a wet aqua
  highlight.
- Nobody is lit in the face when the camera sees them.

## What a fail looks like, and what to note

- Any flash or sudden jump in brightness when hammering `E` or the beat.
- Any saturated red tint, evenly spaced marching stripes, or glowing rectangle at the border of
  the light.
- Bubbles looking flat or invisible from across the room.
- On a very dark wall, note whether the camera still hides people from the people mask (known
  upstream dark-wall fault outside Glass Lagoon).

## Edge cases to poke

- Pale white wall vs dark painted wall (peak light stays softer on the pale wall).
- Speed set to `0`, `-1`, and high values: real-time rise limiter still prevents flashing.
- Keep-dark clutter zone on the wall stays completely dark.

## Back to normal

- Press `Ctrl+Z` (Undo) to take **Glass Lagoon** off the wall.

## Where this stands

- The pure-Rust renderer, block rise limiter, tile picture, occasion search words, and unit tests
  are in the tree; real-rig distance readability, level water check, and calm-vs-dull pacing are
  still untested.
