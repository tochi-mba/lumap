---
id: content-drawn-off-the-frame-loop
title: A heavy look slows itself and nothing else: content is drawn on threads of its own
status: open
priority: 1
area: perf
files: [crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/sequence.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-session/src/state/live_checks.rs, crates/lumap-sources/src/pool.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/lib.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-15
---
The best candidate for the freezes of 5 to 6 s in todo/freeze-after-telling-the-companion.md. Part
(a) is small and comes first.

What is wrong: **One thread does everything, so anything slow freezes the wall.** **What the user
meets.** The wall stops for a moment, or for 5 to 6 seconds.

**Evidence (seen in code).** Drawing content, opening files, starting ffmpeg, the rules, pads,
phone, camera, panels, both windows and waiting for both displays all happen in `LumapApp::frame`.
Some things that stop the wall today:

- `video/mod.rs:205-219` `probe` waits for ffprobe with no time limit. Tried: 130 to 190 ms on a
  laptop at full load. On a sleeping network drive nothing ends it.
- `Frame::load` decodes a whole photo. `sequence.rs:11` reads up to 2,000 pictures before going
  on.
- While the Go live sheet is open, every frame asks the disk for every song and picture
  (`readiness.rs` `preflight_music`, `live_checks.rs:81`). Every 2 s it also draws each scanned
  projector with the slow reference renderer (`readiness.rs` `preflight_wall_now`).
- `pool.rs:160-171` waits for helper threads with no time limit, once for each generator. See
  "Where a frame's time goes".

**Fix.** this task and `projector-window-of-its-own`.

Where a frame's time goes: a show with 26 generators.

Worked out from the code. The repository holds no measured table for these, so treat the last
column as a guide.

| Step | Work | About |
|---|---|---|
| Draw 26 looks | 26 x 65,000 dots in 64-bit numbers, one look after another, each split in 4 and waited for | 10 to 30 ms with four free cores |
| Cues, pads, phone, rules | small | 1 to 2 ms |
| Panels | text and buttons | 2 to 6 ms |
| Upload | 26 x 262 KB = 6.8 MB a frame, 400 MB a second at 60 | 1 to 3 ms |
| Mix on the graphics card | up to 26 full-wall layers, 54 million dots a frame, and again for the editor's own view | 5 to 15 ms on a built-in card, mostly beside the rest |
| Pause after the work (gone since pace::next_frame_in) | 16 ms | 16 ms |

That is 30 to 57 ms, or 17 to 33 pictures a second. The same work without the pause gives 24 to
60. The pause is the cheapest thing to remove, the 26 drawings the next.

**The 5 to 6 second freezes.** The code has a mechanism that fits. It is not a proof. Each look
waits until the slowest of its helper threads is done, 26 times in a row. When seven compilers
hold every core, a woken helper waits its turn, some tens of milliseconds and often more than
once. 26 waits of 200 ms make 5 s. That also explains why the log blamed "the show" and no single
look. A second suspect is memory: Windows could not start a service within 30 s that day and the
whole computer went down, which looks like it ran out. To tell them apart, add up the waiting time
inside `pool.rs` and write it, with the free memory, in the line for a slow step: "5.4 s drawing
the content, 5.1 s of it waiting for helpers, 0.3 GB free". `missed-pictures-counted` has it.

The plan: One hand-over per frame, off the drawing thread.

**What.** Content is drawn by a thread of its own. The frame loop only takes what is ready.

**Why the user would notice.** A heavy look slows itself down and nothing else. No more long
freezes from content.

**How.** Two changes. (a) One wait instead of 26, still on the frame loop: spread the work over
LOOKS, not inside one look. One job per look in a shared queue, the calling thread draws too, one
wait at the end. (b) A thread `lumap-content` that owns the `SourceSet`'s sources. Each frame the
app sends one small message: time, shown ids, changed settings, music pulse, room light. The
answer is a map from id to `Arc<Frame>` in a one-place slot where the newest wins. What is late
after one refresh arrives next time, and `pace` notes it. The app keeps a read-only copy for
`frame(id)`, `behind` and `heaviest_sources`. Opening files and films moves there too. Run the
helpers one step above normal priority if a safe crate allows it (`thread-priority` is one to
check, with its licence).

**Files.** `crates/lumap-sources/src/{pool,source_set,lib}.rs`, new `content_thread.rs`,
`crates/lumap-session/src/state/editor_ops.rs`, `crates/lumap-app/src/editor/frame.rs`.

**Needs.** Every `FrameSource` is already `Send`.

**Risk and fallback.** Content is up to one frame later than the cues. The lab's photos and the
headless `render` need "this exact time": keep a waiting call for them and for tests.

**Done when.** A test source that sleeps 300 ms leaves the other sources on time and
`poll_sources` under 1 ms. 26 generators with one wait give the same bytes as today.

**Size:** (a) small, (b) medium. **Value:** 5. **Sure:** 4.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.
