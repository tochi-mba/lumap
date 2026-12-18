---
id: looks-drawn-by-the-graphics-card
title: Looks drawn by the graphics card at the projector's own sharpness, one family at a time
status: open
priority: 2
area: render
files: [crates/lumap-render/src/software.rs]
depends: [missed-pictures-counted]
added: 2026-12-15
---

The plan: Looks drawn by the graphics card, one family at a time.

**What.** The 60 or so looks at the projector's own sharpness, and almost free for the processor.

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

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
