---
id: rule-hides-a-piece-with-a-fade
title: A piece an automation shows or hides fades instead of cutting
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/rules.rs, crates/lumap-core/src/ambient_snapshots.rs]
depends: []
added: 2026-12-22
---
Split from parts-of-the-day-cross-over on 2026-12-22 (read from the code, not run). `RuleAction::AmbientPieceVisible` and `ShowSurface` set `/ambient/piece/<id>/visible`, and the piece is gone or back in the next frame. When the piece that goes was the only one of its part of the day, the room also stays dark until the next part starts, even inside the crossfade.

Decide first: a rule can hide something private because somebody came in, and that must stay instant. So fade what a rule shows, and let a rule that hides fade only when it says so, or keep every hide at once and close this with that reason.

`SnapshotCrossfade` already blends two sets of pieces over 300 to 500 ms, but it drops a piece whose `visible` turns false at once.

Done when: a test fires a rule that shows a piece and finds it part way in, never more light than at full, and a rule that hides for privacy leaves nothing of it in the next frame.

## Docs & ADRs to update

- User documentation pages: `docs/ambient/day-parts.md`, if what a person sees changes.
- UI copy, glossary & validation: `docs/terms.json` only for a new word.
- Architecture Decision Record (ADR / Plans): none expected.
- Release notes: `CHANGELOG.md`.
