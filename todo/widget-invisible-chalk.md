---
id: widget-invisible-chalk
title: New widget: Invisible chalk, a message from a phone is written by nobody
status: open
priority: 2
area: library
files: [crates/lumap-control/src/web/roles.rs, crates/lumap-vision/src/trace.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

One writing engine, two inputs: typed words drawn with single-stroke letters first, then a photo
of a handwritten note written out again in that hand.

Pitch: Send a message from a phone and a piece of chalk that nobody is holding writes it on the
wall.

The moment: The tapping starts before anyone has noticed the first letter.

How it works: A short white stick writes each stroke in order, with the small stops of a hand.
Dust falls from it and settles on the real ledge below. The next message begins with a wide wipe
that leaves a smear, gone after twenty seconds. Second thing: the dust stays, so a busy evening
leaves a white drift on the shelf. With nothing to write the chalk lies on the ledge, and now and
then gets up and draws a star or a cat and rubs it out. Music and people do nothing. No scan: dust
falls off the bottom and fades.

What a guest sees: A ghost with good handwriting, and they want a turn.

Where the information comes from: The phone remote's message box, OSC or `POST
/api/widget/message`, all over the home network. Nothing goes to the internet.

Private: Anyone in the room reads it, so *Ask me first* holds each message on the host's phone
until it is let through. Never on the wall: whose phone sent it.

Missing or stale: A message wipes itself after *Keep for*. With the remote off, the chalk just
rests.

Settings: *Writing speed* 4 to 20 letters a second, default 8; *Keep for* 5 minutes to a day,
default 1 hour; *Ask me first*, default on for guest links; *Doodles*, default on.

Built from: `message` in `widget/words.rs`, `layout.rs`, the message route in
`web/widget_routes.rs`, link rights in `crates/lumap-control/src/web/roles.rs` (guest links have
only the lamp and the game pad today), settling snow in `physics/snow.rs` for the dust.

Hard part: It needs letters made of strokes, not outlines. The Hershey fonts are exactly that, and
may be shipped in any program if their credit goes with them. Letters they lack fall back to the
panel font, uncovered from left to right. Emoji are left out.

Done when: "Back at six" is written in reading order and finished within two seconds at the
default speed; its picture is bright only within the strokes; a held message never appears.

Size: medium. Wow: 4

Also asked for as "In your own hand" (project media), to fold in:

Pitch: Write a note on paper, photograph it, and the wall writes it out again, stroke by stroke,
in your handwriting.

The moment: The last stroke runs off the note, follows the real edge of the door, and underlines
the present on the table.

How it works: The ink is thinned to lines and followed the way a pen goes: left to right, line by
line, straight on where strokes cross. The tip shines as if wet. At the end the light runs along
real edges to a thing you clicked. The second thing you notice: the pen hesitates between words,
and speeds up in long ones. No scan: it writes on one surface with no underline. Music: no effect.
When someone comes in, it can write again. Kept: the strokes, with the show; the photo is deleted
once they are read.

Hard part: Small writing turns to mush. Lines are drawn at 4 px or more, so about 25 words is the
limit, and the page says so before it is sent.

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (the dust settling on the real ledge) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Invisible chalk** (the owner may rename) whose
  moving picture is a stick of chalk writing a word with nobody holding it. It belongs in whichever group `widgets-are-easy-to-find-and-set`
  makes. One click puts it on the selected surface; with none selected the tile says "Pick a
  surface first". Press the tile on a second surface and it is a second one with its own
  settings.
- Settings are in the inspector under the names given above, each with an accessible name
  (`labelled_by` for fields and sliders) and a default that works with nothing typed. Each gets
  a parameter address so OSC, MIDI, cues and undo work.
- It fades in when put on and fades out when taken off. With reduce motion on (Settings) it
  keeps its meaning and drops the lively parts. A live show and Blackout treat it as any
  content; nothing of the editor reaches the projector.
- Instructions and errors are said in the inspector, never drawn on the wall: guests read the
  wall.
- Guide: docs/design/room-widgets.md (and docs/design/widgets.md); its name in docs/terms.json;
  CHANGELOG under Added.
- A message comes from the phone remote's message box (the `message` route exists), OSC or
  `POST /api/widget/message`. On the phone the box says what will happen: "Write on the wall",
  with the limit shown as it is typed ("12 of 60 letters").
- **Ask me first** (on by default for guest links): the guest sees "Sent. Waiting for the host."
  The host's phone and lumap show a card: "A guest wants to write: Back at six" with **Let it
  through** and **No**. *No* tells the guest "Not this time." A held message never reaches the
  wall, the log or the show file. Guest links may only write here if
  crates/lumap-control/src/web/roles.rs says so: today they have only the lamp and the game
  pad, so this is a new right the owner switches on per link.
- **Keep for** wipes a message by itself. *Wipe now* is in the inspector and on the host's
  phone, for the message somebody should not have sent. No confirmation: wiping is the safe
  direction.
- Letters the stroke font lacks are drawn in the panel font; emoji are left out and the phone
  says so before sending ("Emoji cannot be written in chalk").
- The stroke letters are the Hershey fonts: a new file in the repository with its credit. A new
  asset with its own licence is a decision for the owner, as a new dependency is
  (CONTRIBUTING.md); `cargo deny` does not cover fonts, so add the credit by hand.
- The photographed note (the second write-up) is a second change: it adds a photo upload, and
  the photo is deleted once read, as said above.
- Safety: white strokes at least 4 px wide on a dark wall, written at a hand's speed; the wipe
  is a soft smear, not a flash; nothing fills the surface with white.
- Phone remote: this widget lives there; test it in tests/remote/.

Done looks like, added: a test in tests/remote/ sends a message as an owner (written), as a guest with *Ask me
first* (held, then let through, then refused), and a too-long one (refused with the words); a UI
test finds *Wipe now* by name.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Split when taken:
1. Typed words written in strokes, with *Keep for* and *Wipe now*.
2. *Ask me first* for guest links (the new right and the host's card).
3. Dust that settles on the real ledge, and the doodles.
4. "In your own hand": a photographed note written out again.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-invisible-chalk.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
