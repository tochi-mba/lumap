---
id: docs-links-5-preview-on-hover-focus-and-tap
title: Keyword links 5 of 7: pointing at a term shows its sentence, on a phone the first tap does
status: open
priority: 2
area: site
files: [site/docs.js, site/docs.css, site/search.js, tests/site/docs.test.mjs, xtask/src/site_docs/shell.rs, xtask/src/site_docs/mod.rs]
depends: [docs-links-3-links-made-by-the-generator]
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.

What is wrong: leaving the page to learn one word costs the reader their place. Wikipedia shows the
first sentence where you are.

What to do:
1. `cargo xtask docs` writes `site/terms.json` (address -> name and sentence) from
   `docs/terms.json`. `site/docs.js` fetches it once, at the first hover, focus or tap on a term,
   the way the search fetches its index.
2. Mouse: after 300 ms over a term a small box shows the name, the sentence and "Click to read
   more". It stays while the pointer is on it or on the word, and goes 200 ms after. Keyboard: the
   same on focus, at once. `role="tooltip"`, the word gets `aria-describedby`, nothing in the box
   can be focused, `Escape` closes it and keeps the focus on the word. It opens below the word, or
   above when there is no room, and never leaves the window.
3. Touch (`pointerType` touch): the first tap opens a sheet at the bottom of the screen with the
   name, the sentence, **Read more** (the link) and **Close**; focus goes into it and back to the
   word. `Escape`, **Close** and a tap outside close it. Buttons 44 px high at least.
4. Without script, or when the file does not load, the term is an ordinary link: click goes there.
   Never swallow a click that could not show anything. `Ctrl`+click and middle click always open
   the page.
5. No motion with `prefers-reduced-motion`. Colours from the palette only. Not on paper.
6. A hand-made link to a glossary entry gets the same box.

Done when: the new exported functions are tested in `tests/site/docs.test.mjs` at 100 % like the
rest (hover, focus, Escape, touch, a failed fetch, second hover without a second fetch, box at each
edge), contrast of the box is in `tests/site/test_contrast.py`, and one reading with a screen
reader is added to docs-site-screen-reader-read.
