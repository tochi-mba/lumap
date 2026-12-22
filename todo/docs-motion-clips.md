---
id: docs-motion-clips
title: Short silent clips for the site and docs: looks, a GO crossfade, dragging corners, made by a script
status: open
priority: 3
area: docs
files: [site/index.html, site/styles.css, scripts/check_site.py, tests/site/test_check_site.py, docs/perform/recording.md, crates/lumap-app/src/cli.rs, crates/lumap-app/src/editor/ui_tests/mod.rs]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: there is no moving picture anywhere on the site or in the docs. The looks are
animations shown as three stills each; a crossfade, a corner being dragged onto a wall and a
room scan drawing itself in are all motion, and they are the best argument lumap has.
What the others do: MadMapper's site sends people to its YouTube tutorials and release
walkthroughs and opens its docs with a video of users' projects; Photoshop's help pages carry
short clips beside the steps.

Changes:
1. A script (under `scripts/`, or an `xtask` command) that makes every clip from scratch, so
   they can be redone after a visual change the way the screenshots are:
   - From `lumap render` frame sequences joined by ffmpeg: a montage of looks; a GO crossfade
     between two cues of the demo; a corner pin being pulled into place (the corners driven
     through their parameter addresses frame by frame); two projectors' overlap with and
     without the blend.
   - From the egui_kittest harness, frame by frame: dragging a corner in the editor, storing
     a cue, pressing GO.
2. Format: 3 to 8 seconds, silent, looping; WebM with an MP4 fallback and a poster frame;
   `muted`, `loop`, `playsinline`, loaded lazily; not played under
   `prefers-reduced-motion` (the poster shows instead; `site/styles.css` already honours that
   setting for transitions). Each under about 1.5 MB and under about 8 MB in total; say the
   sizes in the PR.
3. Every clip has a text alternative beside it that says what happens in it.
4. `scripts/check_site.py`: a `video` must have a poster, sources that exist, and the text
   alternative; tests in `tests/site/test_check_site.py`.
5. Where they go: the landing page's hero and looks section, each workspace's overview page,
   parts 3 and 5 of the first-show tutorial, the looks gallery.
6. Clips of the real wall (the scan reveal, a room in Ambient, a show seen through the
   camera) need the rig, and the owner has asked that shows are not recorded unless they ask.
   Ask before filming anything on the wall; do everything above without it. `docs/recording.md`
   describes how a take is made if they say yes.

Done looks like:
- One command remakes every clip, and running it twice gives the same files or files of the
  same size within a small margin (say which).
- The clips are on the pages named, each with a poster and a text alternative.
- `cargo xtask site` passes with the new checks.

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/recording.md` -- show recording, camera lag sync, and takes.
  - `docs/recording.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D2 decided and agrees with this to-do: nothing is recorded unless a person asks, from this computer or the owner's phone link.
