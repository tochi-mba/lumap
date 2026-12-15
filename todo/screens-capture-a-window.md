---
id: screens-capture-a-window
title: lumap can take in the picture of one window or one display, live
status: open
priority: 2
area: media
files: [crates/lumap-core/src/project/source_def.rs, crates/lumap-sources/src/live_input/mod.rs, crates/lumap-sources/src/live_input/camera/reopen.rs, crates/lumap-sources/src/live_input/camera/source.rs, crates/lumap-sources/src/live_input/gamepad/helper.rs, crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/source_set.rs, docs/platforms.json, docs/plans/screens-on-surfaces.md]
depends: []
added: 2026-12-15
---
The engine for showing a screen on a surface; screens-on-a-surface gives it a face. Read
docs/plans/screens-on-surfaces.md first. A window in a show is live input, like the camera, not a
widget.

What to build:
- Core: `SourceKind::Screen(ScreenShare)`, tag `screen`. Fields: `called` (the person's own name for
  it), `shows` (`window` or `display`), `app` (the program's file name, such as vlc.exe, no folder),
  `fps` (30), `pointer` (true). Never a window title or a path: they carry names and messages. Serde
  defaults on all; an unknown `shows` opens as "Choose again". Address `/source/<id>/pointer`.
- A module `live_input/screens/` behind a trait `ScreenBackend` (list the windows and displays, open
  one at a size and rate) with a fake, as cameras have.
- Capture: the ffmpeg that cameras use, `gfxcapture=hwnd=N` or `hmonitor=N` with `max_framerate`,
  `capture_cursor`, `display_border=false`, `width`, `height`, `resize_mode=scale_aspect`, then
  `hwdownload,format=bgra,format=rgba` and `-f rawvideo -`. Newest picture only, never a queue.
- List: a small PowerShell helper in the style of `gamepad/helper.rs` (EnumWindows,
  EnumDisplayMonitors): handle, process id, program file, title, minimised, cloaked, rectangle,
  display. One JSON line a second, only while a picker is open or a screen is shown, and it ends
  with lumap. Titles live in memory for the picker only: never in a log, an error, the lab, the
  remote or a file.
- A handle is good only until the window closes, so it is never saved. Opening a show never starts a
  capture (see screens-on-a-surface); the source is black until the app gives it a handle.

Every edge:
- ffmpeg without gfxcapture (older than 8.1, on the path): ask `-filters` once, off the frame loop;
  say "Showing a screen needs the ffmpeg that comes with lumap."
- PowerShell blocked (a managed computer): "Windows does not let lumap list the windows here."
- Window made larger: ffmpeg keeps the first size and fits into it. When the size has been still for
  a second, open a second capture, swap on its first picture, end the first. No black between.
- Minimised: no new pictures come. Keep the last one, `Standby` says Minimised. A window that is
  minimised when picked gives no size: ask for it to be opened.
- Window closed or display gone: ffmpeg ends; `Standby` says Closed. Never go over to another window
  of the same program. A display that returns with the same identity may be taken again.
- All black for 10 s while the window is not minimised: a hint that the film may be protected, no
  more.
- A handle that now belongs to another process: compare the process id before opening.
- lumap ends or crashes: the child's pipe closes and it ends; test as for cameras.
- macOS and Linux: opens as "Only on Windows for now". Add the row `screens` to docs/platforms.json,
  planned there, and run `cargo xtask platforms`.

Tests: the arguments for each choice; a fake that closes, shrinks, minimises and comes back; a show
file with a screen survives open and save with no title in it; no title is written to the log.

Done when: the fake's picture reaches a surface in a test, and one real window does on the rig.
