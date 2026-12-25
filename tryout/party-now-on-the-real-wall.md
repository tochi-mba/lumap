---
id: party-now-on-the-real-wall
title: Party now - one press from the welcome page to a dancing room, and one press back
status: untested
priority: 1
area: show
gear: [projector, stereo-or-surround, phone]
session: audio-rig
todos: [sketch-and-votes-end-with-the-party]
added: 2026-12-22
last_tested: ""
---

Takes about 25 minutes. The looks follow the music and can flash, never faster than three
times a second: warn anybody who minds flashing light. Do not look into the projector's lens.

## Setup

- A show with your mapped room, opened once and closed again, so it is the last show. Open it,
  change something small you will recognise (a surface's name), do not save, and go to the
  welcome page (**Menu > Home**).
- The projector plugged in and set to *Extend* (Windows key and `P`). Speakers on.
- Some music ready in another app (a browser, Spotify), and three song files on the disk.
- A phone on the same Wi-Fi that has never been paired with lumap.

## Steps to try

1. Start the music in the other app. Press **Party now** at the top of the welcome page. *See:*
   one question, which names the room it will use. Leave **Let guests join with their phones**
   ticked.
2. Press **Whatever is playing** and count the seconds. *See on the wall:* the room dancing,
   and a code for 20 seconds. *See on screen:* a line along the top with **Party's over: stop
   and go back**.
3. Scan the code on the wall from where a guest would stand. *See on the phone:* a welcome
   with the lamp and the game, and no show buttons.
4. Pause the music for a minute, then play it again. *See:* the look stands still after about
   20 quiet seconds and goes on with the music.
5. Pull the projector's cable, wait ten seconds and put it back. *See:* the party comes back on
   the projector.
6. Press **Party's over: stop and go back**, then **End the party**. *See:* your own show, with
   the change you did not save; the guest phone says *This link has ended*.
7. Start again with **My songs...** and pick the three songs. *See:* a first look at once, and
   after a while the show made to the songs fades in.

## What good looks like

- Under ten seconds from the first press to a moving wall.
- The code is readable from three metres on your wall, and gone after 20 seconds. **Show the
  guests' code** on the line along the top brings it back.
- The look stands still while it is quiet and goes on with the music, with no flash.
- The made show fades in without a dark gap, and its hits land on the beat.
- After the party your own show is back, with the change you did not save.

## What a fail looks like, and what to note

- Your own show changed, or its unsaved change lost.
- A guest phone that can press GO, change Master or still works after **End the party**.
- A dark wall for more than a moment when the made show takes over.
- Note: the seconds you counted, a short film of the wall with sound, what the guest phone
  showed, the line along the top word for word, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Start with no projector plugged in, then plug it in: the party should move there by itself.
- Leave the laptop on its battery: the question says how full it is.
- Let the songs play to the end: they start again together with the show.
- Press `Escape` on the question, and **Not yet** on *End the party*: nothing ends.
- Close lumap during the party and open it again: your own show opens, not the party.
- Have the guest draw a stroke at the moment you press **End the party** (the open to-do
  `sketch-and-votes-end-with-the-party`).

## Back to normal

- Press **Party's over: stop and go back** and **End the party**. Stop the music in the other
  app. In **Perform**, tab *Control*, card *Phone remote*, check the remote is off again if the
  party started it. Save or drop your small change.

## Where this stands

- The to-do this sheet named when it was written, `party-now`, is not in `todo/` now; the
  feature is in the app.
