---
id: light-layers
title: lumap keeps what each place does with light: direct, bounced, shiny, dark
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/unreached.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-15
---

The direct and the bounced light are worked out once, in direct-light-decides. This task keeps the
rest and saves them all with the scan.

The plan: Light layers: what each pixel does with light.

What: Work out five small pictures from the photos the scan already takes: light gained, share of
it that came straight from the projector, tint, "changes by itself", and how fine a stripe
survives.
Why: Removes "bounced light counts as projector light", and helps with "colour does not separate
objects". From one saved scan **[real]**, medians inside small boxes. The phone changed its
exposure between photos by up to a factor of two (found by stage one), so the share is given as
first computed and then corrected in two ways: by unlit places, and by that plus "pattern and
inverse add up to white and black":

| Place | Photo brightness | Bounced share, uncorrected | Corrected, two ways |
| --- | --- | --- | --- |
| Ceiling above the picture | 97 | 1.00 | 1.00, 0.91 |
| Shadow on the wall | 68 | 1.00 | 0.95, 0.81 |
| Wire object | 101 | 0.84 | 0.77, 0.69 |
| Lit wall, two places | 210, 203 | 0.35, 0.39 | 0.49, 0.41 |
| Pale chair back | 188 | 0.22 | 0.34, 0.27 |
| Second pale chair back | 192 | 0.66 | 0.59, 0.53 |

What this shows: **shadow and spill stay well apart from lit wall** uncorrected and in both
columns. Telling objects apart does not hold up: one chair is below the wall and the other above
it, and the ranges inside the boxes overlap. The exact shares are not settled: after the first
correction the pairs still added up to 7 to 36 % too much. I also tried two other ways to find the
gains. Both broke the adding-up rule badly, so I dropped them, but with them the gap between
shadow and wall shrank or vanished. The layer is only as good as the gains.

The other saved scan, stripe contrast kept at 4 and 32 px from today's `sharp.png`: doorway 64 and
85 %, door 11 and 88, wall 5 and 85, lamp 1 and 45, carton 2 and 22, box front 1 and 4. These are
objects the photo shows as nearly the same white. Here too the cause is partly focus, not
material.
How:
1. While photos come in, keep small sums per camera pixel. For pair `k` (pattern `P`, inverse
   `Q`), black `K`, white `W`: first divide every photo by its own exposure gain, as stage one's
   `one-exposure-for-all-photos` finds it. One factor per pair is not enough: within one pair the
   two photos can differ by two. The gains are known only once all photos are in, so keep the sums
   per pair at half size, or the photos until the decode.
2. `gain = W - K`. `bounced = 2 * min_k(min(P, Q) - K) / gain`, over stripes 16 to 64 px wide on
   both axes (the minimum removes pixels that sit on a stripe's edge). `direct = max_k |P - Q| /
   gain`.
3. `own light`: the spread over `k` of `(P + Q) - (W + K)`, corrected. A still thing gives noise;
   a television, a candle or a person does not.
4. `tint`: the gain's red, green and blue shares against the main wall's. Needs the black photo in
   colour, which is thrown away today.
5. Lit or only bounced: put the limit in the dip between the two humps of the scan's own histogram
   of the bounced share, not at a fixed number. (From the table I would expect it between 0.5 and
   0.8 **[guess]**; I did not draw the histogram, and see-through things land in that gap.) No
   clear dip: today's rule. `unreached.rs` uses that in place of "under 10 levels".
Files: new `crates/lumap-vision/src/layers.rs`; `graycode.rs` (`Decoder::add`);
`crates/lumap-session/src/scan/session_tick.rs` (colour black photo); `scan/data.rs` (save
`layers.png`); `unreached.rs`.
Needs: **stage one's exposure gains, first.** Without them the shares of lit things are a fifth to
a half off. Then stage five's measured brightness curve when it exists; my numbers used none. One
pass over the stripes should feed this and stage five's "One clean photo from the stripes". Gives
every later stage a true "the projector reaches here" mask.
Risk and fallback: blur raises the bounced share, so a soft surface looks like wax: compare only
within places of like sharpness, and between objects use the layer as one weak vote. If the pairs
do not add up to white plus black within 10 %, keep today's rule; the scan above would fail that
test until stage one's finer correction works. No pairs kept (old scans): the same.
Done when: on the synthetic room with one bounce and a blur, shadow and spill are marked with
under 3 % error where today's rule misses them; on the wall, the overlay shows the shadow beside a
chair.
Size: small after stage one's gains. Value: 4. Sure: 4 for lit against bounced, 2 for telling
objects apart.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**In plain words:** the scan already takes all the photos needed to tell, for every place, how much light it gained from the projector, how much of that came straight and how much bounced, its tint, whether it changes by itself (a television, a candle), and how fine a stripe survives there. Today none of that is kept. Keep it as five small pictures with the scan, and use the first to decide properly where the projector reaches.

**Where it lives:** crates/lumap-vision/src/unreached.rs, graycode.rs (`Decoder::add`), crates/lumap-session/src/scan/session_tick.rs, scan/data.rs; `layers.rs` does not exist. `direct-light-decides` and `one-exposure-for-all-photos` are no longer on the list: crates/lumap-vision/src/graycode_direct.rs and exposure.rs (with exposure_solve.rs) look like their results, so the "needs stage one's gains, first" may now be met. Check that before starting, and reuse the direct share from graycode_direct.rs rather than working it out a second time.

**UI/UX:** the layers are data for later steps. A person sees two things:
- The scan's result gets one more view beside the unsure view: "Show where the projector's light reaches". Lit places plain, places that only get bounced light hatched, places it does not reach dark. Words under it: "The projector lights 82 % of this picture directly."
- "Changes by itself" places (a television, a candle, a person who moved) get a line in the scan's troubles when they are large: "Something here changed by itself during the scan (a screen or a flame?). lumap ignored it."
- No new setting. An old scan without layers shows today's view.
- The scan must not take longer for the person: the sums are kept while photos come in. Measure the scan's time before and after.
- The view has a spoken name; hatched, not only coloured. Nothing changes in a live show.

**Done looks like, besides the synthetic room:** the synthetic test (shadow and spill marked with under 3 % error where today's rule misses them) in CI; the fallback tested (pairs that do not add up within 10 % give today's rule); `layers.png` saved and read back; a UI test switches the view on by its name on a made scan and reads the words; the histogram the plan did not draw, drawn for the saved scans and put in the pull request; docs/rig/scan-details.md; an ADR for `layers.png`; CHANGELOG.md.

**Split when taken:** 1. `layers.rs`: gain, bounced share and the limit from the histogram's dip, replacing "under 10 levels" in unreached.rs. 2. "Changes by itself" and its trouble line. 3. Tint (needs the black photo kept in colour). 4. The view in the result.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-light-layers.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
