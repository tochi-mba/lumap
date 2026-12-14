---
id: docs-site-generator
title: Put the whole manual on the website: cargo xtask docs renders docs/*.md into many pages under site/docs
status: open
priority: 2
area: site
files: [xtask/src/main.rs, scripts/check_site.py, tests/site/test_check_site.py, site/docs.html, site/index.html, site/styles.css, site/sitemap.xml, .github/workflows/pages.yml, .github/workflows/ci.yml, CLAUDE.md, README.md, docs/manual.md]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14. This is the task the other docs-site tasks build on.

What is wrong: the user manual is not on the website.
- `site/docs.html` is one hand-written page: about 2,350 words, 11,000 px tall at 1366 px
  wide, no screenshots, and six of its nine sections are for programmers.
- The real manual (`docs/manual.md`, about 11,400 words) and eleven more guides
  (`docs/lab.md` 4,900 words, `docs/ambient.md` 4,300, `docs/companion.md` 2,400,
  `recording`, `automations`, `controllers`, `game-dev-kit`, `presence`, `room-effects`,
  `audience-view`, `platforms`) can only be read as raw Markdown on github.com; the site's
  "Editor Reference Manual" card links there.
- So the docs live in three places (the web page, the manual, the other guides) that repeat
  and contradict each other.
What the others do: Photoshop, MadMapper, QLab, Resolume and Blender all serve the manual as
many short pages on their own site under one tree that is on every page.

Design, which keeps the rule that Pages has no build step: `cargo xtask docs` renders the
Markdown to HTML that is committed under `site/docs/`, the way `cargo xtask platforms` renders
`docs/platforms.md` from `docs/platforms.json`; a check mode fails when the committed HTML is
stale. The Markdown stays the thing people edit.

Changes:
1. A nav manifest, `docs/nav.json` (same idea as `docs/platforms.json`): the ordered tree of
   sections and pages, each with a title, the source `.md`, a slug and a one-line description.
   A user guide that is not in the manifest fails the check, and so does a manifest entry
   whose file is missing. `docs/plans/` and `docs/changelog-archive.md` are left out on
   purpose (say so in the manifest).
2. The renderer, in its own file (`xtask/src/main.rs` is long already and the 1000-line rule
   applies): Markdown to HTML with a Markdown crate used by `xtask` only (run `cargo deny
   check` on the new dependency). It must: give every heading an id made from its text, stable
   and unique within the page; render tables inside `.table-wrap`; render fenced code as the
   `.code-block` markup with a `.copy-button[data-copy]` that `site/app.js` already wires;
   rewrite links between `.md` files to the generated `.html` (with anchors); rewrite links to
   source files into github.com blob links for owner `tochi-mba` (the checker refuses other
   owners); copy or point images at `site/images/`; escape everything else.
3. The page shell: the header and footer `site/docs.html` has today, plus the left tree made
   from the manifest with the current page marked (reuse `.docs-layout`, `.docs-sidebar` and
   `.docs-toc` in `site/styles.css`). Every page needs what `scripts/check_site.py` insists
   on: a `lang`, exactly one `h1`, a title that names lumap, the words REX Technologies, a meta
   description (from the manifest), https links only, no inline handlers.
4. `scripts/check_site.py` only looks at `site/*.html` (`check()` globs the top folder) and
   `_local()` assumes every page sits at the site root. Teach both about sub-folders: relative
   assets (`../styles.css`), links between folders, anchors on another page, and a sitemap
   that lists nested pages (let `xtask docs` write `site/sitemap.xml` too). Keep the 404 rule.
   Add cases to `tests/site/test_check_site.py`: a nested page with a good and a broken link,
   a missing asset, a bad anchor on another page, a page missing from the sitemap.
5. `site/docs.html` becomes the docs front page: a card per section from the manifest. Its old
   anchors are linked from the README, `site/index.html` and elsewhere (`#quickstart`,
   `#scanning`, `#ambient`, `#games`, `#controllers`, `#companion`, `#automations`,
   `#reference`, `#troubleshooting`): keep each id on the card that replaces it so no link in
   the wild breaks.
6. The first cut renders the Markdown as it is today: `manual.md` as one long page is fine.
   Splitting it is `docs-manual-split-by-workspace`; on-page contents, breadcrumbs and the
   rest are `docs-site-page-furniture`; search is `docs-site-search`.
7. Wire it in: `cargo xtask ci` runs the check mode; `.github/workflows/pages.yml` and the
   Website job in `ci.yml` run it before publishing; `site/index.html` and `README.md` link to
   the site's pages instead of github.com for the manual; `CLAUDE.md` (Layout, the `site/`
   bullet) says how it works and that the Markdown is changed, never the generated HTML.

Edge cases to handle: a heading text used twice on a page; a link to a heading that does not
exist (fail the check, name the file and line); Windows line endings (compare with `\r\n`
folded, as `platforms()` does); generating twice must give no diff; non-ASCII in the manual
(arrows and the like) must come out as valid UTF-8 HTML.

Done looks like:
- Every user guide in `docs/` is readable at
  `https://tochi-mba.github.io/lumap/docs/<slug>.html` with the tree beside it.
- `cargo xtask docs` run twice leaves the tree clean; `cargo xtask ci` fails on a stale page,
  on a guide missing from the manifest, and on a broken link between pages.
- Unit tests in `xtask` for heading ids, link rewriting, code block markup and escaping; new
  cases in `tests/site/test_check_site.py`; `python scripts/check_site.py` passes.
- No link on the site or in the README sends a reader to raw Markdown on GitHub for a user
  guide.
