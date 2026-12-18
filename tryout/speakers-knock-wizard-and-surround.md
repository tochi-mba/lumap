---
id: speakers-knock-wizard-and-surround
title: Speaker topology detection, 3-knock Find my speakers wizard, and surround spread
status: untested
priority: 1
area: audio
gear: [stereo-or-surround]
session: audio-rig
todos: [sound-knock-where-are-your-speakers, sound-surround-set]
added: 2026-12-18
last_tested: ""
---

## Setup

- Connect your stereo, 5.1, or 7.1 speaker rig (or switch Windows sound output between laptop mono/stereo and surround AVR/interface).
- Open lumap **Settings -> Speakers**.

## Steps to try

1. Inspect the detected topology badge (`Mono`, `Stereo`, `4.0`, `5.1`, or `7.1`) and verify the honest capability banner matches your hardware.
2. Run the guided 3-knock **"Find my speakers"** wizard: knock/tap near each speaker as prompted and confirm speaker positions update on the room diagram.
3. Run the round-the-room chime check; if Left and Right are swapped in your room wiring, toggle **L/R swap** and re-test the chime order.
4. Play a stereo music track and toggle **Spread stereo songs to surround** (*Songs all round*); verify `< 80 Hz` bass routes cleanly to LFE on 5.1/7.1 without muddying dialogue.

## What good looks like

- Each speaker in the room diagram chimes in physical clockwise/room order after calibration.
- **L/R swap** flips left/right channels immediately across audio sinks, Game Kit, and spatial emitters.
- On a stereo or mono setup, surround-only claims are honestly downgraded in the banner with no silent clipping.

## Edge cases to poke

- Unplug or switch the Windows default audio device mid-session and confirm topology re-detects cleanly without crashing.
- Test the wizard in a noisy room or knock softly to verify timeout/retry messaging is helpful rather than hanging.
- Toggle *Songs all round* on a mono output and verify graceful centered downmix.
