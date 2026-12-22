---
id: media-hold-it-up
title: Hold something up and the room changes to it
status: open
priority: 3
area: library
files: [crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-21
---
Show the camera a record sleeve, a book or a toy once and choose what it starts; hold it up again and the atmosphere, look or cue comes. Compared on this computer from the picture alone, no lookup of what it is. A light on the wall says 'seen' at once and the change follows, so a late camera is fine. Never guesses: unsure means nothing happens. Not during a show unless its cue allows it. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Added 2026-12-22 (todo review: what is wanted in full, where it lives, UI/UX, done; read from the code, not run)

What is wanted, in plain words. A person shows the camera a thing once (a record sleeve, a
book, a toy) and chooses what it starts: an atmosphere, a look or a cue. Later they hold the
same thing up and that happens. lumap compares pictures on this computer only; it never looks
up what the thing is and never sends a picture anywhere.

Where it lives. Not built: grep for "Hold it up" and "hold_up" in `crates/` finds nothing.
The camera's pictures come through the hub's one stream (`crates/lumap-sources/src/camera_hub/`),
what the camera sees is worked on in `crates/lumap-session/src/vision.rs`, and picture
features are in `crates/lumap-vision/src/features/`. `crates/lumap-session/src/scan/data.rs`
in the front matter holds the scan, which this does not need; check why it is named before
starting. What a held-up thing may start is what a rule may start, so reuse the rules' pickers
(`crates/lumap-app/src/editor/panels/steps/rules_pickers.rs`) and not a new list.

UI/UX.
- Where: decide with the owner whether it is a card in the Ambient workspace beside the rules
  (it is a rule: "when I hold this up, do that") or a tile in the Library. The body says "room
  effects or library, whichever lists it"; a rule fits the code better.
- Teaching: "Teach a thing" opens the camera's picture with the words "Hold it up, flat to the
  camera, and keep still". When it is sure it says "Got it" and shows the small picture it
  kept; then "What should it start?" with the same choices a rule has. A name field, filled
  with "Thing 1".
- Using it: within a quarter of a second of seeing the thing, a small light on the wall says
  "seen"; the change follows. Unsure means nothing happens, and the card then says "I was not
  sure that was Thing 1. Hold it flatter, or teach it again."
- The list of taught things shows each one's picture, name and what it starts, with "Try it"
  (shows on the laptop whether it is seen, changes nothing), "Teach again" and "Forget".
  "Forget" deletes the kept picture, asks first, and Undo cannot bring the picture back; the
  question says so.
- Failures with a next step: no camera ("This needs a camera. Choose one in Rig."), too dark
  to see the thing ("Too dark to see it. Turn on a lamp, or hold it in the projector's
  light."), two taught things that look alike ("This looks like Thing 2. Teach another side
  of it.").
- During a show: off unless the cue that is running allows it, as the body says; say so on the
  card ("Paused while the show runs"). Blackout is never started or ended by a thing held up.
- Several controllers or none, no camera, the effect kit, a dark wall and leaving it running
  for hours are each a line in the test list, as the body asks.
- Every button has a spoken name; "seen" is said in the status line as well as by the light.
- Phone remote: nothing new.
- What is kept: one small picture of each thing, in the show's folder, until forgotten. Say
  so on the card.

Safety and cost. The "seen" light is small, dim and steady (no flash). The comparison runs on
the vision worker, not in the frame loop: a frame of the show still takes 8 ms or less; state
the time of one comparison in the hand-back, and that it runs a few times a second, not on
every picture.

Done looks like: a test teaches a drawn sleeve from a made-up camera picture, shows it again
turned and smaller and gets the change; shows a different sleeve and gets nothing; a UI test
drives "Teach a thing" to "Got it" and "Forget" through its question; nothing is sent
anywhere (no network code in the change). On the rig it is a card in `tryout/`.

Split when taken.
1. The comparison in `crates/lumap-vision` (pure, with tests) and its numbers.
2. Teaching, the list and "Try it".
3. Starting things from it, and the rule for shows.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.
