# 0018: Looks drawn by the graphics card

- **Status:** Accepted; the first part (Plasma, not yet used by the app) is built
- **Date:** 2026-12-22
- **Related todo / PR:** `looks-drawn-by-the-graphics-card` and the parts it was split into

## Context

A look is drawn on the processor, at about 256 pixels a side, and enlarged 5.6 times
on a full HD wall. Drawing it larger costs in proportion: three written for Christmas took 44
to 114 ms a frame at 969 x 535 on the owner's computer, against a target of 8 ms. The picture is
then copied to the card, which would have drawn it at full size in the first place.

Three things make the move less than simple. A shader has 32-bit numbers, which are coarse for
a look that has run for days, and no 64-bit whole numbers, which the looks' `hash` is made of. The oracle is
the specification of every pixel lumap throws, so a look may not become something only a card can
draw. And the frame of a look is read by more than the renderer: the Library's tiles, the lab and
the phone want its bytes too.

## Decision

**One description, two painters.** `LookPicture` (`crates/lumap-render/src/gpu/looks.rs`) is all
that is needed to draw one picture of a look: kind, time with the speed counted in, tint, pulse,
size. `LookPicture::by_processor` draws it with `lumap_sources::generator`, which is the
specification and stays for good. `LookPainter` draws it on the card. The dial and the hour join
the description with the first look that needs them.

**A look's shader** is one `src/shaders/look_<name>.wgsl` holding `fs_main`, behind a shared
`look_common.wgsl` that mirrors `generator/canvas.rs` (where a pixel is, tint, dither, rounding).
A row in `SHADERS` lists it. A kind without a row is the processor's.

**What depends on the time is worked out in 64 bits, on the processor, and sent.** Each motion's
angle is wrapped to one turn first, so a week in is as smooth as the first minute. Whatever the
processor works out once a frame (which window is lit, where a spark is) is sent as numbers, never
worked out again in WGSL. Noise is sent as the frame's `Lattice`, in a small texture: the hash is
never ported.

**Parity is tested for each look**, in `tests/look_parity.rs`: both painters at 341 x 192, at four
moments, ten hours in and a week in, then tinted, with music, at 1920 x 1080, tall and tiny. A look
that is a rule for each pixel must be within one step of 255 everywhere: the arithmetic and the
dither are the same, so only rounding may differ. A look that cannot meet that (a photograph read
through the card's filter, lights added up in a 16-bit texture) states its own bound beside its
name and why, never above a mean of 2 of 255. `Thresholds::GPU` is not used: it is for a whole
scene and would let one pixel in a hundred be anything.

**Whatever holds light back sees what the shader drew.** The flash test
(`generator/flash_tests.rs`) stays on the processor's version, and speaks for a shader only as far
as parity does. It passes because of what `GeneratorSource` does before it draws: the safe speed,
the song lock and the softened pulse. So the source makes the description, after those three. The
one limiter at the output, for flashes and for white over large areas (`made-things-stay-safe`), is
not built yet. It has to measure the picture on its way to the projector, with the shader's looks
in it. A processor's frame of the same look is not enough. The road is done when a test shows that, or, while there is no limiter, when that
test stands in `made-things-stay-safe` as a condition of its own done.

**The app falls back a look at a time.** A shader the card refuses is told to the log once and that
look is drawn by the processor, as it is today. No frame is ever black for it.

**How the app will use it** (the next part, not built). A surface's picture becomes a frame or a
`LookPicture`. The oracle draws the description with `by_processor` at the size it names, so
`gpu_matches_software_oracle` covers the road without a special case. The renderer draws each look
once a frame, into a texture kept by source id, at the largest size any surface needs, no more than
1920 on the long side. The processor then draws a look only when somebody asks for its bytes, at
the size it does now. Three things in the renderer count on a frame's bytes and need an answer
there: a scene is "the same picture" when its frames are the same `Arc` (a description is compared
by value), the crop is worked out from the frame's size, and whoever wants a frame's bytes (a tile,
the phone) must ask for the processor's picture. What limits light may not: see above.

**The budget** is 8 ms for 26 of them up at once at 1920 x 1080 on a laptop's built-in card: half of a 60 Hz
frame, leaving the rest for warping, films and the editor. It is measured in three places, and only
the last decides:

1. `look_costs` in `tests/look_parity.rs` prints both painters' time for each look. On lavapipe the
   card is the processor, so it can show a shader that is far too dear, and cannot show a gain.
2. `gpu_ms` in the heartbeat, with `gpu_by` for how it is known (ADR 0014, its note of 2026-12-22).
   It is built, and times the projectors' composite pass only: a look's own pass is outside the
   card's stamps until the road brings it in. The app does not ask its device for timestamps yet,
   so there the number is the most the card can have taken, not what it took.
3. The missed-pictures count on the rig with 26 up at once: a try-out card.

When pictures are missed, the one step-down of `slow-looks-are-said-and-eased` halves the side of
the dearest look. There is no second one here.

**Order.** Every kind is in one group; each group is a to-do.

1. Plasma, tested, unused by the app (this change).
2. The road through the app: `looks-drawn-by-the-graphics-card`. Before any more looks, because
   until it is there none of them does anything for anybody.
3. `looks-on-the-card-one-rule-a-pixel` (18): only arithmetic and the time.
4. `looks-on-the-card-lists-of-shapes` (12): the same, with a short list of numbers a frame.
5. `looks-on-the-card-noise` (7): brings the noise texture.
6. `looks-on-the-card-many-lights` (7): brings small lights drawn as quads and added up.
7. `looks-on-the-card-photographs` (17): brings photographs, and needs the lights.
8. `overlays-and-room-light-on-the-card`: what is not a look but is drawn the same way.

Strobe stays on the processor: it is two pixels by two, and all that matters of it is its rate.

## Alternatives considered

- **Draw at 512 on the processor.** Four times the pixels for about four times the time, when three
  to-dos already fight slow looks. It stays right for a look with no shader yet, if it fits.
- **One language for both painters** (WGSL run on the processor, or Rust compiled to a shader). It
  removes the second copy, but also the independent specification: a mistake would be in both. It is
  a large dependency too.
- **Port `hash` as two 32-bit halves.** It works, but it is the piece most likely to differ in one
  bit between drivers, and a table is smaller than the code.
- **Draw the look straight in the surface pass.** It saves a texture, but then crop, bars, mips,
  masks and linear light need every look's shader, and a look on five surfaces is drawn five times.
- **Compute shaders.** A look is one full-screen triangle; the fragment stage is what every card
  lumap runs on does best, and `downlevel_defaults` promises little more.

## Consequences

- A look now has two copies once it has moved. Changing one without the other fails
  `look_parity`. A new look starts on the processor; its shader comes after.
- A look that counts in pixels (`CrtPhosphor`'s scan lines, `LissajousLaser`'s two-pixel line) gets
  finer when it is drawn at the projector's size. Both painters agree, so no test says so: look at
  it, and give it a size of its own in the picture's measure if it is worse.
- A picture on the wall is sharper than its tile in the Library, and is otherwise the same.
- `sin` in WGSL is only promised between -PI and PI: use `wave` in `look_common.wgsl`.
