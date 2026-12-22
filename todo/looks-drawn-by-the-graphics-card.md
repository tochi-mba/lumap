---
id: looks-drawn-by-the-graphics-card
title: The app draws a look on the graphics card, at the projector's own sharpness, where there is a shader for it
status: open
priority: 1
area: render
files: [crates/lumap-render/src/gpu/looks.rs, crates/lumap-render/src/scene.rs, crates/lumap-render/src/gpu.rs, crates/lumap-render/src/gpu_draw.rs, crates/lumap-render/src/software.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/source_set.rs]
depends: []
added: 2026-12-15
---
Read docs/adr/0018-looks-drawn-by-the-graphics-card.md first: it is the design and the order of the
parts. This is the second part, the road through the app. The first is built:
`LookPainter` (crates/lumap-render/src/gpu/looks.rs) draws Plasma with a shader at any size, and
crates/lumap-render/tests/look_parity.rs holds it to the processor's drawing. Nothing in the app
uses it yet, so today every look on a wall is still drawn by the processor at about 256 pixels a
side and enlarged. The other looks are `looks-on-the-card-one-rule-a-pixel`, `-lists-of-shapes`,
`-noise`, `-many-lights` and `-photographs`, and they wait for this.

**Why a person would notice.** Looks stop being soft on a big wall, the fan slows, and many looks at
once do not stutter. Nothing new is pressed; names, tiles, settings and addresses do not change.

**What to build.**
- `SurfaceDraw` (scene.rs, 982 lines: split it before adding to it) carries a frame or a
  `LookPicture`. The description has to come from the generator source, so move `LookPicture` to
  lumap-sources. It lacks the dial and the hour: a look that has one set stays on the processor
  until a look that needs them moves.
- software.rs draws the description with `by_processor` at the size it names, so
  `gpu_matches_software_oracle` covers the road.
- `GpuRenderer` keeps one texture for each look's source id, draws it once a frame at the largest
  size any surface needs (no more than 1920 on the long side) and binds it where the uploaded
  picture is bound now. It must be dropped like any other texture (gpu_cache.rs).
- The generator stops drawing its picture on the content thread when nobody asks for its bytes.
  Without this step nothing is saved. Find everybody who asks (`SourceSet::frame`): the Library's
  tiles, the lab, the inspectors, the phone, the room view (lumap-session room_view.rs). They get the
  processor's picture at today's size.
- Whatever holds light back (the limiter for flashes and white in `made-things-stay-safe`, and
  anything else that measures flashing or white) measures the picture on its way to the projector,
  with the shader's looks in it, never only a processor's frame.
- `GeneratorSource` makes the description, after its safe speed, its song lock and its softened pulse
  (`drawn_pulse`): one made from the raw speed or the raw music could flash past three a second.
- `LookPainter::new` builds every shader and waits for the driver. Make it with the renderer, never
  in a frame, and say how long it takes on a real card: it grows with every look moved.
- `gpu_ms` in the heartbeat times the composite pass only. Bring the looks' passes into it.
- Two scenes are the same when their frames are the same `Arc`; compare a description by value, or
  a look freezes or is drawn again for nothing. The crop and the bars are worked out from the
  frame's size (`Project::placed`): give them the look's.
- A shader the card refuses: that look is drawn by the processor, never a black frame. `LookPainter`
  already tells the log. Say it in Rig's readout of the graphics card too, in plain words: "Looks
  are drawn by the processor on this computer".

**Done looks like.** A test opens a project with Plasma on a warped surface through `SourceSet` and
`Scene`, draws it with both renderers at 1920x1080 and compares them; one that the content thread
drew no Plasma picture meanwhile; one with the shader refused that is not black; one where two
windows show the same look and it is drawn once. Goldens unchanged, or the lead agrees why not: a
look drawn larger is a different picture. The flash test stays on the processor's version, and a
second one counts the flashes in what the card drew for Plasma at speed 10 with music, through this road: three a second at most. Whatever
limits flashes and white by then is shown, by a test, to act on a look the shader drew; if
`made-things-stay-safe` is not built yet, that test is written into it as a condition of its done.
A frame-budget test beside crates/lumap-render/tests/frame_budget.rs. The time
a frame before and after on a real card, not lavapipe, before the changelog claims any speed; a
card in tryout/ for 26 looks up at once and the missed-pictures count, target under 8 ms a frame.
Blackout untouched. A reviewer who did not write it reads the change: it is rendering.

**Numbers so far.** Plasma at 1920x1080, the median of 60: 63 ms drawn and copied by the processor, 13 ms
by the shader on lavapipe, which is software Vulkan on the same 4 cores (optimised test build, on a
machine busy with other builds, 2026-12-22). Rough, and not a graphics card: it says the shader is
not dear, not what a show gains. The processor draws Plasma at 341x192 today, not at this size. Run
`look_costs` in look_parity.rs on the rig for the real figure.

`looks-sharp-and-unstretched` wants looks at 512 on the processor. A look on the card does not need
it; leave that step to looks with no shader. The one step-down for a slow look is
`slow-looks-are-said-and-eased`, not a second one here.

## Docs & ADRs to update

- `docs/adr/0018-looks-drawn-by-the-graphics-card.md`: its status, and anything decided otherwise.
- `docs/rig/projectors.md` if it says how sharp a look is; `CHANGELOG.md` and
  `docs/reference/whats-new/0-17.md`: one line, only for what the app then does.
