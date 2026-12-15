---
id: projector-window-of-its-own
title: Live, the projector is drawn by a thread that nothing in the editor can stop
status: open
priority: 2
area: perf
files: [docs/developers/lab.md, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-render/src/gpu.rs, crates/lumap-render/src/gpu_context.rs, crates/lumap-render/src/scene.rs]
depends: [content-drawn-off-the-frame-loop]
added: 2026-12-15
---
It replaces overhaul-p8-decoupled-3plane-engine, which asked for things the window library cannot
give (one setting for all its windows). Its other two wishes stay with this task as later steps:
no repaints while the editor is idle, and only a light progress sheet drawn while a scan runs. The
first half of the fault below is mended: a minimised editor now asks for its frames through the
projector's window.

What is wrong: **Minimising lumap starves the wall.** **What the user meets.** They minimise lumap
to pick music, and the wall turns into a slide show.

**Evidence (seen in the window library's code, not on a wall).** eframe 0.37 lets a minimised
window ask for a frame at most every 100 ms (`run.rs:16-26`, `:368-383`) and sleeps 10 ms after
each (`winit_integration.rs`). lumap asks through the main window, and projector windows are drawn
inside its frame. So a quiet show falls to about 10 pictures a second. `docs/developers/lab.md` says
"about 45". That fits when something in the projector window asks by itself (a message, the light
bridge), because that window is not held back. One look at `fps` on the rig settles it.

**Fix.** This task, for good.

The plan: The projector's own window and thread.

**What.** Live, the wall is drawn by a thread that nothing in the editor can stop.

**Why the user would notice.** A film can open, a dialog can hang, lumap can be minimised or
covered, and the wall does not blink.

**How.** `eframe::create_native` gives an event handler that lumap can hold inside its own, so
lumap makes the projector windows itself and passes all other events on. Each window gets a wgpu
surface from the shared device, its own `GpuRenderer`, Fifo, and a queue of 2 (1 later, once the
ledger is clean). Its thread loops: wait for the display, take the newest `Arc<Scene>`, move the
fades, draw, show, note the time. The editor sends scenes through a one-place slot. Blackout is a
flag the thread reads itself, so the phone and the key work even when the editor hangs. Toasts,
the countdown, the light bridge and the hand cursor become draws in the scene. **Edit on the
wall** and scans keep today's window, so the first step is live only. If no scene comes for 2 s,
go on with the last one; after 10 s, fade slowly to the waiting scene and log it.

**Files.** New `crates/lumap-app/src/editor/wall_thread/`,
`editor/{mod,outputs,outputs_paint}.rs`, `crates/lumap-render/src/{gpu,gpu_context,scene}.rs`.

**Needs.** `content-drawn-off-the-frame-loop` (b) first: without it the scenes stop when the
content does. A small trial on the rig before the rest: window, surface, thread, colour bars,
ledger.

**Risk and fallback.** The greatest risk here. Two window roads for a while, and DirectX is touchy
while a window goes full screen (`outputs.rs` says so). Keep the old road behind a setting, and
use it by itself when the new window fails twice.

**Done when.** A test blocks the editor for 3 s, and a fake display's ledger shows no missed
picture. On the rig: an hour live with the editor busy, under 10 missed.

**Size:** large. **Value:** 5. **Sure:** 3.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

Note (2026-12-15, screens): The new window must keep what screens-card-for-several and screens-behind-the-picture need: clicks fall through it, it is left out of screen captures, and it stays on top.
