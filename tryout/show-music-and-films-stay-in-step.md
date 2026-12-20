---
id: show-music-and-films-stay-in-step
title: Show sync - the music waits for a stalled film, the film waits for the music, and live DJ mode never pauses
status: untested
priority: 2
area: show
gear: [projector, stereo-or-surround]
session: audio-rig
todos: [show-av-sync-and-mutual-buffer-lock]
added: 2026-12-20
last_tested: ""
---

## Setup

- A show with one song on the Music card and at least two cues, one of which puts a long film (a few minutes, ideally a large file on a slow USB stick or network folder) on a surface.
- The projector open, sound coming out of the speakers, and the Practice Wall or the real wall in view.

## Steps to try

1. On the Music card, check that **Audio and video sync** says *Keep audio and video locked (wait on buffer)*.
2. Press **GO** on the cue with the film. Watch the status bar: *Syncing audio & video...* may show for up to 2 s before both start together.
3. While the film plays, make it stall: pull the USB stick for a second and put it back, or copy a big file to the same disk.
4. Watch and listen: the music should fade out softly (no click), the status should say *Waiting for* the film, and both should carry on together when the film catches up.
5. Switch **Audio and video sync** to *Never pause audio (live DJ)* and make the film stall again.
6. Let the show run for 10 minutes and compare a beat in the song with a cut in the film at the start and at the end.

## What good looks like

- In the strict mode a stall pauses the music without a pop, and the music and film start again on the same frame.
- In live DJ mode the music never stops; the film jumps to where the music is when it recovers.
- After 10 minutes the film and the song are still in step (no drift you can see or hear).

## Edge cases to poke

- Remove the film file for good while it plays: after about 8 s the show should go on with a plain warning, not hang.
- Change the mode while the show is locked live: the chooser should be greyed out until the unlock.
- Undo after changing the mode: the old mode should come back.
