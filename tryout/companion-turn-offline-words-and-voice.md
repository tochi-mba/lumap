---
id: companion-turn-offline-words-and-voice
title: AI Companion - it answers at once, knows the room's words, speaks with one voice and can be hushed
status: untested
priority: 1
area: companion
gear: [laptop-only]
session: laptop-5min
todos: [companion-you-choose-when-it-talks, companion-voice-of-its-own]
added: 2026-12-18
last_tested: ""
---

Takes about 10 minutes. Laptop only, with its sound on.

## Setup

- lumap open on a show with a surface and an ambient scene with a piece or two (the demo will
  do), the laptop's sound on, and the Wall Sim window open (`Ctrl+Shift+M`).
- No API key is needed: everything here is answered on this computer.

## Steps to try

1. Open **Interactive**. On the *AI Companion* card tick *Enable AI Companion*. *See:* a face
   on a surface, on the canvas and in the Wall Sim window.
2. In the box *Talk to Companion* type `hide the ambient room pieces` and press **Send**.
   *See:* the face nods at once, the pieces go, and a line under *What it did tonight* says so
   with the time.
3. Type `quiet for an hour`, then `undo all that`. *See:* each is done within a moment, with a
   line for each.
4. Tick **Speak aloud (TTS)**. Start a song or an ambient sound, then ask it the time. *Hear:*
   the music dips under the voice and comes back. *See:* a speech bubble that fits its plate,
   with no word cut off.
5. Send two messages one straight after the other while it is speaking. *Hear:* the first
   voice stops; the two never talk over each other.
6. Press *Quiet for an hour*. Ask something. *See:* it answers in writing only. Press *Wake up*.
7. Open *When it talks* and pick *Now and then*. Type `timer 1 min` and wait. *Hear:* the ring, and
   the companion says "Your timer is done." Ask it something long, and pick *Never speaks* while it
   talks. *Hear:* it stops in the middle of the sentence. Set another timer. *Hear:* the ring only.
   Pick *Only when I talk to it* again.
8. Press **Copy Companion API URL** and paste into Notepad. *See:* one address.

## What good looks like

- Room words (`hide`, `quiet`, `undo all that`) are done at once with no internet, and "that"
  means the thing you last spoke about for about two minutes.
- The bubble's words are large enough to read and never clipped; on a tiny surface the bubble
  hides while it speaks aloud.
- The voice never opens a window, and stops the moment you clear it, switch the companion off
  or press **Blackout**.

## What a fail looks like, and what to note

- No reaction on the face for more than a second after **Send**.
- Two voices at once, a voice after **Blackout**, or a black window flashing up.
- Words cut off in the bubble.
- Note: what you typed, what it answered, a screenshot of the Wall Sim window, the card's
  status line, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Point it at an AI that does not answer (an address nothing listens on): *Waiting for
  connected AI (falls back after 15 s)...*, then an answer from this computer. The window
  never freezes.
- Ask for something it must ask about first (`delete the clock`): **Yes, do it** and **No,
  leave it** appear; leave it a minute and it lapses.
- **Undo what it did tonight**: your own edit made afterwards is kept, and its line says so.
- Hold an open palm up to the camera, if one is connected: it hushes, like *Quiet for an hour*.

## Back to normal

- Press *Wake up*, untick **Speak aloud (TTS)** and *Enable AI Companion* if they were off
  before. Stop the song.

## Where this stands

- *When it talks* is written, not built or run. It is not kept when lumap closes or another show
  opens, and the phone does not show it yet. To-do: `companion-you-choose-when-it-talks`.
- The to-dos this sheet named when it was written (`companion-answers-at-once`,
  `companion-knows-the-rooms-words`, `companion-one-safe-voice`, `companion-one-box`,
  `companion-round-face-readable-words`, `companion-shh`) are not in `todo/` now. Open:
  `companion-voice-of-its-own`.
