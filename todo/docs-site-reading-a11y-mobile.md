---
id: docs-site-reading-a11y-mobile
title: Check and fix the site for phones, keyboard, screen readers, print and long reading
status: open
priority: 3
area: site
files: [site/styles.css, site/docs.html, site/index.html, site/404.html, scripts/check_site.py, tests/site/test_check_site.py, tests/site/app.test.mjs]
depends: [docs-site-page-furniture]
added: 2026-12-14
---
From the docs review of 2026-12-14. That review looked at the site at 1366 px wide in a
desktop browser and nowhere else. Not tested: phone widths, a keyboard without a mouse, a
screen reader, print, and whether pages of long text are comfortable to read. The site was
styled as a landing page (large 900-weight headings, cards, a 263-line `site/styles.css` with
breakpoints at 1000, 920, 760 and 480 px); a manual is read for much longer and needs
checking as one.

Check each, write down what was found, and fix it:
1. Reading. Body text on docs pages: line length of 60 to 80 characters, 16 to 18 px, line
   height of at least 1.6, headings that step down clearly, links that can be told from text
   without colour alone.
2. Contrast. Muted text (`#858D83`) on ink (`#080A09`) measures 5.8 to 1, which passes AA
   for body text. Measure it on the panel and raised backgrounds too, and at the 11 px used
   in the game-mode diagram's captions; signal on ink; text on the signal-coloured button.
3. Phones (375 and 414 px wide): the tree opens and closes; no page scrolls sideways; tables
   and code scroll inside their own box; tap targets are at least 44 px; the header does not
   cover a heading reached by an anchor (scroll margin).
4. Keyboard: the skip link works on every page; the order makes sense; focus is always
   visible; the tree, the search and the copy buttons work without a mouse; Escape closes
   what it opened.
5. Screen reader: one `h1`, headings that do not skip a level, each `nav` with its own label,
   the current page marked with `aria-current`, pictures with alt text that says what they
   show, code blocks announced sensibly, live regions for "Copied" and the search count.
6. Print: a print stylesheet for docs pages (white, no header, tree or buttons, addresses of
   links shown), tried on the shortcuts page and the first-show tutorial.
7. Layout shift and weight: every image has width and height; images below the fold load
   lazily; fonts (Inter from Google Fonts today) do not block the text.
8. Theme. The site is dark only (`color-scheme: dark`). Photoshop's help is light and
   Blender's has a light, dark and automatic switch; long reading on a bright screen in
   daylight is easier on a light page. REX style is ink and signal and nothing else, so a
   light reading theme, if wanted, is those same colours turned over, not a new palette. Ask
   the owner before adding one; do not add it on your own.

Make what can be checked automatic, in `scripts/check_site.py` with tests in
`tests/site/test_check_site.py`: every `img` has width and height; every `table` sits in a
`.table-wrap`; every `nav` has an `aria-label` and no two on a page share one; heading levels
do not skip. Add a small test that computes the contrast of each pair of palette colours the
stylesheet uses for text and fails under 4.5 to 1.

Done looks like:
- A list of findings in the PR with before and after screenshots at 375, 768 and 1366 px.
- The new static checks are in the site gate with tests, and `cargo xtask site` passes.
- The whole of one docs page can be read and used with the keyboard alone and with a screen
  reader (say which reader was used).
