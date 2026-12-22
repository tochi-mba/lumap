---
id: honest-recordings-and-test-shot
title: Record the show through the camera - Test shot, a REC pill that says what is wrong, and a film with the music
status: untested
priority: 1
area: recording
gear: [projector, webcam, stereo-or-surround]
session: dark-room-projector
todos: [camera-says-the-truth-about-recording, recording-says-where-and-why]
added: 2026-12-22
last_tested: ""
---

Takes about 30 minutes. The show's brightest part goes on the wall, and with two cameras the
projectors flash for half a second at the start of a take: warn anybody who minds flashing
light. Do not look into the projector's lens.

## Setup

- A dark room, the projector's window open, and a saved show with a few cues and a song on
  its *Music* card.
- A webcam on a tripod that sees the whole lit wall, and a scan made through that camera.
- 2 GB or more free on the disk.
- Open **Perform** and find the **Recording** card.

## Steps to try

1. Put the show's brightest look on the wall. Press **Test shot** on the **Recording** card.
   *See:* a picture of what the film would show, and how much of the lit wall is pure white.
2. If it says *burnt out*, press **Set the camera for the film**. *See:* the picture gets
   darker step by step until the colours are back. Press **Test shot** again to compare.
3. Press **Record now** (or `R`). *See:* a **REC** pill with the running time in the top bar.
4. Go live and play the show with its music for a minute or two.
5. While it records, hold a sheet of paper over the camera for five seconds. *See:* the pill
   turns amber and says what is wrong (*picture stuck* or *no picture*). Take the paper away.
   *See:* the pill is as before.
6. Stop the recording. *See:* the pill says *adding the music*, then a result with the file's
   name, and what was wrong, for how long, and where in the film to look.
7. Open the folder `recordings` beside the show file and play `<show> - take 01.mp4` on the
   computer and on a phone. *See:* only the part of the room the projectors light, in colour,
   not stretched. *Hear:* the show's music, in step with the picture.

## What good looks like

- The film shows colours, not white blobs, and is cut to the lit wall.
- The pill told you what was wrong while you could still fix it, and the result names the
  same thing with its time in the film. A result that names nothing means nothing went wrong.
- The show did not stutter while it was filmed.
- The film plays on a phone as it is.

## What a fail looks like, and what to note

- A film that is white, stretched, silent or out of step with its music.
- A covered camera that the pill and the result did not mention.
- Note: the film itself (keep it), the result's words, the camera's make, a photo of the
  **Recording** card after the Test shot, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Unplug the camera while it records, wait ten seconds, plug it in: the film runs on, and the
  result says for how long there was no picture.
- Set *Record by itself* to *Every live show*, unplug the camera and go live: *REC waiting: no
  camera*. Plug it in. Or press **Stop waiting**.
- Close lumap while it records: the film still plays, as far as it got.
- Press **Leave the camera as it is** and film the bright look again.
- A show that is not saved: the film goes to `lumap` in your Videos folder.
- A phone as the camera: lumap cannot set it; the card says what to do on the phone.
- Two cameras, with *Flash the projectors to line the cameras up* ticked.

## Back to normal

- Set *Record by itself* back to what it was. Delete the test films if you do not want them
  (they are large). The camera has its own settings back after each film.

## Where this stands

- New sheet, written from the app's words and the guide (Perform, Recording); nobody has
  tried it on the rig.
- Open to-dos near it: `camera-says-the-truth-about-recording`, `recording-says-where-and-why`.
