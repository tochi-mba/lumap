---
id: docs-site-page-furniture
title: Every docs page gets on-page contents, breadcrumbs, previous and next, heading links, callouts and an edit link
status: open
priority: 2
area: site
files: [xtask/src/main.rs, site/styles.css, site/app.js, tests/site/app.test.mjs, site/docs.html, scripts/check_site.py]
depends: [docs-site-generator]
added: 2026-12-14
---
From the docs review of 2026-12-14. `docs-site-generator` makes the pages; this gives each one
the things a reader uses to find their way, which every professional manual has and lumap's
has none of.

What the others have, and lumap lacks:
- A list of the page's own headings beside the text: MadMapper "Page Content", Blender "On
  this page", Resolume's in-page contents box.
- Breadcrumbs: QLab ("QLab 5 > Fundamentals > Cues").
- A link on every heading: Blender ("Link to this heading"). In `site/docs.html` none of the
  15 `h3` headings has an id, so nobody can send a link to "MIDI learn" or "Vision OSC".
- "Edit this page": Blender. "Last updated": Photoshop, QLab.
- Callouts for tips and warnings: Resolume's bold "Tip!", Photoshop's notes.
- "Related" at the foot: Resolume ("Related Articles", nine items on one page).

Changes (the generator writes the markup, `site/app.js` adds behaviour, `site/styles.css`
styles it; every new function in `app.js` is exported and tested, because CI holds site
JavaScript to 100 % line, branch and function coverage in `tests/site/app.test.mjs`):
1. "On this page": the page's `h2` and `h3` headings, in a right column from about 1200 px
   wide and folded above the text below that. The heading in view is marked as you scroll
   (an `IntersectionObserver`; the choice of which heading is current is a pure function).
2. Breadcrumbs above the title: Docs > section > page, from the nav manifest.
3. Previous and Next at the foot, in manifest order, with the page titles as the link text.
4. A link icon on every `h2` and `h3`, shown on hover and on keyboard focus, with an
   accessible name ("Link to: Edge blending").
5. "Edit this page" to the Markdown file's edit address on github.com (owner `tochi-mba`).
6. "Last updated". Decide how before building it: the date of the last commit that touched
   the file would make the stale check flap on CI's shallow checkouts and for a file that is
   changed but not yet committed, so either the page carries the date in a line of front
   matter, or the date is left out of the comparison. Whichever it is, `cargo xtask ci` must
   give the same answer on a fresh shallow clone.
7. Callouts: a block quote that begins `**Note:**`, `**Tip:**`, `**Warning:**` or
   `**Studio only:**` becomes a `.callout` of that kind (`.callout` exists in `styles.css`).
   Warning uses the live colour, the rest signal or muted: no third colour.
8. Keys: text in backticks that is a key or chord (`Ctrl+K`, `Space`, `F10`, `Alt+[`) becomes
   `<kbd>`, as `index.html` already marks them by hand.
9. "Related": a list from the page's front matter, under the text.
10. Phone layout: the tree opens from "Browse topics" (`.docs-toc-toggle` and `wireDocsToc` in
    `app.js` do this for today's page; make them work for the generated tree), tables scroll
    inside `.table-wrap` without the page scrolling sideways, code blocks scroll.
11. A "Studio only" tag the generator can put beside a heading, for controls that Starter
    mode hides.

Constraints from `scripts/check_site.py`: ids unique on a page, no inline event handlers,
new-tab links carry `rel="noopener"`, every image has alt text.

Done looks like:
- Each item above is on every generated page, reachable and usable with the keyboard alone.
- `tests/site/app.test.mjs` covers the new code at 100 %; `cargo xtask site` passes.
- A link copied from a heading opens the page scrolled to that heading.
- Screenshots of one long page at 1366 px and at 375 px in the PR.
