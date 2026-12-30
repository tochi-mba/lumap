---
updated: 2026-12-30
related: [co-pilot.md, ../developers/companion.md]
---
# AI Companion

Put a talking character on the wall.

**Warning:** messages from guests, phones, outside AIs, and wall notes are untrusted text. lumap
fences untrusted input, sanitises display names, and enforces the companion rights table so untrusted
text cannot silently grant permissions, read local files, or run destructive commands.

Two words on the card: **TTS** is text to speech, the computer reading words out loud.
Speech-to-text is the other way round, a program that writes down what you say.

**AI Companion (`lumap.companion.v1`).** The Interactive workspace's *AI Companion* card plugs any
assistant (HTTP/OSC/Lab or Python/Node SDK) into mapped room surfaces with an uploaded face or
expressive avatar, speech bubbles + TTS, camera user tracking, automatic blurry/shadowed/cluttered/user
dead-zone avoidance, show-pause & inactivity sleep options, adaptive bubble text scaling on soft
walls, incremental event polling (`/api/companion/events`), granular simulated-wall vs. clean vs.
masked AI vision feeds (*Leave out blurry/shadowed/unmapped zones*, per-surface allow/block
policies, camera privacy guard, and live *Preview what your AI sees*) (see [the Companion guide](../developers/companion.md)).

## Meet your companion (guided setup)

Open **Meet your companion** (under **More** > **Connect AI (MCP & SDK)** > **Developers**) for an
optional six-step setup you can re-enter anytime to redo any step:

1. **Pick a friend:** Choose a character tile (face, name, and sample line) and press **Say hello**
   to put it on the wall with no key at all. It works offline right away and says honestly: *"I can
   chat properly once I have a brain."*
2. **What may it do:** Plain switches (*Talk to me*, *Look through the camera*, *Change the room's
   light*, *Make things*, *Speak to guests*), every one starting off until you turn it on, with a
   note beside each saying what leaves this computer.
3. **How it behaves:** Chattiness, quiet hours, evening bedtime schedule, and the name it answers to.
4. **Its brain:** Optional built-in Claude key, a model on this computer, or your own assistant.
5. **Its looks:** Keep the drawn face, upload your own picture, or pick a sprite sheet or separate
   layers.
6. **For developers:** The local API and MCP server switch, access profiles, endpoint copy buttons,
   and the generated SDK kit. Technical terms (`API`, `MCP`, `endpoint`, `profile`) appear only on
   this last step.

Press **Turn companion off** from the wizard anytime to turn it off in one press. Turning it off
saves `enabled = false` with the show.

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

*Idle sleep (s)* is how many seconds without anything happening make it look sleepy; 0 turns that off. Coming into view, a room greeting, or talking to it wakes it again (with a small stretch) instead of leaving it asleep, and finishing a reply restores your chosen mood instead of sticking on an old expression.
On the canvas, *Best AI spot* marks the place lumap would choose for it.

### Room attention, mood & quiet restraint

- **Looks at what happens:** Focuses for 1 to 6 seconds on who is speaking, a visible hand, a wall piece or note that just changed (turning within half a second), a ball in an arcade game, or its own words, and looks **out into the room** beside the wall when nobody is visible on camera. Eyes dart then rest, stay near you while listening, lift up and away while thinking, never stare past 4 seconds, and blink at natural uneven intervals.
- **Slow room mood without touching your show:** Quiet internal energy and cheer follow room presence, time of day, music loudness and confident beats, conversation, and hushes. They guide gentle sway, colour warmth, posture, occasional small habits (every 40 to 90 seconds, never the same twice in a row), startle jolts on sudden loud sounds, and beat nods when the rhythm is sure - never altering saved show settings.
- **Easy on the eyes:** When nobody is talking, idle motion stays under 2 % of picture height; Focus, Night Mode, or hushes halve all movement; and while a film plays, idle sway and pulse flicker pause completely.

When you send a message, the companion nods at once while thinking and shows a speech bubble scaled
to the projector and wall blur (or hides crowded bubbles on tiny surfaces while speaking aloud).
The persistent speech helper starts when AI Companion turns on, says curly apostrophes and quotes
cleanly without popping a window, ducks songs and ambient sounds underneath it, and stops the
moment you mute, clear speech, switch AI Companion off, or blackout the room. The helper works in
the background, and each spoken line is read and started there too, so the picture never waits
for speech: the mouth stays shut until the line's sound is ready. A line that is late (the helper
is behind, or its sound is not ready to play after 10 seconds) or cannot be read is skipped, and
the next one plays. If the speech helper cannot run, the card warns *Voice is not working* and
keeps speaking via bubbles. On Windows, a helper that stops answering in the middle of a line is
ended and started again by itself: the card says *The voice stopped answering and is being started
again* for a moment, that line is skipped, and the next one is heard. A long line is given longer
before the helper counts as stuck, so a long reply that is still being read out is never cut.

## What it does by itself, and Undo tonight

Whoever asks, and however they ask (typing in lumap, speaking, a phone, an outside AI or Claude
answering for it), the companion follows one set of rights:

- **It just does it:** the ambient pieces and brightness, the companion itself (where it stands,
  its mood, where it looks, being quiet, its card, a place it keeps clear of), timers, wall notes
  and turning the sound or the music down. An ambient change also needs *Let the AI change the
  ambient scene* and no show holding the room.
