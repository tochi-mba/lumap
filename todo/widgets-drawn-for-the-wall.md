---
id: widgets-drawn-for-the-wall
title: Widgets and clocks fit their surface, are sharp, move, and never show a box for a letter
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/mod.rs]
depends: []
added: 2026-12-22
---
The shared part, first and alone: shape, sharpness with a cached still layer, frame, larger brighter words, motion while something changes, slow drift against burn-in, colour limiter that keeps the hue, missing letters skipped and named in the inspector. Countdown's default date 2026-12-31 becomes the next New Year. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Where it lives (checked 2026-12-22): the widgets are drawn in crates/lumap-sources/src/widget/
(mod.rs, draw.rs, layout.rs for fitting, source.rs for the clock they run on, words.rs, kinds.rs)
and the clocks in crates/lumap-sources/src/timepiece/; the countdown's default date is the
literal "2026-12-31" in crates/lumap-core/src/project/widget.rs; fitting words to a box is
crates/lumap-sources/src/widget/layout.rs (where a letter the font lacks is handled was not found
by grep for "glyph" there: find it first); the inspector is
crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs. The numbers are in an
audit file in the session notes, not in the repository; the work is on the local branch in the
hand-over note. The last sentence above, "Wait for widgets-drawn-for-the-wall", names this very
to-do: it is a slip, and this one waits for nothing.

What it looks like on a real bedroom wall: each widget fills the shape of its surface (a tall
door, a wide shelf front) instead of sitting as a small card in the middle; words are large and
bright enough to read from the bed (at least 1/12 of the surface's shorter side); edges are
sharp because the still part is drawn once at the projector's own size; something moves only
while it changes (a digit turning over), and the whole thing drifts a few pixels over minutes so
nothing burns in or looks dead. It starts by fading in and ends by fading out. Music and people
do nothing here.

Done looks like: render tests at three surface shapes (wide, tall, square) per widget kind show
no widget smaller than half its surface and no text under the size above; a test that a string
with a letter the font lacks draws no box and the inspector names the letter; a test that the
colour limiter keeps the hue (same hue angle, lower light); a test that the countdown's default
is the next New Year from today's date; the still layer is drawn once (a counter in the test);
frame time for every widget at 1920x1080 over 200 frames written in the change, 8 ms the target.

UI/UX: nothing new to press; every widget looks better at once, and old shows keep their
settings. In the inspector, a letter that cannot be drawn is said in words with the next step:
"The wall cannot draw these letters: <list>. They are left out. Pick another font or change the
words." Safety: no full-white panels (the limiter caps the light), the drift is slow (a few
pixels a minute), nothing flashes. A live show and blackout as any content. The inspector's new
line has an accessible name. Guide: docs/design/widgets.md and docs/design/clocks.md; CHANGELOG
under Changed.

Size: one change if the branch is good (it is the shared part on purpose). If it must be
redone: (1) shape and size, (2) the still layer and sharpness, (3) motion and drift, (4) the
limiter and missing letters.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/widgets-for-the-wall at af908d25 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example widget_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
