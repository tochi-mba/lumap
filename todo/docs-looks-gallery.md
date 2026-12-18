---
id: docs-looks-gallery
title: A gallery page with every built-in look, its picture and where it works best
status: open
priority: 3
area: docs
files: [crates/lumap-core/src/looks.rs, crates/lumap-sources/src/generator/looks.rs, README.md, site/index.html, site/docs.html]
depends: [docs-refresh-look-previews]
added: 2026-12-14
---

From the docs review of 2026-12-14.

What is wrong: lumap ships 57 looks (`LOOKS` in `crates/lumap-core/src/looks.rs`) and nowhere
shows them all. `site/index.html` and the README show the same 14 pictures and name about 35
more in running prose ("Astrolabe vault, Kyoto rain window, Cathedral corridor, ..."); the
heading above the site's 14 says "Forty-five". The looks are the first thing a newcomer
tries (the welcome screen offers "Try a look"), so this is the page that sells the product to
someone with no media of their own.

Changes:
1. A generated page, `docs/reference/looks.md` (or straight to HTML from the generator), with
   one entry per item of `LOOKS`: the name, its group, the one-line blurb the struct already
   carries ("One line on where it works best"), its preview strip of three moments, and tags
   read from the code where they exist: moves with the music, wants a dark room, needs a
   scan, soft-focus safe (the show maker already knows which looks blur away on a surface out
   of focus). The exact name to give `lumap new --look` is shown so it can be copied.
2. Previews for all 57. `render_look_previews`
   (`crates/lumap-sources/src/generator/looks.rs`, an ignored test) already writes one per
   look; `docs-refresh-look-previews` redraws the 14 the README uses after the true-black
   rework, which is why this task waits for it. Commit the rest. Keep the page light: lazy
   loading, width and height on every image, and say the total weight in the PR.
3. Filter by group on the page (plain links to anchors are enough; anything scripted is held
   to 100 % coverage in `tests/site/app.test.mjs`).
4. `site/index.html` `#looks`: keep the eight best and add "See all 57 looks". The count in
   that sentence and in the README is written by the generator or checked against
   `LOOKS.len()`, never typed.
5. The strobe carries its seizure warning as a Warning callout (the same words as the
   inspector).

Done looks like:
- The page lists exactly `LOOKS.len()` looks, and a test fails when a look has no preview or
  a preview has no look.
- Adding a look to `LOOKS` without refreshing the page fails the docs check.
- No hand-typed look count is left in `site/` or `README.md`.

Note (2026-12-15, doc-links): 2026-12-15: ten looks are named on no docs page: Neon outline, Scanner, Breathing bricks, Night windows, Tetris, Wire cube, Rain on glass, Northern lights, Laser lissajous, Anniversary. The gallery gives each look a heading, and the looks' entries in docs/terms.json (docs-links-2-one-term-list) then go to that heading instead of design/looks.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-docs-looks-gallery.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
