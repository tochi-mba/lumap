---
id: look-mirror-ball
title: New look: Mirror ball, the tiled ball its spots come from, both turning on one clock
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs, crates/lumap-sources/src/generator/library/mirror_ball_spots.rs]
depends: []
added: 2026-12-15
---
**What is left (2026-12-22).** *Mirror ball spots* is written, on its own, in
crates/lumap-sources/src/generator/library/mirror_ball_spots.rs: the true sums, the dimming, the
turn, a slow swell with how loud the bar is (docs/plans/untested/look-mirror-ball.md says what is proved). Left:

1. The look *Mirror ball*: the tiled ball, for anything round. It turns once in the spots'
   `TURN` (72 s at speed 1) with the spots' rows and mirrors, lit from below.
2. One clock for both: the spots take their speed from the ball's source when there is one, and
   fan out from where the ball sits in the projector's picture (today: from in front of the
   middle of the surface). `GeneratorSource` does not implement `configure_project` today.
3. The spots' dial, "Spots (40 to 200)", default 110: a `dial` arm in project/generators.rs, the
   list in project/dial_tests.rs, and an arm in `render_tuned` in generator/helpers.rs, because the
   Library folder's `render` is not handed the dial. More spots in a row need a slower `TURN`
   (the comment on it says why), or more rows.
4. The spots' answer to a single beat. The second reading took out a step on each beat: where a
   place is already crossed 2.4 times a second at speed 10, a beat's rise comes on top. It needs
   a slow rise, not a step, counted together with the crossings.
   Then the colour that steps every fourth beat: `AudioPulse` carries no count of beats, so a look
   cannot know the fourth. It needs that count, or `GeneratorKind::cycle`.
5. The settings' words about the ball, below, the words an evening is searched by
   (crates/lumap-core/src/looks/occasions.rs), and everything under "Frame time".

Pitch: The lamp becomes a turning mirror ball, and its spots sweep over every wall and door.

The moment: You cannot tell it from a real one, because a real one is also just spots of light on
a wall.

How it works: Two looks that share one clock. *Mirror ball* draws the tiled ball, for anything
round. *Mirror ball spots* draws what it throws: each small mirror sends one spot, and the sums
for where it lands and how it stretches are the true ones, so spots race and grow towards the ends
of the wall. If the ball is on a surface, the spots fan out from where it sits in the projector's
picture. With music the colour steps every fourth beat and spots flare on the beat. With none they
turn slowly in warm white.

Settings: spots (40 to 200, default 110, the dial); turning speed (0.2 to 3, default 1); tint
(default warm white); Move with the music (on).

Built from: `Canvas::around`, `configure_project` to find the ball's surface, the turning of
`KineticColumn` in `illusions.rs`, the beat count.

Hard part: both looks must turn together or the trick fails, so the spots take their speed from
the ball's source when there is one. A spot must dim as it stretches, or the far end glares.

Done when: a test shows a spot leaves one side and returns after one full turn with no jump; a
side by side with a film of a real ball fools somebody.

Cost: light. A hundred and ten soft ovals.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `KineticColumn` is in generator/illusions.rs; `Canvas::around` in generator/canvas.rs; `configure_project` in crates/lumap-sources/src/lib.rs. This is two looks ("Mirror ball" and "Mirror ball spots"), so two entries in `LOOKS` and the count goes up by two. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** on something round: a ball of small mirror tiles, turning, with glints. On the walls and doors: about a hundred soft ovals of warm white that sweep sideways, racing and stretching toward the ends of the wall and dimming as they stretch.
**Starts and ends:** both fade in turning and have no end. A spot that leaves one side comes back after one full turn with no jump.
**Music and people:** with music the colour steps every fourth beat and spots flare gently on the beat. With none, slow warm white. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Mirror ball". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: for the ball, the tiled ball; for the spots, a dozen ovals on black. Two tiles, named "Mirror ball" and "Mirror ball spots". A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A turning mirror ball for anything round. Put Mirror ball spots on the walls and they turn together." The dial's label in the look's settings: "Spots (40 to 200)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: the spots without the ball still work (they fan from the middle) and the settings say "Put Mirror ball on a round thing and the spots will come from it". Two balls in one show: the spots follow the first and say which.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Moving spots across a room are close to flicker for a person they pass over: each spot is soft-edged and dim, the flare on the beat is a swell held under three a second, and turning speed is capped so one place on the wall is not crossed more than three times a second at the top speed (test this: it is the risk of this look). The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, for both tiles; a test that the spots take their speed from the ball's source; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Mirror ball".

**Split when taken:** 1. Mirror ball spots alone, with the true sums and the dimming. 2. The ball, and both turning on one clock.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-af910b1c544b29926): Written 2026-12-22, not built or run: see docs/plans/untested/look-mirror-ball.md
