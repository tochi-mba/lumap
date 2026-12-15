---
id: one-clock-for-all-cameras
title: A slow phone and a quick webcam together see one person, not two
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs]
depends: [cameras-come-back-by-themselves]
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
