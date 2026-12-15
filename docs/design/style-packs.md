---
updated: 2026-12-15
related: [clocks.md, ../ambient/atmospheres.md]
---
# Style packs

Change the colours of every clock and panel at once.

9 style packs. A pack recolours clocks, both notification panels, device status, now playing
(only with *Show album art* off) and every widget but the photo frame, wherever they are shown.
It only recolours light already drawn, so it never puts a plate on the wall, and it is tuned
against the scanned wall colour. Warning reds take the pack's alert colour, so a warning still
reads as one.

| Pack | Address value | Look |
|---|---|---|
| *Minimal* | `minimal` | White on black, hairline strokes, no glow |
| *Neon* | `neon` | Cyan and magenta with a soft halo |
| *Retro LCD* | `retro_lcd` | Amber and teal, like an LCD |
| *Organic* | `organic` | Warm sage and ochre with a slow shimmer |
| *Ink on paper* | `ink_on_paper` | Warm sepia, for pale walls |
| *Gallery* | `gallery` | Cream ivory and bronze |
| *Horology* | `horology` | Champagne figures and brass on black |
| *Cinema* | `cinema` | Warm tungsten with no blue, low glare |
| *Synthwave* | `synthwave` | Ice white with ultraviolet and magenta-amber bloom |

Pick one for the whole scene in the Ambient workspace (*Style pack* under *Timing, style &
daylight*), on Perform and the LIVE LOCK console (*Ambient theme*), or from the phone remote;
*Default* is no pack. One piece can differ: *Customize*, then *Piece style* (*Scene* follows the
scene's pack). Addresses: `/ambient/style_pack` and `/ambient/piece/<id>/style_pack` (a name,
or empty or `none` for no pack). An automation can also set one.

## More on the packs

**Style packs.** A style pack restyles the clocks, both notification panels (the banner and
the glow), device status, now playing (unless it shows album art) and every widget but the
photo frame, wherever they are shown; looks, pictures and films keep their own colours. The
packs: *Minimal*, *Neon*, *Retro
LCD*, *Organic*, *Ink on paper*, *Gallery*, and three more. *Horology* is champagne figures
and burnished brass on black, a watchmaker's dial; *Cinema* is warm tungsten with no blue in
it and no glow, for a dark room with a film on; *Synthwave* is ice-white with ultraviolet and
magenta-amber bloom. Every pack keeps its light well apart from the scanned wall colour, dark
wall or pale.
