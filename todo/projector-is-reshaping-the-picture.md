---
id: projector-is-reshaping-the-picture
title: lumap says when the projector itself bends the picture, and what to press
status: open
priority: 2
area: scan
files: [docs/rig/projectors.md]
depends: [depth-from-one-scan]
added: 2026-12-15
---
The plan: "Your projector is reshaping the picture".

What: When the solved projector is squashed or leans, say so once, with what it costs and what to
press.
Why: Reshaping resamples every picture: blurred 1 px stripes, soft text, less light, and part of
the chip dark
([ProjectorCentral](https://www.projectorcentral.com/Understanding-Lens-Offset-and-Lens-Shift.htm)).
lumap does this job itself, better, so switching it off is a free gain. It would also give stage
one finer stripes: they arrive at chip pixels [guess, not measured].
How: From `depth-from-one-scan`'s matrix: squash outside 0.97 to 1.03 or lean over 0.7 degrees,
each by over 4 errors, rung 1 only. Text by case: squash near 0.90 and little lean: "picture is
stretched to fill the chip: set aspect to *native* or *16:9*". Otherwise: "keystone or screen fit
is on: switch it off; lumap straightens by itself." Show the gain in picture size if it is known.
A second proof without solving: a fine one-pixel checker looks striped (moire) when resampled; one
extra photo from the close-up, or ask the person to look. Never demand it: everything works with
it on. After it is switched off, the old scan is void: say so first.
Files: `crates/lumap-vision/src/calib/upgrade.rs` (the split); a trouble reason in
`crates/lumap-session/src/scan/`; `docs/manual.md`.
Needs: `depth-from-one-scan`, `know-what-kind-of-room-it-is`. Gives: stage one a sharper
projector.
Risk and fallback: a wrong accusation. Hence rung 1 and 4 errors only, and "seems to".
Done when: synthetic squash of 0.95 and more is named, a plain projector never over 200 rooms. On
the wall: the message appears today; after switching it off the next scan finds squash 1.00 +/-
0.01.
Size: small. Value: 4. Sure: 3 (that it reshapes: 5; which setting does it: 2).

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
