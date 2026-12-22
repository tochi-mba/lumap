---
id: hide-the-walls-own-pattern
title: A slider that takes the wall's own paint, grain and bricks out of the picture
status: open
priority: 2
area: render
files: [crates/lumap-render/src/shaders/post.wgsl, crates/lumap-core/src/project/output.rs, crates/lumap-core/src/project/params.rs, crates/lumap-render/src/scene.rs, crates/lumap-render/src/software.rs, crates/lumap-render/src/gpu.rs, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: [what-the-wall-gives-back]
added: 2026-12-15
---
The plan: The wall's own colour taken out.

**What.** A slider, **Hide the wall's pattern**, that evens out paint, wood grain, posters and
bricks under the picture.

**Why the user would notice.** Faces and skies look clean on a wall that is not white.

**How.** From the scan, in projector pixels: light = photo minus black, in linear light
(`scan.photo`, `scan.black`, `scan.map`). Divide by its own smooth upper envelope (a 32 x 18 grid
of the 90th percentile, blurred). That takes out lens falloff and the phone's colour guess and
leaves the sharp pattern. Gain = (target / reflectance) ^ strength, at most 1, where target is the
20th percentile: light paint is dimmed a little to meet the dark. Strength 0 to 0.8, start at 0.5.
Blur the gain by 2 pixels, for the scan's own error. Fade it to 1 where the map has no reading,
the photo is clipped or the focus is poor. Keep it as a small PNG beside the scan. Apply it in
linear light after brightness and before the edge blend, in `Post::apply` and `post.wgsl`
together. Then prove it: show flat grey without and with, photograph both, compare the unevenness
inside the outline. Keep it only if that falls by a quarter; else say "This wall is even enough
already". When the drift check says the projector moved, switch it off and offer **Re-align**.

**Files.** New `crates/lumap-vision/src/reflectance.rs`,
`crates/lumap-core/src/project/{output,params}.rs` (`/output/<id>/wall_pattern`),
`crates/lumap-render/src/{scene,software,gpu}.rs`, `shaders/post.wgsl`, `panels/steps/setup.rs`.

**Needs.** A scan. The wall simulator (`wall_sim.rs:92`) already estimates the paint: let both use
this.

**Risk and fallback.** It costs light, and the slider says so. A picture one pixel off shows
ghosts at hard edges; the blur hides most. Off by default.

**Done when.** A test puts a made-up brick wall into a made-up camera picture and finds the
unevenness halved at strength 0.8, with GPU equal to reference. Visible: the two photos side by
side in the panel.

**Size:** medium. **Value:** 4. **Sure:** 3.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** the projector's settings are in crates/lumap-app/src/editor/panels/steps/setup.rs (Brightness at line 503, `Mix in linear light` at 559); `reflectance.rs` does not exist; `wall_sim.rs` is crates/lumap-render/src/wall_sim.rs. It waits for todo/what-the-wall-gives-back.md.

**UI/UX:**
- Where: the projector's settings (`projector_inspector` in panels/steps/setup.rs, shown when a projector is chosen), beside Brightness: a slider "Hide the wall's pattern", 0 to 80 %, off (0) in a new show. Hint: "Evens out paint, wood grain and bricks under the picture. It costs some light."
- No scan: the slider is greyed and says "Scan the room first".
- The first time it is raised, lumap asks to check it: "lumap will show plain grey twice and take two photos, about 5 seconds." **Check it** / **Not now**. After: the two photos side by side with "Unevenness down by 40 %" and **Keep** / **Turn it off**. Under a quarter better: "This wall is even enough already" and the slider goes back to 0.
- The check draws on the wall, so it is refused in a live show ("Not during a show").
- When the drift check says the projector moved: the pattern is switched off, and a notice says "The projector moved, so the wall's pattern no longer fits" with **Re-align**.
- Experts: `/output/<id>/wall_pattern` (OSC, MIDI, cues), a number beside the slider; one undo step per drag.
- The slider has a spoken name; the result is a number and words, not two pictures alone.
- Phone remote: nothing.

**Safety:** it only dims (gain at most 1), so it adds no flash and no white.

**Frame time:** one more texture read in the post pass. Measure the projector pass with and without on the laptop's card and put both in the pull request; 8 ms a frame holds.

**Done looks like, besides the test above:** `gpu_matches_software_oracle` green with a golden case that has the pattern on; a UI test finds the slider by its label, greyed with its reason when there is no scan, and the address in the parameter menu; docs/rig/colour.md gets a part; CHANGELOG.md has a line. A reviewer who did not write it (rendering).

**Split when taken:**
1. `reflectance.rs`: the gain picture from a scan, with the made-up brick wall test (pure).
2. The parameter, the oracle and the shader together, with a golden.
3. The slider, the check with two photos, and the drift rule.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-hide-the-walls-own-pattern.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: linear light by default stays 'later' (linear-light-by-default), so this slider works with the 'Mix in linear light' switch as it is today.
