---
id: docs-dead-labels-and-the-list-that-excuses-them
title: Docs: the last dead labels in the README's start, a page for the unreleased version, and CONTRIBUTING true to CI
status: open
priority: 2
area: docs
files: [README.md, xtask/src/docs.rs, docs/reference/whats-new/0-16.md, docs/nav.json, CONTRIBUTING.md]
depends: []
added: 2026-12-22
---
The first two parts are written (2026-12-22): `cargo xtask check-docs` refuses an entry of
`docs/ordinary-names.txt` that no string of the app has, reads names that run over the end of a
line, leaves tests out of what counts as the app, and reads the README like a guide page. The stale
entries are gone and the dead labels put right. See
`docs/plans/untested/docs-dead-labels-and-the-list-that-excuses-them.md` for what is not run yet.

What is left:

1. README.md, "Two-minute start", still names four things the app calls something else, because
   another change was in that passage. "One projector per display" is *Use every display* in Rig
   (`crates/lumap-app/src/editor/panels/steps/setup.rs`); "Bezier mesh" is
   *Bend into a curve* in the surface's menu (`BEND` in `crates/lumap-app/src/editor/canvas_menu.rs`);
   "Patterns & Solids" is the filters *Light* and *Set up*
   (`panels/steps/content_features.rs`, `filters`); "Store this look" is *Keep this look as a new
   cue* (`panels/steps/storyboard.rs`). Then delete `README_UNREAD` and `without_section` from
   `xtask/src/docs.rs`, with their test, so that the whole README is checked.
2. What's new: First light is on the page of the released 0.16
   (`docs/reference/whats-new/0-16.md`, the first section). Move it to a page for the unreleased
   version, made from what is under Unreleased in `CHANGELOG.md`, with its entry in
   `docs/nav.json`.
3. CONTRIBUTING.md and CLAUDE.md agreeing with `xtask/src/coverage.rs` (they say a 95 % floor for
   core), the CI jobs (macOS is left out) and the `xtask ci` steps; CONTRIBUTING says "No unsafe
   outside a future native Spout module"; the README lists six crates of seven and calls Spout
   "vendored". Wait for `coverage-counts-production-code`, which may change the number.
4. `docs/terms.json` still has "Show playlist" as another name of the setlist; the card is
   *Setlist*. Names on the site's hand-written pages are not looked up by the check.

Pictures for the guides are `docs-screenshots` and the `docs-rewrite-*` tasks.

Done looks like: `cargo xtask check-docs` and `cargo xtask check-site-docs` pass with the whole
README read, and the change says for each label where in `crates/` it stands.

## Docs & ADRs to update

- `README.md`, a new `docs/reference/whats-new/` page with its entry in `docs/nav.json`,
  `CONTRIBUTING.md`, `docs/terms.json`, and `site/` made again with `cargo xtask docs`.
- No ADR.


Note (2026-12-22, worktree-agent-ad811ffca1af24341): Written 2026-12-22, not built or run: see docs/plans/untested/docs-dead-labels-and-the-list-that-excuses-them.md

Note (2026-12-22, prove): The first two parts are proved: tests and both docs gates pass. Also left, from the second reading: stale_counts in xtask/src/docs.rs reads a line at a time, so a number at the end of a line with looks on the next is not seen; and an indented test-only function is still read as the app.

Note (2026-12-22, worktree-agent-a7ffeec5cac1d14b8): Part 2 above (part 3 of the earlier text) also holds what lints-and-splits-mean-something said of the 0.16 page (its unreleased work reads as released). Since todo/README.md rule 8 there is no page for an unreleased version: that work goes under a 0.16.1 heading in docs/reference/whats-new/0-16.md.
