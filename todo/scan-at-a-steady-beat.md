---
id: scan-at-a-steady-beat
title: A scan takes half the time: patterns run at a steady beat
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/sync.rs, crates/lumap-session/src/scan/story.rs]
depends: [patterns-that-say-their-number]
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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-session/src/scan/session_tick.rs`, `sync.rs`, `story.rs`, `how_long.rs` (the time promise); `crates/lumap-session/src/camera.rs`. `scan/stream.rs` is new. The fake camera for tests is `crates/lumap-sources/src/live_input/camera/fake.rs`; `scan_through` in `crates/lumap-session/src/scan/session_tests.rs` walks a whole scan.

## UI/UX

- No new control: the way is chosen by lumap, never by the person. An expert can force today's way with a setting in the preferences file, named in `docs/rig/scan-details.md`.
- What a person sees: the scan is about half as long. The time promised before the scan (`how_long.rs`) and the time left during it (`story.rs`) must be the new, measured ones; scan-says-if-it-is-good-enough also wants that promise honest.
- When it falls back: one plain line in the scan's progress, not an error: "This camera's video is too uneven for the quick way. Going on the careful way: about 1 minute more." The scan is not restarted and nothing is asked.
- When patterns are shown again at the end: "Taking 4 photos again." so the person does not think it hangs.
- Stop works at every moment, also while frames are sorted afterwards (today there is no Stop while decoding, see scan-buttons-that-do-what-they-say).
- The patterns are on the projector as today; nothing else is drawn there. A scan cannot start during a live show, as now.
- Guide: `docs/rig/scan.md` (how long a scan takes), `docs/rig/scan-details.md` (the two ways and the setting). CHANGELOG under Changed. A try-out card: the same room both ways, under 0.3 projector px apart.

## Test that drives the real way in

A session test runs a whole scan through `scan_through` with the fake camera at lags of 0.3 to 3 s with drops and freezes, 50 seeds, and compares each photo's label with the truth; and a UI test in `ui_tests/scan_first_tests.rs` or beside it sees the fallback line when the fake camera freezes.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
