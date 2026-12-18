---
id: room-games-play-on-the-wall
title: Play Echo the Room, Cool Wall, Paint the Room, Beat Catch, and Mote Fetch on a real wall
status: untested
priority: 2
area: games
gear: [projector, controller, webcam, stereo-or-surround]
session: party-multiplayer
todos: [room-games-play-on-the-wall]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect the projector to a real room with 3+ mapped surfaces (including at least one large surface to check fill glare and one shelf/ledge if testing scanned ledges).
- Pair two gamepads (Player 1 and Player 2), attach a webcam for *Steer with the camera*, and route audio to a room speaker (including a higher-latency Bluetooth/room speaker if available for Beat Catch).
- Open **Interactive -> Game Mode** and run each of the five games at **Chill**, **Normal**, and **Arcade**. Current top-of-file constants to judge against:
  - `echo.rs`: `HOLD = 1.0`, `BREATH = 0.9`, `pace` Chill `[0.65, 0.3]`, Normal `[0.45, 0.2]`, Arcade `[0.28, 0.12]`, `fill` via `Table::fill` (`0.22..=0.6`).
  - `cool.rs`: `SHOWN_BY = 0.4`, `REACTION = 0.5`, `STRIKE = 1.2`, `QUICKER = 0.94`, `[base, shortest, extra]` Chill `[4.6, 2.6, 0.0]`, Normal `[3.6, 1.8, 0.0]`, Arcade `[2.8, 1.2, 1.0]`.
  - `paint.rs`: `ROUND_SECONDS = 60.0`, `BRUSH = 0.045`, `SPREAD = 0.16`, `CLAIM = 0.6`, `PATIENCE = 3.0`, computer pace `0.35 / 0.55 / 0.85`, fill `0.75 * Table::fill`.
  - `beat.rs`: `FALL = 4.0`, `QUICK = 2.0`, `LEAST_GAP = 0.33`, `PULL = 6.0`; `reach / window` Chill `0.12 / 0.18`, Normal `0.09 / 0.14`, Arcade `0.07 / 0.1`.
  - `mote.rs`: `HOLD = 1.2`, `STILL = 0.03`, `GRAVITY = 1.6`, `OVER = 0.1`, `RUN = 0.8`, `HOP = 1.3`, `LOST = 1.4`, sway `[each, most]` Chill `[0.0, 0.0]`, Normal `[0.004, 0.05]`, Arcade `[0.008, 0.09]`.

## Steps to try

1. Play **Echo the Room** alone across Chill, Normal, and Arcade, then once with two pads as a relay. Check sequence readability, audio notes, distinct rumble patterns, and whether the top/middle words stay legible over lit surfaces.
2. Play **Cool Wall** alone and with two pads across all three difficulties. Check surge pacing, late-surge reachability across far surfaces, light-bar heat colour, and whether amber/red pulses feel glaring on big surfaces.
3. Play **Paint the Room** alone against the computer painter at all three difficulties, then with two pads. Check brush size, paint spread speed, claim threshold (`0.6`), cell fill brightness, and readability of the percentage scoreboard.
4. Play **Beat Catch** alone and with two pads, both with no song (own beat tick) and with an analysed soundtrack song played through a late speaker (`beat_for_game` consumes `jukebox.heard_place()`). Check whether notes cross the gold bar visually on the heard beat and whether the catch window feels fair at each difficulty.
5. Play **Mote Fetch** alone and with two pads taking turns at all three difficulties. Check lob arc readability, bounce/roll feel on real ledges and surface tops, Mote hop timing, and aim sway progression.
6. Enable *Steer with the camera* and try **Echo the Room** (`HOLD = 1.0` s) and **Mote Fetch** (`HOLD = 1.2` s, `STILL = 0.03`) with a tracked hand. Note any accidental resets or misfires.
7. Log observations with `python scripts/tryout.py fail room-games-play-on-the-wall --note "..."` (or `pass`), and tune only the constants supported by what was actually seen on the wall.

## What good looks like

- Words on the top bar and middle plates are readable from across the room at every phase; large surfaces do not wash out the room when lit or painted.
- Surge times in Cool Wall, paint spread and AI pace in Paint the Room, and catch windows in Beat Catch feel fair yet distinct across Chill, Normal, and Arcade.
- Beat Catch notes visibly cross the gold bar in sync with heard speaker beats without jumping.
- Camera hand hold-to-press completes reliably in both Echo the Room and Mote Fetch without forcing awkward stillness or triggering accidentally on entry.
- Every one of the five games has been played once alone and once with two pads (all five support two pads).

## Edge cases to poke

- In **Echo the Room**, hold a camera-tracked hand near the edge between two surfaces: unlike Mote Fetch (`STILL = 0.03`), Echo resets its hold timer whenever `Table::under` changes (`here != self.hold.on`). Check whether hand jitter near a gap breaks the 1.0 s hold.
- In **Echo the Room**, start a turn with Player 1's hand already resting on a surface and verify it does not fire until moved off and back on.
- In **Cool Wall**, check a room where surfaces sit at opposite ends of a wide stage to verify `least_time()` leaves enough reaction + travel time after all hot surfaces begin heating.
- In **Beat Catch**, switch songs or scrub mid-round while notes are falling and verify notes keep falling smoothly without teleporting.
- In **Mote Fetch**, throw at steep surfaces and between ledges to confirm steep tops are skipped when flatter ones exist and lost balls reset the streak cleanly.
