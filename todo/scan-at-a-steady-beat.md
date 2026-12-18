---
id: scan-at-a-steady-beat
title: A scan takes half the time: patterns run at a steady beat
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/scan/story.rs]
depends: [patterns-that-say-their-number, check-each-pair-and-shoot-again]
added: 2026-12-15
---

The plan: Do not wait for the lag 46 times.

What: Show the patterns at a steady beat, film all the time, and sort out afterwards which frame
belongs to which pattern.
Why: The faults listed at the end. 46 photos took 83 and 157 s. At a beat of 0.6 s it would be
about 28 s plus one lag [guess]. The time saved pays for `one-second-pass`, and a shorter scan has
less daylight change.
How:
1. The first five patterns go as today. They give the lag, its spread and the frame rate.
2. Beat = the largest of 0.5 s, 6 frames, and twice the spread. If that is over 1.5 s, stay with
   today's way.
3. Every frame arrives with its time (stage one asks for that stamp). Which pattern it shows:
   compare its thumbnail with the predicted one, `black + (white - black) * pattern(map)`, using
   the map so far; for fine stripes use stage one's tint. Then the best path through all frames
   that only stays or goes on by one (Viterbi).
4. From each pattern's run take the last third, only frames whose neighbours show the same, 3 to 7
   of them.
5. Patterns with under 3 good frames go on a list and are shown again at the end, the slow way.

Files: `crates/lumap-session/src/scan/session_tick.rs`, `sync.rs`, new `scan/stream.rs`;
`camera.rs` (keep the last 10 s of frames in grey: about 1 MB a 720p frame); `story.rs`.
Needs: stage one's arrival time and tint. Gives everybody time.
Risk and fallback: a phone that freezes or whose video fades slowly: with over 10 % of patterns on
the list, go back to today's way for the rest and remember it for this camera. A video that has
had less time to settle may also be less exact: compare both ways on the rig first. Patent: never
mix frames that show two patterns.
Done when: with the fake camera (lag 0.3 to 3 s, drops, freezes) no frame is given to the wrong
pattern in 50 runs, and the scan takes under half of today's time. On the wall: the same room read
both ways differs by under 0.3 projector px.
Size: medium. Value: 4. Sure: 3.

The faults:

- **Time goes into waiting [real].** 46 photos took 83 s and 157 s (1.9 and 3.5 s each, with one
  stall of 24 and 12 s). Each pattern waits out the camera's lag before the next goes up.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-daylight.md` -- bright-room / direct-light scan behavior.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
