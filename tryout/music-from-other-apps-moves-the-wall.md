---
id: music-from-other-apps-moves-the-wall
title: Music from other apps - Spotify, a browser and a game move the wall in time, with the bass in the bass
status: untested
priority: 2
area: music
gear: [projector, stereo-or-surround]
session: audio-rig
todos: [music-card-says-what-it-hears, system-sound-proved-on-windows]
added: 2026-12-22
last_tested: ""
---

Takes about 25 minutes. The looks follow the music and can flash, never faster than three
times a second: warn anybody who minds flashing light. Do not look into the projector's lens.

This has only ever been tested with made-up sound. Whether Windows really hands lumap the sound
of another app is the first thing to find out.

## Setup

- A Windows computer. A saved show with the projector's window open and no songs on its *Music*
  card in **Perform**.
- On the wall: a look that reacts to sound (*Plasma*), an *Audio scope* set to *Radial
  spectrum*, and a *Now playing* panel.
- Spotify, a browser with a music video, and any game with music. One song with a plain, steady
  kick drum.
- Speakers on, not muted.

## Steps to try

1. In **Perform** open the *Music* card and leave **React to any music this computer plays**
   unticked. Play the steady song in Spotify. *See:* the bars of *Now playing* all rise and fall
   together with the loudness.
2. Tick the switch and wait ten seconds. *See:* the kick moves the bass end of the *Audio scope*
   and of the *Now playing* bars, the hats move the other end, and *Plasma* pulses on the beat.
3. Watch *Plasma* for a minute. *See:* the pulse stays on the kick, not a little after it.
4. Pause the song for five seconds and play it again. *See:* the wall settles while it is
   paused, and is on the beat again within about five seconds.
5. Do step 2 with the browser, then with the game.
6. While the music plays, change Windows' sound output (speakers to headphones). *See:* the wall
   stands still for a moment at most and goes on.
7. Add a song to the *Music* card and press *Play music* while Spotify plays too. *See:* the wall
   follows lumap's own song.

## What good looks like

- Bass at one end, hats at the other, from all three apps.
- The pulse and the kick feel like one thing.
- Nothing on the card blames an app you can plainly hear.

## What a fail looks like, and what to note

- **This app does not let its sound be heard** for every app, or bars that only move together
  with the switch on: lumap gets no sound from Windows (see `system-sound-proved-on-windows`).
- The same line while lumap's own song plays (known: `music-card-says-what-it-hears`).
- A pulse between the beats, or one that drifts off them.
- Note: the app and the song, the Windows version, the speakers or headphones used, a short film
  of the wall with sound, how much processor *lumap* and *Windows PowerShell* use in the Task
  Manager, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A film service in the browser: if it hides its sound, the card says so and the wall still
  moves with the loudness.
- Mute Windows: the wall stands still. Unmute: it goes on.
- Press **Blackout** while it pulses: the wall is black at once.
- Untick the switch: within about a minute the extra *Windows PowerShell* in the Task Manager is
  gone.

## Back to normal

- Untick **React to any music this computer plays**, take the song off the *Music* card, set
  Windows' sound output back, and close the show without saving.

## Where this stands

- `system-sound-proved-on-windows` (nothing runs the Windows helper in a test, and one part of
  it is suspected not to work) and `music-card-says-what-it-hears` are open.
