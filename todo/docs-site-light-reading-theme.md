---
id: docs-site-light-reading-theme
title: Ask the owner whether the docs get a light reading theme (ink and signal turned over), then build it or drop it
status: later
priority: 3
area: site
files: [site/styles.css, site/app.js]
depends: []
added: 2026-12-14
---
From docs-site-reading-a11y-mobile. The site is dark only (color-scheme: dark). Long reading on a bright screen in daylight is easier on a light page; Photoshop's help is light and Blender's has light, dark and automatic. REX style is ink and signal and nothing else, so a light theme would be the same colours turned over (ink text on a near-white made from --text, signal kept for accents only where it still reads at 4.5 to 1), not a new palette. The owner has not been asked yet: ask first. If yes: a prefers-color-scheme default plus a switch in the docs header remembered in localStorage (exported and tested at 100 % in tests/site), the contrast pairs in tests/site/test_contrast.py extended to the light surfaces, and the print stylesheet left as it is. If no: delete this task.

Note (2026-12-15, doc-links): 2026-12-15: the keyword links of docs-links-3 and the preview box of docs-links-5 use palette variables only, so turning the palette over covers them; add both to the contrast test for the light surfaces.

Added 2026-12-22 (to-do review).

This waits for the owner's yes or no; it is in the review list for their decision.

UI/UX if yes: the switch sits in the docs header beside the search, a button with the words
"Light" / "Dark" / "Auto" (not an icon alone), reachable by Tab, with `aria-pressed` and a
visible focus ring; "Auto" follows the computer and is the default. The choice is remembered
on this device only. No flash of the wrong theme when a page opens (set it before first
paint). Pictures of the dark app stay as they are on a light page with a thin border. Print
stays as it is.

Done looks like, added: `tests/site/` covers the switch at 100 %, `tests/site/test_contrast.py`
has every light pair at 4.5 to 1, `cargo xtask site` passes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D14 decided: a light docs theme stays 'later'; parked.
