---
id: docs-site-screen-reader-read
title: Read one docs page from top to bottom with a screen reader
status: open
priority: 3
area: site
files: [site/docs.css, site/docs.js, scripts/check_site.py]
depends: []
added: 2026-12-15
---
The docs were checked by measuring and by keyboard in a headless browser: focus is always visible, search works without a mouse, no page scrolls sideways at 375, 768 or 1366 px. Nobody has listened to a page with a real screen reader.

Read docs/rig/controllers.html, the search with its results, and a page with a table and code (docs/reference/cli.html) in Narrator or NVDA. Check: the order, the names of the three navs, the search count being spoken, 'Copied' being spoken, the heading links not being noise, tables read with their headers.

Done looks like: what was heard is written in the change, with the reader's name, and what was wrong is fixed.

Note (2026-12-15, doc-links): 2026-12-15: also read the keyword links (docs-links-3) and their preview (docs-links-5): is the sentence read once, is Escape clear, and is a page with about eleven such links still pleasant to hear.
