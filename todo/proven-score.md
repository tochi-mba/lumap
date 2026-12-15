---
id: proven-score
title: One number says how much of the map is proven, and it is tested to be true
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/scan/align/mod.rs, crates/lumap-app/src/editor/scan/align/sheet.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-session/src/scan/data.rs]
depends: [the-proof-pass, scan-bench]
added: 2026-12-15
---
The plan: "Proven": one score that can be trusted.

What: Show the share of outline length proven to be within the goal, and name the rest.
Why: "26 within, 3 off, 4 not measured" is for experts, and "aligned" can hide unseen sides. An
average error hides the one bad side.
How: for each sample, with measured miss `m`, error `s` and goal `T` (2 camera px, 1 where the
photo allows), the chance it is within is `Phi((T - m)/s) - Phi((-T - m)/s)`. Proven means 95 % or
more, **measured in photos taken after the last correction**, and no spill there. Unseen counts as
not proven. Score = proven length over total length. The words: "96 % proven within 3 mm. Not
sure: the right side of the tall panel (too dark)". Each side keeps one of: proven, close, unsure
(why), hidden. Keep it with the scan, and grey it out when `bumped-put-it-back` finds movement.
The number itself is tested: on the bench, of sides called proven at least 97 % must be right. If
not, widen every `s` by the factor that makes it true.
Files: new `crates/lumap-vision/src/align/score.rs`; `editor/scan/align/{mod,sheet}.rs`;
`editor/panels/scan/done.rs`; `crates/lumap-session/src/scan/data.rs` (`ScanInfo`, optional
fields).
Needs: `scan-bench`, `the-proof-pass`, `rim-light`. Gives the naming and reveal stages an honest
mark.
Risk and fallback: in a hard room the score is low though it looks fine. Say "could not prove",
never "wrong".
Done when: the 97 % rule holds on the held-back rooms and when sharpening or bounced light
doubles. On the wall: measure ten proven sides by hand; none over the stated distance.
Size: small. Value: 5. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
