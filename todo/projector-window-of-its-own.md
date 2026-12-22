---
id: projector-window-of-its-own
title: Live, the projector is drawn by a thread that nothing in the editor can stop
status: open
priority: 2
area: perf
files: [docs/developers/lab.md, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-render/src/gpu.rs, crates/lumap-render/src/gpu_context.rs, crates/lumap-render/src/scene.rs]
depends: []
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

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the files in the front matter exist;
`crates/lumap-app/src/editor/wall_thread/` is new. `docs/developers/lab.md` holds the "about
45" figure to correct.

UI/UX: mostly unseen, which is the point, but four things a person meets:
- Blackout is read by the wall's own thread: the key, the top bar's Blackout button and the
  phone's must each black the wall within one frame even while the editor hangs. That is the
  safety promise of this task; test it first.
- When the editor stops sending pictures: after 2 s the wall holds the last picture, after 10 s
  it fades slowly to the waiting scene. In the editor, once it answers again, a plain line:
  "lumap was busy for 12 s. The wall held its picture." No dialog on the wall, ever.
- The fall back: "Use the older way to draw the projector" is one switch in Settings, under
  the technical ones, with the sentence "Turn this on if the projector window stays black or
  flickers." When the new window fails twice lumap turns it on itself and says so: "The new
  projector window failed twice, so lumap went back to the older one. Your show is not
  affected."
- Toasts, the countdown, the light bridge and the hand cursor become draws in the scene: check
  each still shows where it did, and that none of the editor's own UI can reach the wall.
- The note of 2026-12-15 holds: clicks fall through the window, it is left out of screen
  captures, and it stays on top.
- Guide: `docs/perform/go-live.md` (what the wall does when the computer is busy),
  `docs/developers/lab.md`; CHANGELOG line "The wall keeps playing while lumap is minimised
  or busy".

Done looks like, by the real way in: the task's test (the editor blocked for 3 s, the fake
display's ledger shows no missed picture), plus a test that blackout sent from the phone's
route reaches the wall while the editor thread is blocked, plus the hour on the rig.

Split when taken (the task says "large" and "the greatest risk"):
1. The small trial on the rig: window, surface, thread, colour bars, ledger. Nothing shipped.
2. Live only: the thread takes `Arc<Scene>`, blackout as its own flag, the old road behind the
   setting.
3. Toasts, countdown, light bridge and hand cursor as draws in the scene.
4. The two later wishes: no repaints while the editor is idle; a light progress sheet during a
   scan.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-projector-window-of-its-own.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
