---
id: remote-phones-stay-awake-and-talk
title: Phone screen stays awake over HTTP/HTTPS and Hold to talk works over HTTPS
status: untested
priority: 2
area: remote
gear: [phone]
session: phone-remote-sofa
todos: [remote-phones-stay-awake-and-talk]
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes, most of it waiting for a screen to sleep or not. No projector needed.

## Setup

- lumap open, **Perform**, tab *Control*, card *Phone remote*, *Start remote*, with *Full
  remote* chosen under *Who is this link for?*. *See:* the code (a secure `https` address) and
  the plain `http` link under it (*Copy plain link*).
- A real Android phone (Chrome) and a real iPhone (Safari), each with a short screen timeout
  (30 seconds or 1 minute) and battery saver off.
- For Ask: the assistant turned on under *Assistant* in lumap (the Ask tab says so when it is
  off).

## Steps to try

1. Open the plain `http` link on both phones. *See:* the top bar says *Tap once to keep the
   screen on*. Tap once. *See:* it says *Screen stays on*. Leave the phone untouched for longer
   than its screen timeout. *See:* the screen stays on.
2. Press the phone's home button, wait past the timeout (*See:* the phone may sleep as usual),
   then come back to the page. *See:* *Screen stays on* again, and it stays on.
3. Scan the code on both phones and tap through the warning once (Chrome: *Advanced*,
   *Proceed*; Safari: *Show Details*, *visit this website*). *See:* the top bar says *Screen
   stays on* without a tap.
4. Open the **Ask** tab. *See:* **Hold to talk**, and no notice about the secure page. If the
   first press asks where your voice may go, press **Use my voice**. Hold
   it, say a short sentence, let go. *See:* your words in the Ask box, not sent yet.

## What good looks like

- On the plain link one tap keeps both phones awake, lets them sleep when the page is out of
  sight, and keeps them awake again when it is back.
- On the secure link the screen stays on and **Hold to talk** writes down what you said.
- If a phone's browser will not hold the screen on over the secure link, a tap falls back to
  the plain link's way instead of letting the screen sleep.

## What a fail looks like, and what to note

- A phone that sleeps while the bar says *Screen stays on*.
- **Hold to talk** missing on the secure page, or a sentence that is sent before you checked it.
- Note: the phone, its system version and browser, which link, what the top bar said, and how
  long until it slept. Write the result for each phone on the to-do
  `remote-phones-stay-awake-and-talk` (`python scripts/todo.py note remote-phones-stay-awake-and-talk "..."`):
  it waits for exactly this.

## Edge cases to poke

- Airplane mode while holding **Hold to talk**: it stops cleanly and says why.
- Hide the page while holding it.
- The browser asks whether speech may be sent to a speech service: say no. *See:* you can
  still type.
- Add the page to the phone's home screen and open it from there.

## Back to normal

- Set each phone's screen timeout back. *Stop remote* if it was off before.

## Where this stands

- Open to-do: `remote-phones-stay-awake-and-talk`. It needs the two real phones; nothing in
  the automated checks can stand in for them.
