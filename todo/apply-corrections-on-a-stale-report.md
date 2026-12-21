---
id: apply-corrections-on-a-stale-report
title: Apply corrections on a stale alignment report must not crash
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/align/surface.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. lumap-vision align/surface.rs about 264-273 indexes out[*start] past the end when the mask has fewer points than when the report was made; the caller is lumap-app editor/scan/align/mod.rs about 390 (apply_alignment). A report made before the surface changed must be refused with a sentence, never a panic. Test with a report made, the mask shortened, then Apply corrections through the real panel.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
