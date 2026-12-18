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

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-invisible-chalk.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