- **It asks first:** deleting, running a cue or stopping a show, storing a cue, adding, renaming
  or restyling a surface, putting up a calibration pattern, opening or closing a projector window,
  turning the sound or the music up at all (even a little, since small steps add up), a light on a person,
  turning itself off, changing its face, undoing what it did, and anything that costs over a cent (a Claude answer on the full model costs a few cents; on the small
  companion model it costs under a cent and just runs). It says what it would do, such as "Shall I
  turn the companion off (asked by an outside AI)?", and waits. Say or type "yes", or tap
  **Yes, do it** under the talk box; "no", or **No, leave it**, leaves things as they are. When
  Claude is answering, the step waits on its approval card instead. A question nobody answers
  within a minute lapses: the companion says nothing was done, and a late "yes" changes nothing.
  It waits on one question at a time: an outside AI or Claude cannot ask another while one waits,
  and when you or a phone ask something new instead, it says which question it is now asking.
  Starting or stopping show mode, or opening another show, drops a waiting question.
- **It never does it,** and says so in a sentence ("The companion is never allowed to scan every
  projector."): the scan and camera settings, what the camera lets it see, sharing and network
  settings, files (saving the show too), keys, its own rights, going live or leaving show mode,
  undo and redo of your own work, which surface is selected in the editor, and showing or hiding every projector window or a room effect,
  which only lumap's own window does. After your yes, what it asked about really runs, but only
  that one thing, once, and a show that is live still refuses what it refuses for you. Storing a
  cue, adding, renaming or restyling a surface, a calibration overlay, and opening or closing a
  projector window are lumap's own controls: only a yes at the computer counts for them (the
  **Approve** button, **Yes, do it**, or "yes" typed in lumap). A yes from a phone or a voice is
  told "That needs a yes at the computer: answer it in lumap, where the question is still
  waiting." and the question stays up for you to answer at the computer.

Only you can say yes: typed in lumap, spoken in the room, or from your own or a room phone that
you paired (with an invite link or a PIN). A spoken yes answers only a question you raised by voice
or in lumap; anything raised by a guest's phone, another phone, or an outside AI needs a tap in
lumap or on your phone. A guest's phone and an outside AI cannot. A program or
script that uses the full or room link without a paired phone counts as an outside AI. A guest's
phone may ask for the first group only, at most one change every 20 seconds for each paired phone
(guests on a link with no paired phone share one 20 seconds); your own phone is never held back.
A guest never starts a Claude answer, which would be paid for on your key: what the companion
cannot do by itself, it tells a guest it cannot do. A guest's "stop" only stops it talking; it
does not stop what Claude is doing for you.

Everything it changed this evening is listed under *What it did tonight* on the card, newest
first, each line in words with the time and who asked ("Put the globe on the shelf, 21:14, asked
from a phone"), with a tick box beside it. That includes what it did for a guest's phone, an
outside AI or Claude. **Undo what it did tonight** takes back every ticked line, newest first. It
never rolls back your own work: a piece or setting you changed yourself afterwards is left alone,
and its line says so (*kept your edit to ...*). An evening runs until 6 in the morning, and the
list starts again with the next one. Only the newest 200 lines can be undone; an older line says
*too old to undo* and is left as it is, and after 1,000 lines the oldest drop off the list.

A message from a guest's phone with words such as "save", "delete", "scan", "camera", "blackout",
"go live" or "undo" in it is refused before the companion sees it.

## What it remembers

Open "What it remembers" under the talk box to read every name the companion knows from this show,
with how many there are beside it: what people call a surface ("the shelf" means logo) and the
named spots on it ("keyhole" is a spot on logo). These are the words you can use when you tell it
where to put something. They are kept in the show file, so they go with the show if you send it to
someone, and an AI that answers for the companion can read them too.

The list is for reading. To change a name, select the surface in **Design** and edit
[**Also called**](../design/surfaces.md). What the Co-Pilot wrote down about a show is a list of its
own, *Show notes*, in the [Co-Pilot](co-pilot.md)'s drawer; the companion does not use it.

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
  requests in the Companion card or phone remote (`put a clock on the wall`, `quiet for an hour`,
  `show only clock and companion`, `undo all that`) using `POST /api/companion/tell`. Hold an open
  palm in front of a camera (or tap *Quiet for an hour*) to hush spoken replies; tap *Hide the
  ambient room pieces* or *Wake up* anytime. A hush lasts across a restart until its time passes
  (one that ended while lumap was closed does not come back), *Go away* stays until you call it
  back, and the talk choice is kept with them on this computer only (`companion-manners.toml`),
  never inside a shared show. It speaks only when you talk to it; choosing that
  yourself is planned, and so is always-on wake word capture, which waits on built-in speech
  recognition. Speaker output pans
  horizontally to match the companion's position on the wall across stereo or surround outputs.
- **Fast small-talk mind, memory, queue & daily budget.** When no outside AI is listening and
  Claude is set up under *Settings... > Companion / AI* (*Claude key*), small talk runs a light,
  fast companion turn (using *Haiku 5.5 (fast, low cost)* at low effort, up to 4 turns and 400
  tokens, with ambient and companion tools only - never the show-maker checklist or local file
  paths). It carries up to the last 6 exchanges while the newest is under 10 minutes old so
  follow-ups like "the left one" work naturally, asks to hand over to the full Co-Pilot for real
  show edits, queues messages visibly while another answer is running, falls back after 15 seconds
  if a connected outside AI stops replying, stops with a plain sentence if *Companion day limit* is
  reached, and shows today's Claude cost on the Companion card. The limit is checked before a
  message goes to Claude: an answer already paid for is always said, and the next message is the
  one refused. The day starts again at this computer's local midnight. With *Keep personal
  messages here* on, an answer that streams in is one note in the phone's private inbox, filled in as it
  arrives, not one note for every moment of it.

*Developer plug-in (lumap.companion.v1)*, at the end of the card, saves the files a programmer needs
to connect an assistant.
