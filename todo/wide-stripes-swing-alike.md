---
id: wide-stripes-swing-alike
title: A reading whose wide stripes do not swing alike is marked unsure
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/graycode_error.rs, crates/lumap-vision/src/reading_error.rs, crates/lumap-vision/src/scan_bench/tests.rs]
depends: [glossy-bounce-bench]
added: 2026-12-22
---
The decision of glossy-bounce-bench (docs/plans/one-scan.md, 'A sharp reflection'): a glossy side that mirrors the stripes is read where its reflection lies, and neither the glow check nor another set of stripe pairs for the direct light catches it.

**What is wanted:** after a pixel is read, look at each of its stripe pairs of 32 px or wider (bit 4 and up). One that swings under three quarters of the direct light, though the place read is over 12 projector px from that pair's nearest edge, makes the reading unsure. The edges of bit b lie at 2^b plus a multiple of 2^(b+1). Where the paint is brighter than the reflection the reading is right and looks the same, so mark it, do not remove it: raise its chance of being wrong, with a reason of its own (reading_error.rs, graycode_error.rs). The reason byte's four flag bits are all taken, so say first how the new reason is kept; it is saved with the scan.

**No UI** beyond what already shows an unsure reading.

**Done looks like:** in the scan bench's Room::cupboard at gloss 0.35 about half of the readings over 8 projector px off are marked, and at most 1 in 1000 of the wall's; plain walls with a lens blur up to 7 px mark none. The bench's test a_glossy_side_is_read_where_its_reflection_lies_and_a_matt_one_is_not counts what is in the map, so marking does not turn it red: make it count the wrong readings left unmarked, and turn its last assertion round. The numbers that led to this come from a Python copy of the decoder, so measure them again in Rust first. Left out on purpose: a reflection that swamps the paint, which one pixel cannot tell; a mirrored patch of the map runs the other way, which is a task of its own if the bench says it is worth it.

## Docs & ADRs to update

- docs/plans/one-scan.md, 'A sharp reflection'; docs/rig/scan-details.md if a person would notice; CHANGELOG.md.
