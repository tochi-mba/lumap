---
id: clocks-with-an-hour-moment
title: The clocks keep their shape and mark the hour
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-core/src/project/clockface.rs, docs/design/clocks.md]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
Good already, stretched on doors; Digits merges into Pulse; an hour moment for each. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

This task is too thin to act on as written: its numbers and pictures are in a session note
(`library-audit-widgets-2026-12-21.md`) that is not in the repository. Whoever has that
note should copy the part on clocks into this file. Until then, what can be read from the
code and the title:

Where it lives (checked by grep): clocks are drawn in
`crates/lumap-sources/src/timepiece/` (`mod.rs`, `modern.rs` with Pulse, `art.rs`,
`flap.rs`, `poster.rs`); the face is `ClockFace` in
`crates/lumap-core/src/project/clockface.rs`; the tiles are widget presets in
`crates/lumap-app/src/editor/panels/steps/content_widgets.rs`; the guide is
`docs/design/clocks.md`. It says "wait for `widgets-drawn-for-the-wall`", which is on the
list but not in `depends`: do not start before it.

The three things wanted:
1. A clock keeps its shape on a tall surface such as a door: it is fitted inside, not
   stretched.
2. The Digits face becomes a style of Pulse. A show that uses Digits must open and look
   the same: map the old name on load, with a test that opens a literal old file.
3. Each face has an hour moment: something small and its own at each full hour.

Done looks like:
- A test draws each face on a 1:3 and a 3:1 surface and finds its circle round (or its
  digits unstretched) to within a pixel.
- The old-file test for Digits.
- A test steps each face across 12:59:59 to 13:00:10 and sees the hour moment start on the
  hour, last no longer than 6 s, and leave the face exactly as before.
- A UI test finds each clock tile by name and the *Hour moment* switch in its settings.

UI/UX:
- Where: the clock's settings in the inspector's **Content** tab, a switch *Mark the hour*
  (on by default), and for faces with a choice, how ("a sweep", "a chime of light").
- The hour moment on a bedroom wall: calm. No full white, no more than 3 changes of
  brightness a second, nothing at all during night hours unless *Also at night* is on, and
  never while a show's cue holds the clock.
- No sound unless the room's sound for clocks is on; say where that is.
- The Library shows one tile fewer (Digits is inside Pulse): a person who looks for
  "Digits" still finds it by search and by Ctrl+K.
- Frame time: a clock must stay under 1 ms; the hour moment too; measured by a test that
  draws 60 frames.
- Docs: `docs/design/clocks.md`, `docs/design/widgets.md`; CHANGELOG.

Split when taken: 1. shape kept on tall and wide surfaces; 2. Digits into Pulse with the
old-file test; 3. hour moments.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs widgets-drawn-for-the-wall; added to depends.
