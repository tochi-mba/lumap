---
id: honest-error-on-every-reading
title: Every reading says how far off it may be
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/depth.rs, crates/lumap-vision/src/merge.rs, crates/lumap-vision/src/doubt.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-session/src/camera.rs, crates/lumap-vision/src/image.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: []
added: 2026-12-15
---
The first version can ship alone and early. The second part (more distinct frames, kept finer than
one level) comes with it, because both need the frames that the median throws away today.

The plan: An honest error on every reading.

What: Each reading gets two errors (across and down, in projector px) and a chance of being plain
wrong. They replace `confidence` and `band` wherever something is weighed.
Why: The faults listed at the end. Every later stage weighs readings, and today's numbers mislead
both ways. Weights taken from `band`, as stages three, four and five plan, would throw away
perfect edge readings. The user gets "unsure" marks that mean something.
How:
1. Noise per pixel and photo: from the spread of the 3 to 7 frames, which `camera.rs` `median` now
   drops, with a floor of 0.5 levels (stage one's figure) and the rounding of 8 bits. Widened by
   how far `P/g + Q/h` misses `white + black`.
2. Error from the fit in `read-the-greys`: `sigma^2 = r^2 / (A^2 * sum(w m'^2))`, with weights
   scaled to mean 1, `A` the pixel's swing, `m'` the slope of the expected value, `r` the larger
   of the noise and the fit's remainder. Add the field's own error from `hold-the-picture-still`.
3. Chance wrong: from how many times its noise each used bit stood clear of zero, combined over
   the bits, plus the height of the second-best peak, plus "no neighbour within 3 px agrees".
4. Check against the truth: on the bench, 68 % of readings must lie within one sigma and 95 %
   within two. Scale once if not.
5. Save as `cam2proj-error.png` (two 8-bit logarithmic sigmas, chance wrong, reason) beside
   `cam2proj.png`. Old scans without it: today's `band`, as now.

A first version can ship before 1: `on_edge` readings get 1 projector px, others `band / 3.5`, and
**per axis** instead of the worse of both.
Files: `graycode.rs`, `correspondence.rs` (`Correspondence` gains `sigma` and `doubt`),
`camera.rs` (return the spread), `depth.rs`, `merge.rs`, `doubt.rs`, `scan/data.rs`, `store.rs`.
Needs: `read-the-greys` (done) for the full version. Gives weights to stages three, four and five, and
the list of places to light again to `one-second-pass`.
Risk and fallback: errors shared by a whole patch (slide, bounced light) do not show in one
pixel's fit. Stage four's line rule is an independent test: if over 2 % of "good" readings miss
their line by 3 sigma, double all sigmas and say so.
Done when: the two coverage numbers hold within 5 points on 12 synthetic rooms, and readings
called "under 1 % wrong" are wrong in under 1 %. On the wall: the "unsure" overlay lights up
glossy and dark things, and not clean stripe edges.
Size: medium. Value: 5. Sure: 4.

The faults:

- **Two confidence numbers, neither of which is one [code, real].** `confidence` is brightness.
  And `band` overstates the error of every pixel that sits on a wide stripe's edge, where the
  reading is in fact best. In `dragons`, next to fine readings:

The plan: Photos finer than one level.

What: Average distinct frames and keep fractions of a level, instead of an 8-bit median of any
three.
Why: Not for normal light, where noise is already under half a level. For daylight and dark
things, where stripes are 3 to 8 levels deep and rounding to whole levels costs up to a sixth of
the signal.
How: A frame counts as new only if it differs from the last by more than a few pixels in a sparse
sample: codecs repeat still frames, so three in a row may be one. Per pixel take the mean of the
frames within 2 sigma of the median, stored in 16 bits (level times 64). Collect until the
standard error of the anchor is under 0.15 levels, at least 3 and at most 15 frames. In daylight
repeat pattern, inverse, pattern, inverse and average the differences, which cancels a slow drift
of light. Skip the first frames after a change: the codec sharpens a still picture over the next
few.
Files: `crates/lumap-session/src/camera.rs` (`median` stays for other callers),
`crates/lumap-vision/src/image.rs` (a 16-bit grey), `graycode.rs`, `session_tick.rs`.
Needs: `one-exposure-for-all-photos` (not on the list: done or renamed) uses the same 16-bit values.
Risk and fallback: a frame of the previous pattern in the set would poison a mean; the 2 sigma cut
and `patterns-that-say-their-number` guard that. With fewer than 3 distinct frames in the time
allowed, use today's median.
Done when: studio stripes 4 levels deep with noise 2 decode at least 1.5 times the pixels they do
today. On the wall: a daylight scan reads more than the careful scan before it.
Size: small. Value: 2. Sure: 4.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it stands:** the note at the end says what was built on 2026-12-20 (crates/lumap-vision/src/reading_error.rs and graycode_error.rs exist; `cam2proj-error.png` is saved). `read-the-greys` and `one-exposure-for-all-photos` are no longer on the list (crates/lumap-vision/src/graycode_softread.rs and exposure.rs look like their results). This file is now a list of what is left and is too big for one change.

**Split when taken (in this order; each is one change):**
1. Run the twelve-room coverage bench that was written and never run; scale once if it says so. Nothing else may build on the errors before this.
2. The weighers use it: find, lens, homography, outline and merge read the new per-axis error instead of `band_sigma`, one at a time, each with its before and after on the bench.
3. Noise per pixel from the spread of the frames: `median` in crates/lumap-session/src/camera.rs returns the spread.
4. The 2 % line-rule check that doubles all errors and says so.
5. The "unsure" picture in the scan's results.
6. Photos finer than one level (the second plan above), which needs 16-bit greys in crates/lumap-vision/src/image.rs.
7. The slide field's own error, after todo/hold-the-picture-still.md.

**UI/UX (parts 4 and 5 are the ones a person sees):**
- Where: the scan's result (crates/lumap-app/src/editor/panels/scan/done.rs), where `Sharpen the unsure spots` already is. A view "Show where the scan is unsure": the room's photo with the unsure places hatched (a pattern, not a colour alone) and a line of words: "Unsure: 6 % of the picture, mostly shiny and dark things."
- Hovering a place says why in plain words: "Too dark to read", "Shiny: the light bounced", "The stripes were too fine here", never "sigma" or "band".
- Experts get the number on hover: "about 1.5 projector pixels".
- When part 4 doubles the errors: one line in the details, "This scan was less exact than it looked, so lumap trusts it less."
- An old scan without the error picture says nothing new and works as before.
- Nothing changes in a live show. The view has a spoken name and is reached with Tab.

**Done looks like, for part 5:** a UI test opens a made scan's result, switches the view on by its name and reads the line of words; the picture was looked at on a real scan with something glossy in it (lit up) and a clean stripe edge (not lit up); docs/rig/scan-details.md; CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
  - `docs/reference/troubleshooting.md` -- add symptoms, diagnostic hints, and recovery steps for new failure/fallback states.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-honest-error-on-every-reading.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-20, lumap-todos): 2026-12-20: built in crates/lumap-vision reading_error.rs and graycode_error.rs: a per-axis error and a chance of being wrong for every reading, saved as cam2proj-error.png and carried in ScanLight (ADR 0013). NOT built: nothing weighs by it yet (find, lens, homography, outline, merge still use band_sigma), noise per pixel from the frame spread (camera.rs must return the spread), the slide-field error, the 2 percent line-rule check, the unsure picture in the scan results, photos finer than one level. The twelve-room coverage bench was written without being run; if CI fails it, its message prints the factor to scale by. Split the rest into tasks before taking it again.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3 asked for one-second-pass in depends; not added: one-second-pass already waits for this to-do (through its chain), so it would be a cycle.
