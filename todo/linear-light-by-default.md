---
id: linear-light-by-default
title: Decide whether new shows mix in linear light, after seeing it on the wall
status: later
priority: 3
area: render
files: [crates/lumap-core/src/project/output.rs, crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-15
---
Split from overhaul-p8-linear-gpu-render-graph. Mixing in linear light (Rgba16Float composite) is done and tested against the software renderer, as a switch on each projector that is off: it makes a surface at opacity 0.3 come out at 58 percent of full code instead of 30, so switching it on for everybody would change every show already tuned on a wall. What is left needs a person at the wall: compare crossfades, soft masks and the ambient pieces with the switch on and off, measure the frame time on the integrated Intel card with it on (the composite takes twice the memory bandwidth), and then decide whether new shows start with it. If so, only new ones: opened shows keep what they were made with.

Note (2026-12-15, angry-hermann): Seen in drawn pictures: over black a soft mask's edge is harder with the switch on (the fade reaches half its brightness sooner), over white it is softer. If that shows on the wall, fade the mask by what the eye sees and mix the rest in linear light.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Status is `later` on purpose:** it needs a person at the wall with the projector and the laptop with the integrated Intel card. Nothing here can be decided in the container.

**Where it lives:** the switch is `Mix in linear light` in the projector's settings (crates/lumap-app/src/editor/panels/steps/setup.rs line 559), address `/output/<id>/linear_light`, field `linear_light` in crates/lumap-core/src/project/output.rs (off by default, line 52). The oracle is crates/lumap-render/src/software.rs.

**What the person at the wall does, in order:**
1. With the switch off and on, look at: a crossfade between two cues, a soft mask over black and over white, and three ambient pieces. Take a photo of each pair.
2. Read the frame time from the heartbeat (docs/developers/logs.md) with it off and on, at the show's real size.
3. Write the photos' verdict and the two numbers here as a dated note.
4. The owner decides: new shows start with it on, or it stays off.

**UI/UX if the answer is yes:**
- Only new shows start with it on. A show that is opened keeps what it was made with; nothing on anybody's wall changes after an update.
- The switch's hint says in plain words what it does and what it costs: today's hint starts "Layers add up as light does: crossfades do not dip and colours stay clean." Keep it, and add "Costs a little speed on small graphics cards."
- When a frame is slow with it on, the notice that already tells of slow frames may suggest turning it off; do not add a second notice.
- The note below about soft masks (harder over black) is decided at the wall too: if it shows, masks fade by what the eye sees.

**Done looks like:** the dated note with photos and numbers; the decision written here; if yes, a test that a new project has `linear_light` true and a literal old file opens with it false; docs/rig/colour.md or the page that describes the switch; CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-linear-light-by-default.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: linear light by default stays 'later'.
