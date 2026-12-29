---
id: phone-trackpad-keyboard-and-cast-flick
title: The computer's mouse and keyboard from the phone, and sending a photo, film or link to a wall
status: untested
priority: 1
area: remote
gear: [phone, projector]
session: phone-remote-sofa
todos: [media-flick-it-at-the-wall]
added: 2026-12-18
last_tested: ""
---

Takes about 25 minutes, from the sofa. While **Let phones move the pointer** is on, a paired
phone can click anything on this computer: turn it off again at the end.

## Setup

- The projector's window open (or the Wall Sim window, `Ctrl+Shift+M`), with two fitted
  surfaces.
- The phone remote open on your phone as a *Full remote*, paired (it has a name under **Known
  phones**).
- On the computer: **Perform**, tab *Control*, card *Phone remote*. Tick **Let phones move
  the pointer** and **Allow remote keyboard**. *See:* a notice in the top bar, *A phone can
  move the pointer*.
- A photo and a short film on the phone, and a film bigger than 250 MB if you have one.
  Notepad open on the computer.

## Steps to try

1. On the phone open **Room**, *More*, **The computer**. *See:* *Computer trackpad*, with
   *Slide to move, tap to click, two fingers to scroll, hold to drag*.
2. Slide a finger. *See:* the computer's pointer moves with it. Tap to click into Notepad,
   scroll with two fingers, and hold then drag to select some text. *See:* each works, and the
   mouse button is let go when you lift your finger.
3. Open the keyboard there. Check it says *Typing into: Active window*. Type a line and send
   it. *See:* the words in Notepad. Press the keys *Enter*, *Tab*, *Esc*, *Backspace*, *Space*
   and the arrows. *See:* each does its job.
4. Copy a web address on the phone, press *Paste & Send Clipboard*. *See:* the phone asks
   *Cast this URL to a wall instead?*.
5. Go back and open **Put something up**, **Send to a wall**. Choose the photo. *See:* the
   photo on the phone first; nothing sent yet. Pick a wall and press the button that names it
   (such as *Send to Bed wall*). *See:* the photo on that wall.
6. Within five seconds press **Take it off again**. *See:* the wall shows what it showed
   before, and the phone says *Taken off again.*
7. Send the short film, and press **Keep in room**. *See:* *It stays in the room.*
8. Press **Cover every screen**. *See:* every shared window on the wall goes black.

## What good looks like

- The pointer moves smoothly, clicks and scrolls land where you meant, and no drag ever stays
  stuck down.
- Typed words arrive in the window that has the keyboard. A window run as administrator
  refuses them, and the phone says so.
- The photo is on the wall a moment after the press, and **Take it off again** takes back
  only that photo.

## What a fail looks like, and what to note

- A mouse button stuck down after the phone lets go.
- A photo that turns up on the wall long after you gave up, or on another wall.
- The pointer working after you unticked **Let phones move the pointer**.
- Note: the phone and browser, a film of the computer's screen and the wall, what the phone's
  page said, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Untick **Let phones move the pointer** on the computer in the middle of a drag: the button is
  let go, and the phone says *Turn on "Let phones move the pointer" on the computer to move the
  mouse from here.*
- A photo over 25 MB, a film over 250 MB, a file that is not a picture: each is refused with
  its reason (*Image exceeds 25 MB limit.*), and the remote goes on working.
- A link that starts `javascript:` or `file:`: *Only http:// and https:// links are allowed.*
- Send to a wall that already shows something, with each choice under *Arrange & surface*
  (*Replace existing*, *Tile alongside*, *Queue next*, *Temporary overlay*, *Bump to free wall*,
  *Ask each time*).
- Put the phone away while a film is still on its way: it is given up, and never turns up later.

## Back to normal

- Untick **Let phones move the pointer** and **Allow remote keyboard**. On the phone, *More*,
  **On the walls**: take the test photo and film off. Press **Uncover** if you covered.

## Where this stands

- Not built yet: flicking a photo off the phone so that it lands on a physical shelf (the open
  to-do `media-flick-it-at-the-wall`). The remote endpoint already handles Aim-and-Flick swipes
  (`crates/lumap-control/src/web/cast.rs`), and today you choose the wall and press the button
  or flick up on the sheet to send.
- This sheet used to name *Phone Trackpad*, *Couch Keyboard* and *Cast / Flick-to-wall* as
  buttons. On the phone they are under **The computer** and **Send to a wall**.
- The to-dos this sheet named when it was written (`screens-phone-trackpad`,
  `phone-couch-keyboard-and-clipboard`, `phone-cast-media-links-and-flick-to-wall`) are not in
  `todo/` now.
