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

A second audit, of the picture's way to the wall, asked for the same two things with a fuller
plan. Where the two differ, follow this one: the guard asks whether a frame is stuck and not when
the last one was drawn, so an idle editor never restarts.

What is wrong: **Live, nothing says that a projector is gone.** **What the user meets.** The cable
comes out and the wall is dark. The laptop still shows the picture in a green frame, and says "Its
window is open".

**Evidence (seen in code).** `editor/displays.rs` `look_for_displays` replaces the list of
displays in silence. `outputs.rs:247` skips the window but leaves the projector in `open_outputs`.
So the live monitors (`steps/bus.rs:311-331`) stay green and the status line counts it
(`show_mode.rs:278`). The health strip has camera, MIDI, OSC, remote, sound and power, but no
projector. The DISCONNECTED and NOT FULL SCREEN pills are drawn only in the editor's top bar
(`panels/shell.rs:254`), which is not there live.

**Fix.** 'Live says when the projector is gone' below.

The plan: Live says when the projector is gone.

**What.** A projector pill in the live health strip, first in the row, that tells the truth.

**Why the user would notice.** "Projector: unplugged" in red, instead of a green frame round a
dark wall.

**How.** `projector_health(editor, monitors)` beside `camera_health` in `steps/bus.rs`, built on
`output_pill::classify`. Pass `monitors` into `LiveCtx`. States: "Projector: on", "Projector: not
full screen", "Projector: unplugged". The monitor's frame turns `LIVE` (red) and says "Unplugged.
The show goes on and returns here when it is back." The status line counts windows that are really
on a display. `look_for_displays` writes a status and a journal line when one goes and when one
comes, and the phone gets the same words. The pill's accessible name is its text.

**Files.** `crates/lumap-app/src/editor/panels/{show_mode,output_pill}.rs`, `panels/steps/bus.rs`,
`editor/{displays,journal}.rs`, `crates/lumap-control/src/web/wire.rs`.

**Needs.** Nothing.

**Risk and fallback.** None worth naming.

**Done when.** A UI test goes live with two displays, takes one away, and finds "Projector:
unplugged" and a status line with 0 windows. It gives the display back and finds "Projector: on".

**Size:** small. **Value:** 4. **Sure:** 5.

What is wrong: **The restart guard guards the wrong moments.** **Evidence (seen in code).**

- It runs only for a show started with `--restart-on-stall`, as the start with Windows does
  (`startup.rs:48`). Going live from the editor has no guard.
- It looks only at the time since the last frame (`editor/mod.rs:314-321`), not at "is a frame
  stuck", which the freeze log does ask (`stuck_in`). An editor with nothing moving draws no
  frames. So after a start with Windows, leaving the show on the start page, or with pictures
  only, can look like a freeze after 30 s, and lumap restarts itself (likely, not tried).
- `relaunch_self` passes only the first start's arguments, not the open show, windows and live
  state that `recover.rs` keeps.
- The freeze log goes blind when `frame()` returns, so a hang while showing the picture has no
  name.

**Fix.** 'A guard that helps' below.

The plan: A guard that helps.

**What.** A restart only when a live show is really stuck, and back to the same moment.

**Why the user would notice.** A frozen show returns by itself. An idle lumap never restarts.

**How.** Arm it in `enter_show_mode`, disarm it in `exit_show_mode`. Fire only when
`stuck_in(limit)` names a part, with a limit of 20 s. Restart through `recover::args` with show,
windows, live, cue and its time, so one road serves both cases. Afterwards say "lumap stopped
answering while opening a film, and started again." At most once in ten minutes.

**Files.** `crates/lumap-session/src/{watchdog,recover,resume}.rs`,
`crates/lumap-app/src/editor/{mod,frame}.rs`, `crates/lumap-sources/src/live_input/startup.rs`.

**Needs.** The "showing the picture" part from `missed-pictures-counted`.

**Risk and fallback.** A driver hang can survive a restart. After two tries stop, and keep the
log.

**Done when.** Tests: idle for a minute does nothing; stuck while live fires once, with the open
show in its arguments; stuck while editing only logs.

**Size:** small. **Value:** 3. **Sure:** 4.

The added part was read from the code on 2026-12-15, not run on the rig.
