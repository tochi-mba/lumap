---
id: docs-links-6-glossary-both-ways
title: Keyword links 6 of 7: where a term is used, found in the search by its other names, and a way back
status: open
priority: 2
area: site
files: [site/search.js, tests/site/search.test.mjs, xtask/src/site_docs/search.rs, xtask/src/site_docs/mod.rs, site/docs.js, site/docs.css]
depends: [docs-links-3-links-made-by-the-generator]
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What to do:
1. Each glossary entry ends with "Used on:" and the pages that mention it, made by the generator:
   the term's own page first, then in the order of `docs/nav.json`, six at most and "and N more"
   in a `<details>`. H terms only list pages that link to them by hand (window, look and piece are
   on half of all pages and the list would say nothing).
2. The search: the 11 pairs of `SYNONYMS` in `site/search.js` go into `also` in `docs/terms.json`,
   and the generator puts the terms into `site/search.json`. Typing any spelling ("keystone",
   "PS5", "soft edge", "Magic Wand") shows the term as the first result, marked "What it is", with
   its sentence, then the pages. Add spellings people type that the audit did not need for links:
   PS5 and PS4 controller (DualSense), beamer (projector), webcam (camera), seam (edge blending),
   dark (blackout), playlist (setlist), text to speech (TTS).
3. The way back: a reader who came through a term link sees "Back to <page>, <heading>" under the
   title of the page they land on. The link is remembered in `sessionStorage` by the click itself;
   gone after the next ordinary navigation. The browser's Back keeps working and returns to the
   same place: never use `replaceState`, and the link scrolls to where the term stood.
4. "None found" in the search offers the glossary (it does today: keep it).

Edge cases: opened in a new tab there is no way back (nothing in `sessionStorage`): show nothing.
A term whose page is the one you are on shows no back line. `sessionStorage` blocked: no back line,
no error.

Done when: tests in `tests/site/search.test.mjs` and `docs.test.mjs` hold each rule, the old synonym
tests pass against the new data, and the generator's test shows "Used on" for one N, W and H term.
