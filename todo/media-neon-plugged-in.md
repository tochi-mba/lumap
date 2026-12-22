---
id: media-neon-plugged-in
title: Project Media: Neon, plugged in, your word wired along the real door frame to the real socket
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Type a word and it hangs on the wall as a neon sign, wired along your real door frame to
your real socket.

The moment: Someone switches the room light off, and the sign buzzes and strikes, letter by
letter.

How it works: Single-line letters drawn as glass tubes. Click the socket or the light switch in
the wall photo, and a cable of light finds its way there along real edges, with pulses running up
it. The camera sees the room go dark and the sign strikes. The second thing you notice: one letter
is faulty. It sputters softly, and holding a hand over it fixes it for a while. No camera: it is
always lit, or on a button. No scan: a straight cable to the edge of the picture. Music: the
pulses keep the beat. Kept: the words, with the show.

Settings: Words, up to 20 letters; Colour (pink); Lights up: when the room goes dark, always (when
the room goes dark); Faulty letter (on).

Built from: `edge_dt` and `nearest_edge` in `crates/lumap-vision/src/room_fields/mod.rs`, the neon
brush in `crates/lumap-vision/src/paint/mod.rs`, a small single-stroke letter set (the Hershey
letters are free to use with credit; check the wording before shipping).

Hard part: The cable's route. Make clutter and bare wall costly and edges cheap, and let the
person drag three points. The sputter stays slow and on one letter, well under the flash limit.

Done when: a render shows the cable on real edges for most of its way and every tube 5 px or
wider; a test with the room going dark strikes the sign once.

Size: medium. Wow: 4.

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done; read from the code, not run)

As the code stands. Not built. `edge_dt` (a field) and `nearest_edge` are in `crates/lumap-vision/src/room_fields/mod.rs`, the brushes in `crates/lumap-vision/src/paint/mod.rs`, and `crates/lumap-vision/src/letters.rs` (Text Rain) has letters as boxes of five dots by seven, which are not single-line tubes, so the tube letters are new work.

On a real bedroom wall. A word in pink glass tubes about 15 cm tall above the door, every tube 5 pixels or wider with a soft glow, on black. A thin cable of light runs from it along the real door frame down to the real socket, with a small pulse travelling up it.

UI/UX.
- Where a person finds it: Design workspace, Library tab, the filter "Project Media", under
  the header "Bring it to life" that `media-bring-it-to-life` adds (grep for "Bring it to
  life" in `crates/` finds nothing yet). The tile is called "Neon, plugged in"; its picture: a pink neon word with a cable running down a door frame to a socket.
  The same name is in a media tile's right-click menu.
- Two clicks: the tile, then the words (a field labelled "Words", up to 20 letters), then a click on the socket or the light switch in the wall photo. The cable is drawn at once and three points on it can be dragged.
- Under the tile, one line on what is kept: "Keeps: the words, with the show."
- When it cannot work it says why and what to do next: no scan ("The cable will run straight to the edge of the picture. Scan the room to let it follow the door frame."); no camera ("It will stay lit. With a camera it lights up when the room goes dark."); letters the tube alphabet lacks are left out and the field says which; more than 20 letters cannot be typed.
- Undo: adding it is one undo step. Typing, placing and dragging are undo steps.
- During a show: it strikes when the room goes dark or by a cue. The words are not editable from the projector side. Blackout covers it like any content, and it never puts editor UI on
  the projector.
- Every button and slider has a spoken name and is reached with Tab; no state is told by
  colour alone. The three points of the cable can be moved with the arrow keys as well as dragged.
- Phone remote: nothing new.
- Words to update: `docs/design/library.md`, the new names in `docs/terms.json`,
  `cargo xtask docs`, one line in `CHANGELOG.md`.

Safety and cost.
- At most three flashes a second and no large area at full white: the strike is letter by letter, each lighting once; the faulty letter sputters slowly and alone, well under three changes a second, as the to-do says. Pink, not white.
- It is drawn off the frame loop, as room effects are (`RoomSource` in
  `crates/lumap-session/src/room.rs`), so a frame of the show still takes 8 ms or less with it
  up. Measure: a test in release prints the time of one draw at 1920x1080, the number goes in
  the hand-back, and on the rig the count of missed pictures
  (`crates/lumap-session/src/missed.rs`) stays at none.

Done looks like, besides the above: a UI test (beside
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` and `library_menu_tests.rs`) clicks
the tile, types a word and clicks a place in the wall photo, finds the source in the show, and Undo takes it out; the two under "Done when" (the cable on real edges for most of its way and every tube 5 px or wider; the room going dark strikes the sign once), and, if a letter set that is not lumap's own is used, its credit line where the other licences are listed (`xtask/src/licences.rs` checks them). What needs
the rig is a card in `tryout/`, never a claim.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-neon-plugged-in.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
