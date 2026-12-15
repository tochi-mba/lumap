---
id: remote-taps-land-and-say-so
title: Every tap lands, even when lumap is idle, and the phone says what happened
status: open
priority: 1
area: remote
files: [crates/lumap-control/src/web/routes.rs, crates/lumap-session/src/state/control.rs, docs/interactive/phone-remote.md, crates/lumap-control/src/mcp_tools.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-control/assets/remote.html, crates/lumap-session/src/state/music.rs, crates/lumap-control/src/mcp_preview.rs, crates/lumap-control/src/lib.rs, crates/lumap-control/src/midi.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list.

What is wrong: **The phone (and an AI) is told "done" before anything was tried.** Seen in code.
`routes.rs:73-78` answers ok when the request is well formed. If the editor then refuses (no next
cue, a doubled GO inside the GO guard, the wall belongs to a show, an address that is not there),
`poll_remote` drops the reason (`control.rs:692, 706`). The page already has a "Not done: ..."
line, and the manual promises it (`docs/interactive/phone-remote.md`), but a refusal by the editor can never
reach it. The MCP door does the same: `"ok": true, "queued"` (`mcp_tools.rs:206`), so an AI
believes a refused change happened. *Fix*: this task.

What is wrong: **An idle lumap does not hear a phone, a controller or a lighting desk until it
draws again.** Seen in code; the length of the wait was not measured. The three queues are emptied
only when a frame is drawn (`frame.rs:52-67`). `frame.rs:ask_for_the_next_frame` (649-680) asks
for frames when something moves, in show mode, or every half second while the gamepad reader runs.
On the start page, or in Design with still pictures and the lamp off, nothing asks: a GO waits
until the mouse moves. In Perform with a still picture it can be half a second late. The lab had
this problem and has a wake-up call for it (`lab/mod.rs:200-203`); the remote, OSC and MIDI have
none. *Fix*: the same call in all three (this task).

What is wrong: **"Stop fade" stops the show and its music.** Seen in code. The button
(`remote.html:279`) sends `/api/cue/stop`, which becomes `StopShow` and `cue_stop`
(`music.rs:187-194`): cues, fade and songs. Someone who wants to keep a look by stopping the fade
ends the music. *Fix*: call it **Stop show**, hold to press like blackout, and beside it offer
**Pause show**, which already exists.

The plan: Every tap lands, and says what happened.

What: a tap from a phone, a pad or a desk works at once even when lumap is idle, and the phone
shows a tick or the reason it was refused. Why the user would notice: GO goes when pressed. "GO
ignored: pressed again within 1.0 s" appears on the phone and not only on a computer nobody is
looking at. How: (a) a shared `Waker` (`Arc<Mutex<Option<Box<dyn Fn() + Send>>>>`) in
`lumap-control`, called after each `tx.send` in the web server, `OscServer` and the MIDI callback,
set by the app to `ctx.request_repaint()`; (b) the page adds a random `id` to each request that is
not a slider; the route answers 202 `{"id"}`; `poll_remote` collects `(phone, id,
Result<CommandOutcome, String>)` and the hub sends that phone a `done` event: ok, or the bus's own
sentence; (c) the button shows "sent" until `done` comes, and after 2 s without one says "lumap is
busy"; (d) the MCP door waits up to 3 s for the same result and returns `isError: true` with the
sentence (the preview call already waits this way, `mcp_preview.rs`). Files:
`crates/lumap-control/src/{lib,midi}.rs`, `web/{mod,routes,stream}.rs`, `mcp_tools.rs`,
`state/control.rs`, `crates/lumap-app/src/editor/mod.rs`, `assets/remote.js`. Needs: nothing. Risk
and fallback: a flood of messages must not draw more often than the screen; `request_repaint`
already collapses repeats. A page from an older version sends no id and gets today's answer. Done
when: a test with an idle harness gets a frame asked for after one OSC message; a test that sends
GO with no next cue receives `done` with the reason; on the rig a still Design page answers a
phone within 0.1 s. Size: medium. Value 5. Sure 5.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): From the audit of every control: one press lies outright. 'Hold on wall' (remote.html:112, remote.js:880) sends /ambient/hold, which holds the scene OFF until released. It is the first row of controls-phone; whoever takes this one first should fix that word.
