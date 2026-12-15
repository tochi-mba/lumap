---
id: screens-cover-in-one-press
title: Cover every screen on the wall with one press, and keep private things private
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-session/src/state/live_checks.rs, crates/lumap-session/src/state/companion_view.rs, crates/lumap-app/src/editor/lab/drawn.rs, crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/wire.rs, crates/lumap-control/assets/remote.js, crates/lumap-session/src/state/control.rs]
depends: [screens-on-a-surface]
added: 2026-12-15
---
Guests are in the room and a message opens on the wall. The way out must be one press from anywhere.
notifications-with-manners does the same for lumap's own notices (*Friends are here*): one switch
for both if that one is built first.

What to build:
- **Cover all**: every surface that shows a screen is plain black in the next picture. It stands in
  the top bar while any screen is on the wall, in show mode, on a key (a free one, in the app's own
  shortcut list), at `/screens/cover` (1 or 0) and on the phone. Afterwards the same place says
  **Uncover**.
- Each screen has its own **Cover**. Covered is a state of this run, not of the show file, and
  Ctrl+Z does not undo it.
- Every phone role may cover, guests too. Only the computer and the Full remote may uncover. A cue,
  a rule, MIDI and OSC may cover, never uncover: an OSC 0 is refused with a line that says so.
- lumap covers by itself when the computer is locked, asks for an administrator's yes, wakes from
  sleep or changes user, and stays covered until somebody at the computer presses Uncover. The
  windows helper reports when the desktop is not the person's own.
- A cue may fade a covered screen in: it fades in black, and the cue card says "Film is covered".
- Blackout always wins and changes nothing about covering. Coming back from it shows no more than
  was uncovered before.
- The capture keeps running while covered, so uncovering is at once; after ten minutes it drops to
  one picture a second.
- Go live lists every screen: "Film on Wall: uncovered, guests will see it", with **Cover** beside
  it.

Pictures that leave this computer: wherever lumap makes a picture of its output that is not the wall
itself (the companion's view, the lab's picture, what an assistant is sent, the small wall on a
phone in remote-wall-in-your-hand, a thumbnail written to disk), a screen is a dark card with its
name. The choice is made once, where the scene for such a picture is built, and a test fails if a
new one goes round it. The Full remote may see it through a switch that is off at first.

A recording through the camera does contain the wall: before recording with an uncovered screen, one
line and **Cover and record** / **Record as it is**. Music of lumap is in the film, the sound of the
window is not: say so.

Tests: one press covers two screens in the next frame; a guest can cover and not uncover; a cue
cannot uncover; lock covers; none of those pictures holds a pixel of the fake screen.

Done when: all of that is green and docs/design/screens.md has a part "Before friends come".
