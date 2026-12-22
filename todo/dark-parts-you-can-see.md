---
id: dark-parts-you-can-see
title: One measurement fits the picture's dark end to this wall in this room's light
status: open
priority: 3
area: render
files: [crates/lumap-core/src/project/output.rs, crates/lumap-render/src/scene.rs, crates/lumap-render/src/software.rs, crates/lumap-render/src/shaders/post.wgsl, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: []
added: 2026-12-15
---
The plan: Dark parts you can see.

**What.** One measurement that fits the picture's dark end to this wall in this room's light.

**Why the user would notice.** Night scenes show their shapes instead of a grey slab. And lumap
says when a curtain would do more than any setting.

**How.** With the camera still, show nine greys inside the scan's outline, one photo each, then
black. Fit the curve from code to light. Find the first grey the room's light does not swallow
(over black by 3 times the camera's noise). Set the projector's `gamma` from the fit, and a new
`floor`: `v' = floor + (1 - floor)
* v`, for lit dots only. Black stays black, so the projector's rectangle does not appear. Say the
  result in words: "White is 40 times brighter than black here now. A darker room gives deeper
  black." `room_light` then moves the floor during the evening, slowly.

**Files.** New `crates/lumap-app/src/editor/lab/greys.rs`,
`crates/lumap-core/src/project/output.rs`, `crates/lumap-render/src/{scene,software}.rs`,
`post.wgsl`, `panels/steps/setup.rs`.

**Needs.** A scan. Black levels between several projectors belong to
`scan-sets-up-several-projectors`.

**Risk and fallback.** Phones change their exposure by themselves. Keep one white corner in every
photo as a yardstick and throw photos out where it moved. If too few are left, say so and change
nothing.

**Done when.** A made-up camera with room light finds the floor within one step, and GPU equals
reference.

**Size:** medium. **Value:** 3. **Sure:** 3.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

Added 2026-12-22 (to-do review).

Where it lives, checked: `gamma` is a field of the output in
`crates/lumap-core/src/project/output.rs`; `room_light` was not found by grep there, so find
where the room's brightness is kept before building on it (`crates/lumap-app/src/editor/live.rs` reads the camera for
it). `crates/lumap-app/src/editor/lab/greys.rs` does not exist yet. The Rig panel is `crates/lumap-app/src/editor/panels/steps/setup.rs`.

UI/UX: a button on the projector's card in Rig, shown only when a scan exists: "Fit the dark
parts to this room". Its hover line: "Shows nine greys and takes a photo of each. About 20
seconds. Keep the camera still." While it runs the wall shows the greys and the card a
progress line with Cancel; Esc cancels too and the old values come back. It is refused during
a show and during blackout with a reason on the disabled button ("Not during a show"). The
result is said in words on the card, as the task has it, with the numbers for the expert
(gamma and floor, both editable fields with accessible names and parameter addresses, so OSC,
MIDI, cues and undo reach them). One Ctrl+Z puts both values back. Failures, each with a next
step: "The camera changed its brightness between photos. Lock the phone's exposure, then try
again."; "The room is too bright to tell the greys apart. Close the curtain or try after
dark."; "No scan yet. Scan the room first." (button: "Scan the room"). No colour-only signal.
Not on the phone remote. Guide: `docs/rig/colour.md`; `CHANGELOG.md` line; a `tryout/` card
for the real wall.

Done looks like, added: the made-up-camera test of the task; `gpu_matches_software_oracle`
stays green with `floor` in the oracle and `post.wgsl` together; a UI test in
`crates/lumap-app/src/editor/ui_tests/setup_tests.rs` presses the button with a fake camera and sees the sentence and
one undo step; a schema test if `floor` is not an optional field with a default.

Size: medium, one change if `floor` and the measurement go together; if not, land `floor`
(core, both renderers, goldens) first and the measurement second.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-dark-parts-you-can-see.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C26: every scan stage adds photos of its own (six here or eight or nine greys) while scan-at-a-steady-beat wants the scan under half of today's time. Ask for these photos through the door of one-second-pass (at most 20 extra) or say here why not; scan-shot-list is where the one budget of photos and seconds per pass belongs.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 5: `floor` and `gamma` on an output are live-controllable values, so each needs a parameter address in lumap-core::project (get_param and apply_patch, params.rs), as hide-the-walls-own-pattern does with /output/<id>/wall_pattern.
