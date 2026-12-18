---
updated: 2026-12-15
related: [co-pilot.md, ../developers/companion.md]
---
# AI Companion

Put a talking character on the wall.

Two words on the card: **TTS** is text to speech, the computer reading words out loud.
**Speech-to-text** is the other way round, a program that writes down what you say.

**AI Companion (`lumap.companion.v1`).** The Interactive workspace's *AI Companion* card plugs any
assistant (HTTP/OSC/Lab or Python/Node SDK) into mapped room surfaces with an uploaded face or
expressive avatar, speech bubbles + TTS, camera user tracking, automatic blurry/shadowed/cluttered/user
dead-zone avoidance, show-pause & inactivity sleep options, adaptive bubble text scaling on soft
walls, incremental event polling (`/api/companion/events`), granular simulated-wall vs. clean vs.
masked AI vision feeds (*Leave out blurry/shadowed/unmapped zones*, per-surface allow/block
policies, camera privacy guard, and live *Preview what your AI sees*) (see [the Companion guide](../developers/companion.md)).

## Set it up

1. In the Interactive workspace, open *AI Companion* and tick *Enable AI Companion*.
2. *Target projector* is where it lives. *Auto projector* lets lumap choose.
3. Pick an *Avatar style*: *Expressive face* (eyes and a mouth that show its mood), *Glowing orb*,
   *Minimal card* (a ring with a dot) or *Retro terminal*. Or press *Upload face image…* to use a
   picture of your own.
4. Choose whether it follows you. *Stay beside user (camera)* keeps it on a clear place next to you,
   and *Manual / AI only* leaves it where it is put.

A picture of your own can blink and talk too. Give it one *Sprite sheet image*, with every face in
rows and columns, or separate pictures: the *Head layer* and the eyes and mouth over it.

## Keep it out of the way

| Tick | What it does |
|---|---|
| *Auto-avoid blurry zones* | Keeps off places where the projector is out of focus |
| *Auto-avoid shadows* | Keeps off places the projector cannot reach |
| *Auto-avoid cluttered areas* | Keeps off shelves, pictures and busy places the scan found |
| *Pause during running shows* | Steps aside while a cue list runs |
| *Adaptive text size on soft walls* | Makes the words bigger where the picture is soft |

*Idle sleep (s)* is how many seconds without anything happening make it look sleepy; 0 turns that off.
On the canvas, *Best AI spot* marks the place lumap would choose for it.

When you send a message, the companion nods at once while thinking and shows a speech bubble scaled
to the projector and wall blur (or hides crowded bubbles on tiny surfaces while speaking aloud).
The persistent speech helper starts when AI Companion turns on, says curly apostrophes and quotes
cleanly without popping a window, ducks songs and ambient sounds underneath it, and stops the
moment you mute, clear speech, switch AI Companion off, or blackout the room. If the speech helper
cannot run, the card warns *Voice is not working* and keeps speaking via bubbles.

## What your AI may see

Nothing reaches your assistant from the wall unless *Enable AI vision feed* is ticked. These shape
the picture it gets:

- *Simulate focus blur* shows it the wall as soft as people see it, not the sharp original.
- *Mask user dead zones* leaves out the places you marked as off limits.
- *Let external AI override view filters* lets the assistant ask for another view than the one you
  set here. Leave it off unless you trust the program.

## Room knowledge & Wall notes (Memory Pins)

- **Room places & obstacles.** The companion understands where mapped walls, doorways, shelves,
  light switches, and controllers stand, can perch cleanly along scanned ledges, and points at a
  matching surface when asked.
- **Memory Pins.** Pin reminders, sticky notes, or countdown timers onto any mapped surface from
  the Companion card, natural phrases (`pin grab keys on the front door`), or the phone remote's
  **Wall notes** card (`POST /api/pins`). lumap automatically nudges pins clear of switches,
  shadows, and clutter, dims or brightens zone-gated pins as you walk past, rings a chime at the
  pin's wall position when its countdown finishes, hides them when a Cue show runs if ticked, and
  keeps them in `ambient-room.toml` across shows.
- **One-Box conversation & Companion manners.** Instead of juggling separate buttons, type natural
  requests in the Companion card or Phone Remote (`put a clock on the wall`, `quiet for an hour`,
  `show only clock and companion`, `undo all that`) using `POST /api/companion/tell`. Hold an open
  palm in front of a camera (or tap *Quiet for an hour* / *Never speaks*) to hush spoken replies;
  tap *Hide the ambient room pieces* / *Wake up* / *Only when I talk to it* anytime (always-on
  wake word capture waits on future built-in speech recognition). Speaker output pans
  horizontally to match the companion's position on the wall across stereo or surround outputs.

*Developer plug-in (lumap.companion.v1)*, at the end of the card, saves the files a programmer needs
to connect an assistant.
