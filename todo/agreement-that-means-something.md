---
id: agreement-that-means-something
title: Two looks that agree are proof, and lumap says so
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/merge.rs, crates/lumap-session/src/scan/placement.rs, crates/lumap-session/src/scan/data.rs]
depends: [walkaround-stops-the-harm, scan-planes-fitted-properly]
added: 2026-12-15
---
What is wrong: **The check that the cameras agree does not work.** *Proved in the code, then
measured.* `build_local_translation` (`merge.rs:177`) lays one view over the other by one sideways
shift. Views from different places never fit like that. I ran the same steps on two scans of one
wall that truly agree: one flat fit explains 99 % of their points to within 2.5 camera pixels. The
check called **89 % of the wall "unsure"**. The second check, inside one projector pixel, can
never fire: it asks for more than 2 pixels of spread where about 1.4 is the most possible
(`merge.rs:351-358`).

What is wrong: **"Agrees within 0.0 px" in Place by light is empty comfort.** *Proved and
measured.* `evaluate_second_camera_addition` (`merge.rs:456-513`) compares only readings already
matched to the same projector pixel, so they always agree. On those two scans the answer was 0.00,
and it would be just as small for two different rooms.

The plan: Agreement that means something.

**What:** replace both false checks with one true one: do all looks and the projector fit one
room?
**Why you would notice:** "These two looks fit together to 1.6 px" is true; "something moved
between them" stops a bad join; places lit by bounced light get marked.
**How:** for each projector pixel seen twice, measure the distance from the line the other view
allows (the eight-point fit in `stereo_fit.rs`), or, with a pose, from where the solved room says
it should be. Drop `build_local_translation` and the spread test. *Unsure* becomes "over three
times the usual noise". For the whole: when under 60 % agree, say "The projector or something
large moved since the first look". For a flat wall use the flat fit. `PlacementReport` says this
number, or nothing with fewer than 60 shared points.
**Files:** `lumap-vision/src/{merge,stereo_fit}.rs`, `lumap-session/src/scan/{placement,data}.rs`.
**Needs:** the branch.
**Risk and fallback:** an error along that line is invisible to two views; the projector as third
eye catches most of it.
**Done when:** two agreeing looks from 30 degrees apart mark under 5 % unsure (today 89 % on a
real pair); a projector nudged 1 degree between looks at a room with boxes is refused in 48 of 50;
a patch lit by a mirror is marked.
**Size:** small. **Value** 3. **Sure** 5.

Paths are under crates/ unless they start with docs/ or todo/. Read from the code of 0.14.0 and 11
saved scans of one room on 2026-12-15. Proved: the code can only do that. Measured: a script over
saved scans. Worked out: a made-up room, best case. Stages 1 to 8, their order and who owns what
are in docs/plans/one-scan.md.
