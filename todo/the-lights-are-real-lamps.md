---
id: the-lights-are-real-lamps
title: The Library's lights look like lamps, not flat rectangles
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/solid_soft.rs]
depends: []
added: 2026-12-21
---
White, Warm amber, Candlelight and Daylight are one flat colour with creased corners. Replace with Lamplight, Table lamp, Candle glow, Picture light and Soft wash: a hot middle, falloff worked out in linear light, cooler and warmer with distance, dimming that warms, slow life, dither against bands, brightness of their own, addresses for OSC and cues, 'Controllers match this light', moving pictures on the tiles. Old shows keep the light they have. Watch the trap in the report about Borrow a Colour. The tile of Warm amber never shows as on; pressing White again resets its settings. Formulas, colours and lines are in library-audit-light-2026-12-21.md in the session notes (audit of 2026-12-21: 1.5 out of 5).

Where it lives (checked 2026-12-22): the drawing is crates/lumap-sources/src/solid_soft.rs; the
tiles are `Tile::White` and `Tile::SolidLight` over `SOLID_PRESETS` in
crates/lumap-app/src/editor/panels/steps/content.rs ("Warm amber", "Candle glow", "Daylight")
under the Library filter *Light*; the tile's menu is library_menu.rs; Borrow a Colour's card is
borrow_colour_ui.rs; the ambient scene uses the names too
(crates/lumap-app/src/editor/panels/steps/ambient/room_canvas.rs,
crates/lumap-session/src/state/ambient_recipes.rs). Formulas and colours are in an audit file in
the session notes, not in the repository; the work is on the local branch in the hand-over note.

What it looks like on a real bedroom wall: a lamp, not a rectangle. A hot middle that falls off
to nothing with no visible edge and no bands; warmer as it dims; a very slow life (a candle's
breath, not a flicker). *Picture light* is a soft bar above a real frame; *Soft wash* covers a
whole surface evenly. Each starts by fading up over a second and ends by fading down. Music does
nothing unless the person ties it; people do nothing.

Done looks like: a render test per light shows no step over 1/255 between neighbours across the
falloff (no bands) and no pixel at full white in the default; a test that dimming warms; a test
that an old show with Warm amber opens and looks as it did; a UI test in content_tests.rs puts
each on by its tile's name, reads "On" on the tile, presses it again and finds the settings kept
(today pressing White again resets them); each setting has a parameter address and a test through
OSC; frame time at 1920x1080 measured and written in the change (the note's goal is 3 ms; 8 ms is
the ceiling).

UI/UX: Design, Library, *Light*. Tiles **Lamplight**, **Table lamp**, **Candle glow**, **Picture
light**, **Soft wash**, each a small moving picture. One click puts it on the selected surface;
the tile shows it is on in words. Settings in the inspector with plain names: *Brightness*,
*Warmth* (with the kelvin number beside it for the expert), *Size*, *Life* (still to lively).
*Controllers match this light* is a tick box with that exact name. With no surface selected the
tile says "Pick a surface first". Old names in old shows keep working and keep their look.
Safety: default brightness under full white, the slow life never faster than one change a
second. Live show and blackout as any content. Accessible names on every slider. Guide:
docs/design/library.md, and any page that names the old lights (grep docs/ for "Warm amber" and
"Candlelight"); CHANGELOG line.

Size: one change if the branch is good; otherwise split into (1) the five lights and their
tiles, (2) addresses and *Controllers match this light*, (3) the two tile faults.

## Docs & ADRs to update

docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/real-lamps at 4217ec87 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example lights_sheet, argument "Downloads/lumap visuals/light-after" r2; goal 3 ms), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
