---
id: looks-drawn-by-the-graphics-card
title: Looks drawn by the graphics card at the projector's own sharpness, one family at a time
status: open
priority: 1
area: render
files: [crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-15
---
The plan: Looks drawn by the graphics card, one family at a time.

**What.** Every look at the projector's own sharpness, and almost free for the processor.

**Why the user would notice.** Looks stop being soft on a big wall, the fan slows, and 26 at once
is nothing special.

**How.** As in "Moving looks to shaders" above. The first change brings the road (`SurfaceDraw`
carries a look or a picture) and the three simplest looks. Then one family per change. Each look
gets time, speed, tint, seed, beat, shape, room light, and the noise table as a small texture.
Draw each look once a frame, at the largest size any surface needs, up to 1920 wide. When the
ledger counts misses, halve the side of the heaviest one.

**Files.** New `crates/lumap-render/src/shaders/looks/` and `crates/lumap-render/src/looks.rs`;
`scene.rs`, `gpu.rs`, `software.rs`; `crates/lumap-sources/src/generator/`.

**Needs.** The ledger. Best after `content-drawn-off-the-frame-loop` and
`projector-window-of-its-own`.

**Risk and fallback.** 32-bit numbers get coarse after hours, so send time wrapped to the look's
loop. A shader that fails to build uses the processor's picture. Two versions of each look must be
kept equal; the comparison test makes that cheap.

**Done when.** Each moved kind is within 2 of 255 on average at four moments, also after 10 hours
of clock. 26 looks at 1080p take under 8 ms on the laptop's card.

**Size:** large, in small changes. **Value:** 4. **Sure:** 4.

It replaces half of overhaul-p8-gpu-shaders-nv12-video. The processor's version stays as the
reference, for thumbnails, for the phone and for any machine where the shader fails. A look
becomes a picture or a description (kind, speed, tint, seed, beat, time, noise table); the card
draws it at the surface's true size into a texture, and nothing after that changes. A test for
each kind draws both at 341 x 192 at four moments and compares them, as
gpu_matches_software_oracle does. WGSL has 32-bit whole numbers only and the looks' hash() uses
64-bit ones, so upload the frame's noise table (Lattice) and do not port the hash. Order: looks
with one rule for each dot (waves, plasma, bricks), then photo scenes, then looks that add many
small lights, then overlays, room edges and room effects. Goal: 26 looks at 1080p in under 8 ms on
a laptop's built-in card.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

As the code stands. Not started: `crates/lumap-render/src/shaders/` holds `focus.wgsl`,
`post.wgsl`, `surface.wgsl` and `wall_sim.wgsl`, no `looks/`. `SurfaceDraw` is in
`crates/lumap-render/src/scene.rs`. The looks are drawn on the processor in
`crates/lumap-sources/src/generator/` at 256 pixels (`native_size`). "The ledger" is the count
of missed pictures in `crates/lumap-session/src/missed.rs`. "Moving looks to shaders above"
points at a section of the plan this text was cut from, which is not in this file. Of the
to-dos it names, `projector-window-of-its-own` is on the list; `content-drawn-off-the-frame-loop`
and `overhaul-p8-gpu-shaders-nv12-video` are not (done or renamed: check before relying on
them). `looks-sharp-and-unstretched` wants the same sharpness on the processor first; decide
which goes first, since the size work would be done twice.

UI/UX. A person presses nothing new.
- What they notice: looks are sharp on a big wall, the fan slows, and many looks at once no
  longer stutter. Names, tiles, settings and addresses do not change.
- When a look's shader will not build on a machine, the processor's picture is used and the
  person is not told on the wall. Say it once in the log and in Rig's readout of the graphics
  card, in plain words ("Looks are drawn by the processor on this computer"), so a slow
  machine can be explained.
- The Library's preview tiles and the phone keep the processor's picture; they must look the
  same as the wall, which the comparison test proves.
- During a show a look that falls back does so without a black frame; blackout is untouched.
- Guide: nothing to learn, so one `CHANGELOG.md` line per family moved ("Fire, water and sky
  are now drawn by the graphics card").

This changes rendering, so each change gets a reviewer who did not write it, and
`gpu_matches_software_oracle` stays green.

Done looks like, per change: the comparison test for each moved kind (both versions at 341 x
192, four moments, within 2 of 255 on average, also after 10 hours of clock), run with
`WGPU_BACKEND=vulkan` here; the flash test still passes on the processor's version, which
stays the reference; the 8 ms target is measured by a frame-budget test beside
`crates/lumap-render/tests/frame_budget.rs` and, on the rig, by the missed-pictures count with
26 looks up (a card in `tryout/`).

Split when taken (the to-do says "large, in small changes").
1. The road: `SurfaceDraw` carries a look or a picture, the noise table as a texture, the
   fallback, the comparison test, and the three simplest looks (waves, plasma, bricks).
2. One family per change, in the order given above: photo scenes, looks that add many small
   lights, overlays, room edges, room effects.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C17: raised to priority 1 by the lead. Three to-dos fight slow looks on the CPU (44 to 114 ms a frame against 8 ms) and looks-sharp-and-unstretched would double the CPU size; this is the real cure. The hand-kept look count was removed (audit C27).
