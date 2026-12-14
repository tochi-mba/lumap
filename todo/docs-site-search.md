---
id: docs-site-search
title: Real search across every docs page, with results that land on the heading
status: open
priority: 3
area: site
files: [xtask/src/main.rs, site/app.js, tests/site/app.test.mjs, site/docs.html, site/styles.css, scripts/check_site.py]
depends: [docs-site-generator]
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: the box on `site/docs.html` ("Filter guides (e.g. unity, osc, ds4, scan)") is
not a search. `wireDocsSearch` in `site/app.js` hides each of the page's nine sections whose
text lacks what was typed and shows the rest whole. Type "midi" and you are left with a
600-word section to read through, nothing marked. It does not look at the manual or the other
guides at all, because they are on GitHub. Blender and QLab have a search box in the side tree
on every page; in a product with this many features, search is how most people will use the
docs.

Changes:
1. `cargo xtask docs` also writes `site/docs/search.json`: one record per heading of every
   generated page, with the page title, the heading, its address with the anchor, the plain
   text under it (trimmed to a sensible length), and the section it belongs to. The stale
   check covers it like any generated page.
2. The client, in `site/app.js`, no library and no request to anyone but the site itself (the
   site promises no tracking): fetch the index on first focus of the box; split the query into
   words, all of which must match; match on word starts; rank a hit in a page title above a
   heading above body text; show at most about ten results under the box, each as
   "section > page > heading" with a line of text and the match marked.
3. Keys: `/` focuses the box from anywhere on a docs page, arrows move through the results,
   Enter opens the marked one, Escape clears and closes.
4. A small table of other words people type: output = projector, keystone = corner pin,
   mapping = warp, mask = cut-out, soft edge = edge blending, remote = phone remote, black
   screen, no sound, lag. Keep it in one place with a test.
5. No results: say so, and offer the glossary and the troubleshooting page.
6. The box is in the tree on every docs page and on the docs front page; `?q=` in the address
   fills it and runs it (so the app can link to a search later, see `app-help-opens-docs`).
7. Accessibility: the box and list use the combobox and listbox roles, the number of results
   is announced through an `aria-live` region (the page has `#docs-search-status` today).
8. Remove the old section filter once this works.

Constraints: CI holds `site/**` JavaScript to 100 % coverage, so tokenising, ranking, the
snippet and the key handling are pure exported functions with tests; keep the index small
(aim under about 300 KB; measure it and say the number in the PR).

Done looks like:
- A test loads the generated `search.json` and checks that "midi learn", "blend gamma",
  "phone remote", "ffmpeg", "blackout" and "scan the room" each return the right page and
  heading in the first three results.
- Opening a result lands on the heading, not the top of the page.
- `cargo xtask site` passes with coverage at 100 %.
