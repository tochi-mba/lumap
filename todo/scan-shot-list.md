---
id: scan-shot-list
title: A scan takes only the photos that help, and the extra ones that pay
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/story.rs, crates/lumap-session/src/scan/data.rs, docs/rig/scan.md, crates/lumap-vision/src/focus.rs]
depends: []
added: 2026-12-15
---
Two studies wrote a shot list. Where they differ the second wins: 4 photos that complete the
quarter shift in place of the 8 shifted ones, and 4 px stripes tried and not dropped blindly. They
placed about a third of the readings in one saved scan and next to none in two others.

The plan: A shot list that earns its photos.

What: Drop the stripes the camera cannot see and spend the time on photos that later stages need:
the room in colour, brightness steps, three colours, shifted stripes and a closing check.
Why: 4 to 8 of today's 46 photos carry nothing, while later stages guess at colour, material,
gloss and sub-pixel position. One visit must bring home everything.
How: At about 2.5 s a photo (the logs give 1.2 to 5.4 s), in this order:

| Photos | Number | What it buys, and for whom |
|---|---|---|
| Room light only, projector black, in colour, 9 distinct frames | 1 | The true look of the room: outlines of dark things, names of things, what daylight does |
| Full white, next to a black | 2 | As today |
| Grey steps at 128, 64, 32 | 3 | The camera's curve, an unclipped photo of white and glossy things, where gloss clips (`two-brightnesses-for-what-clips`) |
| Pairs from coarsest to the finest the camera resolves | 36 to 40 | Position. Today 44 |
| Shifted stripes, period 32 px, 4 steps, both ways | 8 | Sub-pixel position and direct against bounced light (correspondence, edges, gloss). The correspondence stage picks the pattern |
| Red, green, blue at a level that does not clip | 3 | Paint colour apart from room light: edges between equally bright colours, names, colour matching |
| White and black again | 2 | Camera nudged, daylight changed, exposure check |

Total 55 to 59 photos, about 2 min 20 s against 1 min 55 s. The finest stripe is chosen by
measuring: show the 4 px pair first, and keep it when at least 5 % of the lit pixels hold 20 % of
white minus black. Leave out the 2 px pair unless the camera has at least one pixel per projector
pixel. If time is short, drop from the bottom of this order: colours, grey steps, shifted stripes.
Never the closing pair. "Light swept from the projector" is covered by the shifted stripes: every
pixel sees the same edges of light pass in 8 photos that a single moving line would need hundreds
for. Relief from slanting light is not available, because the projector does not move.
Files: `graycode.rs` (`PatternFrame` gains `Level`, `Colour`, `Shifted`), `session.rs`,
`session_tick.rs`, `story.rs` (time left), `data.rs` (optional `room.png`, `level-*.png`,
`colour-*.png`; optional fields, so old scans still open), `docs/vision.md`.
Needs: `one-exposure-for-all-photos` (not on the list: done or renamed) to compare them. Feeds every later stage. The colour photos
also serve item `two-brightnesses-for-what-clips` of `todo/scan-sets-up-several-projectors.md`.
Risk and fallback: the new photos are extras. If one fails it is left out and the scan stands as
today. Skip the steps and colours when the careful scan is chosen for daylight: the signal is too
small there.
Done when: the studio room with a clipped white face and two equally bright colours yields an
unclipped value for every face and separates the colours by 10 levels. On the wall: a scan folder
holds the list above and took under 3 minutes at 1 s of lag.
Size: medium. Value: 5. Sure: 4.

The plan: One more pair each way, and no blind ones.

What: Try the 4 px stripes; show the 2 px ones only to cameras that can see them; and add one pair
an axis that turns the Gray code's own finest readable pair into a four-step shift.
Why: The faults listed at the end. 8 of 46 photos (about 20 s) carried next to nothing in two
scans. A pixel in the middle of a stripe learns little from that stripe; the extra pair puts edges
in the middle.
How:
1. **Half of the shift is already there.** A Gray pair that repeats every `T` px has its edges at
   `T/4` and `3T/4`. The plain binary stripe that repeats every `T` px has them at `0` and `T/2`.
   Together they are a shift in four steps of a quarter. So four steps need **one** new pair an
   axis: for `T` = 16, Gray bit 2 plus binary bit 3; for `T` = 32, Gray bit 3 plus binary bit 4.
