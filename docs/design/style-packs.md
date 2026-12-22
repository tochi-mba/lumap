---
updated: 2026-12-22
related: [clocks.md, ../ambient/atmospheres.md]
---
# Style packs

Change the colours of every clock and panel at once.

9 style packs. A **style pack** recolours clocks, both notification panels, device status, now playing
and every widget, wherever they are shown. The photo frame keeps its colours, and so does now playing
while *Show album art* is on. Looks, pictures and films keep theirs too.

| Pack | Address value | Look |
|---|---|---|
| *Minimal* | `minimal` | White on black, hairline strokes, no glow |
| *Neon* | `neon` | Cyan and magenta with a soft halo |
| *Retro LCD* | `retro_lcd` | Amber and teal, like an LCD |
| *Organic* | `organic` | Warm sage and ochre with a slow shimmer |
| *Ink on paper* | `ink_on_paper` | Warm sepia, for pale walls |
| *Gallery* | `gallery` | Cream ivory and bronze |
| *Horology* | `horology` | Champagne figures and brass on black, like a watchmaker's dial |
| *Cinema* | `cinema` | Warm tungsten with no blue and no glow, for a dark room with a film on |
| *Synthwave* | `synthwave` | Ice white with ultraviolet and magenta-amber bloom |

## Choose a pack

1. Open the Ambient workspace.
2. Go to *Timing, style & daylight*.
3. Choose a pack under *Style pack*. *Default* is no pack.

**You should see:** every clock and panel change colour at once.

Perform, LIVE LOCK and the phone remote have the same choice, under *Style*. An automation can set a
pack too.

To give one piece a pack of its own, press *Customize* on its row and choose it under *Piece style*.
*Scene* follows the pack of the whole scene.

The addresses are `/ambient/style_pack` and `/ambient/piece/<id>/style_pack`: a name from the table, or
empty or `none` for no pack.

## How it works

A pack only recolours light that is already drawn, so it never puts a bright plate on the wall. It keeps
its light well apart from the colour of the scanned wall, dark or pale. Warning reds take the pack's
alert colour, so a warning still reads as one.
