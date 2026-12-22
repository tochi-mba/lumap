---
id: glossy-bounce-bench
title: A glossy thing's sharp reflection is not taken for direct light
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/graycode_direct.rs]
depends: []
added: 2026-12-20
---
The direct-light rule holds when bounced light is smooth compared with 64 px stripes. A narrow mirror-like reflection that keeps structure at 32 to 64 px pushes the direct estimate up, and a flipped bit then reads wrong. Add a bench with such a bounce and decide whether the glow check or a wider set of stripe pairs should catch it. Both graycode_direct.rs and graycode_softread.rs also hard-code 250 as clipped.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** a scan tells light that came straight from the projector from light that bounced off something else. That works when the bounce is smooth. A mirror-like thing (a glossy cupboard, a picture's glass) throws a sharp copy of the stripes, the scan takes it for direct light and reads a wrong place there. Nobody has a test that shows this. Make one, then decide which guard catches it.

**Where it lives:** crates/lumap-vision/src/graycode_direct.rs and graycode_softread.rs; both have `CLIPPED: u8 = 250` (lines 35 and 39), a second copy of one number: make it one. The benches are crates/lumap-vision/examples/scan_bench.rs and the synthetic room in crates/lumap-vision/src/studio.rs.

**No UI:** nothing a person sees changes in this task. It adds a test room and writes down a decision. If the decision changes what a scan marks as unsure, that is a second task with its own words.

**Done looks like:** a bench room with a narrow mirror strip that keeps structure at 32 to 64 px; a test that shows today's wrong reading there (it must fail before the fix and be kept); the decision (glow check, or a wider set of stripe pairs) written in docs/plans/one-scan.md with the numbers; `CLIPPED` defined once.

## Docs & ADRs to update

- docs/plans/one-scan.md, docs/rig/scan.md or scan-details.md where a person would notice; CHANGELOG.md.

Note (2026-12-22, crew4-glossy-bounce-bench): Written 2026-12-22, not built or run: see docs/plans/untested/glossy-bounce-bench.md
