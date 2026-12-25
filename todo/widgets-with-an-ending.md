---
id: widgets-with-an-ending
title: The timer, the countdown, the moon and the photo frame have moments
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/draw.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
At zero the timer jumps to the next block and a plain one restarts without a word; the countdown just stops; the moon is flat; photos only swap. Give each a beautiful end and a slow life. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Where it lives (checked 2026-12-22): crates/lumap-sources/src/widget/draw.rs and kinds.rs
(`pomodoro`, `countdown`, `moon_phase`), the timer's clock in widget/source.rs, the photo frame
in widget/files.rs and media.rs; the kinds are `WidgetKind::TimerPomodoro`, `Countdown`,
`MoonSun` and `PhotoFrame` in crates/lumap-core/src/project/widget.rs. The numbers and pictures
are in an audit file in the session notes, not in the repository. The text above says to wait
for `widgets-drawn-for-the-wall`, but `depends` is empty.

What each should do on a real bedroom wall (to settle with the owner where the audit cannot be
read):
- Timer: at zero it says so for a few seconds ("Done" large, a slow ring closing, one soft
  chime if sound is on), then names what comes next ("Break, 5 minutes") before it starts. A
  plain timer stops at zero and stays there until pressed; it does not restart by itself.
- Countdown: on the moment, a short celebration made of the widget's own light (the numbers
  open out and fall, the words you set stand in their place), then "Since ..." counting up, so
  it is never a dead zero.
- Moon: a lit ball with its true phase and a soft edge, turning so slowly you only notice over
  an evening.
- Photo frame: pictures cross over with a slow move (a drift and a fade), not a swap.
Each moment is over within ten seconds, never flashes more than 3 times a second, never fills
the surface with white, and is calm with reduce motion on (a fade and the words only).

Done looks like: tests on the widget's clock: the timer at zero shows "Done" and then the next
block's name; a plain timer at zero stays at zero; the countdown one second after its date shows
the words and counts up; two moon phases differ in the render; the photo change has frames
between the two pictures; a flash test like crates/lumap-sources/src/generator/flash_tests.rs
over each moment; frame time during each moment at 1920x1080, 8 ms the target, written in the
change.

UI/UX: nothing new is needed to get the moments; they are on by default. In each widget's
inspector (crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs) one tick box
**Celebrate at the end**, on by default, and for the timer **Start the next one by itself**, so
the quiet person can have a quiet widget. The timer's *Start*, *Pause* and *Reset* (and their
addresses) work during a moment: *Reset* ends it at once. A live show and blackout as any
content. Accessible names on the two boxes. The phone remote's timer buttons, if shown, behave
the same. Guide: docs/design/widgets.md and docs/design/room-widgets.md; CHANGELOG under
Changed.

Split when taken: one widget per change: timer, countdown, moon, photo frame.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs widgets-drawn-for-the-wall; added to depends.
