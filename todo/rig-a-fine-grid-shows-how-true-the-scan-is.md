---
id: rig-a-fine-grid-shows-how-true-the-scan-is
title: A fine grid drawn through the scan's own map shows whether the scan is true
status: open
priority: 3
area: scan
files: [docs/rig/test-patterns.md]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** The test cards are drawn in the projector's own pixels or through a surface. None is drawn through the scan's map with lines close together (about 20 projector pixels). The try-out sheet a-fine-grid-on-a-flat-wall-stays-straight expects one and marks the step "Not built yet".

**What a person meets.** After a scan somebody wants to see with their own eyes whether it is good. A coarse grid looks fine when the scan has small waves or steps in it.

**Done looks like.** A test card that takes the scan's map of a flat wall and draws straight, evenly spaced lines through it. On a good scan the lines look straight on the wall; a wave in the map shows as a wave. A golden or oracle test draws it through a perfect map (straight) and one with a planted step (the step shows). A kittest puts it up by its name. Without a scan it is held, with the reason.

**UI/UX.** In the test cards: *Fine grid from the scan*, with the hover "Lines should look straight on a flat wall. Waves or steps mean: scan again." The wall shows lines only, no numbers or names, and *Take it off* clears it. The phone names it like any other card. It is not offered in a live show. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14; keep the lines thin so the wall is not a bright field.

## Docs & ADRs to update

- `docs/rig/test-patterns.md`, `docs/rig/scan-details.md`, and that try-out sheet.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a0b19e90a1500f668): Written 2026-12-22, not built or run: see docs/plans/untested/rig-a-fine-grid-shows-how-true-the-scan-is.md
