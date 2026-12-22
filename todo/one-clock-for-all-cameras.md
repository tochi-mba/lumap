---
id: one-clock-for-all-cameras
title: A slow phone and a quick webcam together see one person, not two
status: open
priority: 1
area: vision
files: [crates/lumap-session/src/vision.rs]
depends: []
added: 2026-12-15
---
What is wrong: **A stuck picture is believed for ever.** Found by the other two auditors as well
(`what-the-camera-should-see`, `one-honest-camera-light`). For several cameras it matters more: a
stuck camera that still "sees" a hand would win against the one that sees the truth. *Fix:*
theirs, plus the freshness rule in this task.

The plan: One clock for all cameras.

**What:** Every picture is dated to when it was *taken*, not when it came.
**Why the user would notice:** A slow phone and a quick webcam together give one you, not two.
**How:** `taken = arrived - delay(camera)`, with a spread (half a picture plus the measured
unevenness). Delay from the scan, the proof, or `what-the-camera-should-see`; none known: the
camera may count people, not place them. The world keeps the last 6 s of sights; a late one is put
in its place and the tracks are worked out again from there (a few hundred small steps). Carry on
for 0.4 s at most. A camera over 0.5 s behind the quickest one that sees the same spot never
steers; it confirms, counts and keeps numbers alive. The same picture twice is no news: skip it
and let the camera grow old. For drawing, glide over 0.15 s instead of jumping.
**Files:** `vision/world/`, `session/eyes.rs`, `session/vision.rs` (dates, skipping equal
pictures).
**Needs:** nothing for dates and skipping. **Risk and fallback:** A wrong delay pulls two sights
apart: when the same person is always offset *along their way*, slide the delay until they fit.
**Done when:** the echo test: one person, cameras 0.1 and 1.5 s late, ten minutes, never two
people; the handover numbers above hold as limits.
**Size:** small to medium. **Value** 4. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

## Added 2026-12-22 (todo review: as the code stands and what is left; read from the code, not run)

Check first: the clock itself seems to be built and not yet used.
`crates/lumap-session/src/vision_clock.rs` (included from `vision.rs`) has `FrameClock`,
`Sight`, `Track`, `WorldClock` and `WorldConfig`, with the numbers of this plan as constants
(6 s of history, carry on for 0.4 s at most, the 0.5 s steering rule, 0.15 s gliding), and
`vision_clock_tests.rs` beside it. grep finds `WorldClock` used only in those tests: no
camera's pictures go through it. So what is left is the wiring, and the echo test end to
end:
1. each camera's pictures are dated when taken (`arrived - delay(camera)`), with the delay
   from the scan or the proof; a camera with no known delay may count people, not place them;
2. the same picture twice is skipped, so a stuck camera grows old instead of being believed;
3. what reads people and hands takes them from the clock's tracks. That third step is
   `one-room-many-eyes`, which waits for this one; do 1 and 2 here.
`what-the-camera-should-see` and `one-honest-camera-light` are no longer on the list.

UI/UX. No new control, and no new words unless a camera is too slow to steer.
- What a person notices: with a slow phone and a quick webcam, they are one person on the
  wall, not two, and a pen line glides instead of jumping.
- A camera more than half a second behind is still used to count and confirm. Say that
  where cameras are listed in Rig, in plain words: "This camera is 1.5 s behind, so it helps
  count people but does not steer the pointer." The number is the expert's part.
- A stuck picture is said once on that camera's row ("This camera's picture has stopped").
- During a show nothing changes on the projector because of this; blackout is untouched.
- Words to update: `docs/rig/several-cameras.md`, `docs/plans/people-and-cameras.md`,
  `CHANGELOG.md`.

Done looks like: the echo test through the session with two fake cameras 0.1 and 1.5 s late
for ten simulated minutes and never two people (not a test of `WorldClock` alone, which
exists); a test that a camera repeating one picture stops steering; if a sentence is added,
a UI test reads it in Rig.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/several-cameras.md` -- multi-camera calibration, walkaround, or audience-view behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: raised to priority 1 (audit section 3, priority inversion): a to-do of that priority has this one in its depends.
