---
id: screens-phone-trackpad
title: Idea: the phone, or a controller's stick, moves the computer's pointer on the wall
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/roles.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/assets/remote.js, crates/lumap-session/src/state/pads.rs, crates/lumap-sources/src/live_input/gamepad/helper.rs]
depends: [screens-cover-in-one-press, remote-cannot-be-hung, remote-guest-link-stays-a-guest]
added: 2026-12-15
---
An idea from the question how to use a screen on the wall, not only see it. From the sofa the
laptop's touchpad is out of reach.

What: a page *Pointer* on the phone: slide to move, tap to click, two fingers to scroll, hold to
drag, a text field that types. A ring shows the pointer on the wall while it moves. A controller can
do the same with a stick and two buttons, when the person gives it that job. A hand in front of the
camera is left out: its picture comes too late for anything but big buttons.

Safety: this is full control of the computer. Only the Full remote, off until switched on at the
computer (**Let phones move the pointer**), off again when lumap closes; while on, the top bar says
"A phone can move the pointer" with the switch beside it. Never Guest, Show, Room or Game.

How: movements go through the remote's own connection, newest first, at most 60 a second, to a
helper that calls SendInput. Windows blocks it for programs run as administrator, and does not say
so: when the pointer did not move, the phone says "Windows does not allow it here".

Edges:
- The phone sleeps during a drag: let the button go after half a second of silence.
- Two phones: the last one that touched has it.
- The pointer is on a display nobody sees: **Bring it to the wall**.
- A slow Wi-Fi may make it useless: try it once by hand before building the page, and drop the idea
  if so.

Done when: with a fake helper every gesture gives the right input, no other role can send one, and
on the rig a film is paused from the sofa.