2. Order: wide to 16 px stripes, then 8 px, then 4 px. Keep going while at least a tenth of the
   reached pixels (`direct-light-decides`) hold 20 % of `d`.
3. `T` = 16 when a quarter of those pixels hold 20 % of `d` at 8 px stripes, else 32. On a soft
   camera both gave the same error within the runs' spread (0.40 to 0.43) [sim], and 32 saves
   another pair an axis.
4. 2 px stripes only when the camera has more than one pixel to a projector pixel.
5. Test each axis on its own: slant and blur differ (8 px stripes: 0.20 upright, 0.05 level in
   `room.scan`).

Files: `graycode.rs` (`PatternFrame`, `GrayCode::new`), `session.rs`, `session_tick.rs`,
`story.rs`, `focus.rs`.
Needs: `read-the-greys` (done) to use it. Stage one's shot list asks this stage to choose: **take this in
place of its `stripes-all-the-right-width` shifted photos**; it costs 4.
Risk and fallback: the limits are wrong: what was shown is still decoded, so the worst case is 4
photos too many or a band twice as wide.
Done when: on the bench a soft camera ends at 42 photos or fewer with less error than today's 46,
and a sharp one still shows its 4 px stripes. On the wall: `scan.toml` lists which widths were
shown and why it stopped.
Size: small. Value: 3. Sure: 5.

The faults:

- **Stripes nobody can see, always shown [real].** Share of white minus black that survives,
  median of lit pixels, upright stripes in `room.scan`: 64 px 0.47, 32 px 0.27, 16 px 0.20, 8 px
  0.20, 4 px 0.03, 2 px 0.01. `dream.scan`: 16 px 0.52, 8 px 0.12, 4 px 0.02. The decoder asks for
  0.3. A 720p camera at 3 projector px to a pixel cannot resolve 2 px stripes at all: one
  light-dark cycle is 1.3 camera px.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/graycode.rs`; `crates/lumap-session/src/scan/session.rs`, `session_tick.rs`, `story.rs`, `data.rs`, `how_long.rs`; `docs/vision.md`. `focus.rs` is `crates/lumap-vision/src/focus.rs`. The line "item `two-brightnesses-for-what-clips` of `todo/scan-sets-up-several-projectors.md`" is wrong: `two-brightnesses-for-what-clips` is a task of its own.

## UI/UX

- No new control. The person sees a scan that shows a few new pictures (grey, red, green, blue, the room with the projector dark) and takes about 25 s longer. Say so, or it looks broken: the progress line names what it is doing in plain words: "Looking at the room without the projector", "Reading colours", "Checking nothing moved". The time promised before the scan (`how_long.rs`) is the new one.
- Full red, green and blue fields and the white and black pairs are flashes on a whole wall. Keep each up at least a third of a second and never more than 3 changes a second; the room-light photo means the wall goes fully dark for a moment: say "The wall goes dark for a moment" before it.
- When time is short or the careful daylight scan is chosen, the extras are left out, and the results say which: "Colours and grey steps were skipped (daylight scan)."
- When an extra photo fails, the scan stands as today and nothing is asked.
- `scan.toml` lists which stripe widths were shown and why it stopped; the Details fold of scan-says-if-it-is-good-enough is where a person can read that.
- Old scans still open (the new files are optional): test with a scan folder saved before the change.
- Nothing here runs during a live show. Guide: `docs/rig/scan.md` (what you see on the wall during a scan, and how long), `docs/rig/scan-details.md`. CHANGELOG under Changed.

## Split when taken

The file holds two plans. (1) "One more pair each way, and no blind ones" (small, sure 5): try 4 px, show 2 px only to cameras that can see them, add the one pair an axis. (2) "A shot list that earns its photos": the room photo, grey steps, colours and the closing pair, each as optional files. Do (1) first; (2) says to take (1) in place of its 8 shifted photos.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/vision.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/alignment.md` -- alignment check and post-bump realignment behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scan-shot-list.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C26: this to-do is where the one budget line belongs (photos and seconds per pass, today 55 to 59 photos and about 2 min 20 s), counting what-the-wall-gives-back (6), proof-light-with-a-code (8), dark-parts-you-can-see (10), a-second-full-look (about 40) and the dim set of two-brightnesses-for-what-clips, against scan-at-a-steady-beat's 'under half of today's time'. It and two-brightnesses-for-what-clips each need the other in words; neither is in the other's depends (it would be a cycle): this one comes first.
