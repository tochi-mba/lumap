---
id: look-hand-in-the-door
title: New look: Hand in the door, the door goes soft and something presses out
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/generator/library/hand_in_the_door.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The door goes soft like stretched cloth, and a hand presses out from the other side.

The moment: The fingertips show first, five small dents, then the whole palm, then it draws back
and the door is a door.

**Written, not proved: the look itself, with one hand** (a right or a left, leaning a little, in
another place each half minute). See docs/plans/untested/look-hand-in-the-door.md for what to run
and look at. The whole wall that answers a hand is its own task now: soft-wall.

**Left here, once the one hand has been looked at on a real door** (a bad hand looks like a glove):

1. *Who is there*: the look's one dial, "Who is there (hand, two hands, cat's paws)", default hand.
   Two hands press together, side by side. Cat's paws knead: two round paws, one after the other,
   slowly; it is the gentle choice for a child or a guest who does not expect a hand, and the
   blurb then says so. The dial goes in `GeneratorKind::dial` (whole, 0 to 2) and
   `library::render_dialled`. A dial moved in the middle of a press must not cut the picture:
   name the look in `GeneratorKind::dial_sets_its_length`, or let the new hand wait for the
   next press.
2. Two more poses of the hand (the fingers together, a fist), so that the presses differ.
3. The tile's picture is the look at the program's own clock, so for four fifths of the time it is
   a flat, even door (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs).
   A look may need to name the moment its tile shows: the palm half out reads at 96 px.
4. *Move with the music* only presses a little deeper with the slow body of the sound. Landing on
   the beat is the switch "Keep the song's beat", which this look has because it has a round of 64
   beats: decide on the wall whether two switches are clear enough.

Safety: every one of these keeps the look's own tests green: no place brightens more than three
times a second at any speed, nothing passes two thirds of full light, every press is eased. Cat's
paws come more often than a hand: count their rises.

Done when: the dial's three ends each have a test (fingertips before the palm; two hands apart;
one paw down while the other is up); the UI test finds the dial by its label; renders at door,
shelf and square shapes were looked at; a minute on a surface leaves no `frame.slow` line in the
log that names it, and its first frame (the cloth is worked out then) was measured by itself.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-hand-in-the-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a17ff1b4d0ea03327): Written 2026-12-22, not built or run: see docs/plans/untested/look-hand-in-the-door.md
