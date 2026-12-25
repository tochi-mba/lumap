---
id: show-music-and-films-stay-in-step
title: Show sync - the music waits for a stalled film, the film waits for the music, and live DJ mode never pauses
status: untested
priority: 2
area: show
gear: [projector, stereo-or-surround]
session: audio-rig
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 30 minutes, ten of them waiting. Do not look into the projector's lens.

## Setup

- A saved show with one song on the *Music* card in **Perform** and at least two cues, one of
  which puts a long film (a few minutes) on a surface. Keep the film on a USB stick or a
  network folder, so you can make it stall.
- The projector's window open, sound coming out of the speakers, the wall in view.
- A watch.

## Steps to try

1. In **Perform** open the *Music* card. Find **Audio and video sync**, beside the crossfade.
   *See:* it says *Keep audio and video locked (wait on buffer)*.
2. Press **GO** on the cue with the film. *See:* the status bar may say *Syncing audio &
   video...* for up to 2 seconds; then the song and the film start together.
3. While the film plays, pull the USB stick for a second and put it back (or copy a very big
   file to the same disk).
4. Watch and listen. *See:* the status bar says *Waiting for* and the film's name. *Hear:* the
   music fades out softly, with no click. Both carry on together when the film catches up.
5. Change **Audio and video sync** to *Never pause audio (live DJ)* and make the film stall again.
6. Let the show run for 10 minutes. Compare a beat in the song with a cut in the film at the
   start and at the end.

## What good looks like

- In the locked mode a stall pauses the music without a pop, and music and film start again
  together.
- In live DJ mode the music never stops; the film jumps to where the music is when it recovers.
- After 10 minutes the film and the song are still in step: no drift you can see or hear.

## What a fail looks like, and what to note

- A click or a pop when the music pauses or comes back.
- Music that runs on in the locked mode while the film stands still, or the other way round.
- A wall or a window that hangs for good.
- Note: a phone film of the wall with sound across the stall, the status bar word for word,
  the mode, what the film is stored on, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Remove the film's file for good while it plays: after about 8 seconds the show goes on with
  a plain warning, and does not hang.
- Go live (**Go live**) and look at the chooser: it is greyed out until you leave show mode
  (`Escape` twice).
- `Ctrl+Z` after changing the mode: the old mode comes back.
- Press **Blackout** during a stall: the wall is black at once.

## Back to normal

- Set **Audio and video sync** back to *Keep audio and video locked (wait on buffer)*. Put the
  film's file back. Stop the cue list.

## Where this stands

- The to-do this sheet named when it was written, `show-av-sync-and-mutual-buffer-lock`, is not
  in `todo/` now; the feature is in the app.
