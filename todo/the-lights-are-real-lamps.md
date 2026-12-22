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

## Docs & ADRs to update

docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/real-lamps at 4217ec87 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example lights_sheet, argument "C:/Users/tochi/Downloads/lumap visuals/light-after" r2; goal 3 ms), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
