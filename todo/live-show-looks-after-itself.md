---
id: live-show-looks-after-itself
title: A live show looks after itself: freeze guard, an unplugged projector said on screen, errors shown
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-session/src/watchdog.rs, crates/lumap-session/src/recover.rs]
depends: []
added: 2026-12-15
---
See todo/freeze-after-telling-the-companion.md: this is what makes a freeze survivable.

What is wrong: **The live console never says that the projector is gone.** An unplugged
projector's window is dropped on purpose (`editor/outputs.rs:243-250`), but the only readers of
that fact are the top bar's projector button and Wall Sim, and neither is the live console. The
health strip there (`steps/bus.rs:health`) lists camera, MIDI, OSC, remote, sound and power, not
the projector, and the status line goes on counting "1 projector window(s)"
(`panels/show_mode.rs:276`). Errors are not drawn in show mode either: `panels.error` is drawn
only by `shell::toasts`, which `live_frame` does not call (`frame.rs:540-560`). *Fix:* this task.

What is wrong: **An ordinary Go live has no safety net for a freeze.** The watchdog runs only with
`--restart-on-stall` (`editor/mod.rs:314`), which **Go live** never sets. A freeze has been seen
on the real rig (`todo/freeze-after-telling-the-companion`). *Fix:* this task.

What is wrong: **File boxes stop the wall (freeze suspected, not seen).** Open, Save as, Add songs
and Add media use the blocking file box on the drawing thread (`panels/dialogs_io.rs:46-125`), and
projector windows are drawn by the same thread (`editor/outputs.rs:377`). `Ctrl+S` in a live show
that was never saved opens one (`shortcuts.rs:257` to `mod.rs:643`), against the comment two lines
below it.

The plan: A live show looks after itself.

What: the freeze guard for every show, the projector's health on the live console, errors that are
seen, and file boxes that cannot stop the wall. Why: in front of friends is when it must not fail
silently. How: start the watchdog in `enter_show_mode` and stop it on leaving, with a longer time
while a file box, a scan or a sleep may hold the loop. Add a projector entry to `bus::health` from
`waiting_for_monitor` and `windows_not_fullscreen`: "Projector unplugged. Plug it back in, the
picture returns by itself". Call the error part of `shell::toasts` from `live_frame`. Run `rfd`
boxes on a thread and take the answer in a later frame. `Ctrl+S` in an untitled live show saves by
itself with the show's name. Files: `editor/{mod,frame,outputs}.rs`,
`lumap-session/src/{watchdog,recover}.rs`, `panels/{show_mode, dialogs_io,shell_chrome}.rs`,
`steps/bus.rs`. Needs: `nothing-lost-while-live`, so a restart loses nothing. Place "Place on free
displays" with the editor's display. Risk and fallback: a restart nobody needed: wait 30 seconds
before acting, and keep the rule `recover.rs` has (never twice within 60 seconds). Done when: a
test holds the loop and the guard fires only in a show; an unplugged fake display is red on the
console within a second. Size: medium. Value 5. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
