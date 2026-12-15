---
id: docs-site-light-reading-theme
title: Ask the owner whether the docs get a light reading theme (ink and signal turned over), then build it or drop it
status: open
priority: 3
area: site
files: [site/styles.css, site/app.js]
depends: []
added: 2026-12-14
---
From docs-site-reading-a11y-mobile. The site is dark only (color-scheme: dark). Long reading on a bright screen in daylight is easier on a light page; Photoshop's help is light and Blender's has light, dark and automatic. REX style is ink and signal and nothing else, so a light theme would be the same colours turned over (ink text on a near-white made from --text, signal kept for accents only where it still reads at 4.5 to 1), not a new palette. The owner has not been asked yet: ask first. If yes: a prefers-color-scheme default plus a switch in the docs header remembered in localStorage (exported and tested at 100 % in tests/site), the contrast pairs in tests/site/test_contrast.py extended to the light surfaces, and the print stylesheet left as it is. If no: delete this task.

Note (2026-12-15, doc-links): 2026-12-15: the keyword links of docs-links-3 and the preview box of docs-links-5 use palette variables only, so turning the palette over covers them; add both to the contrast test for the light surfaces.
