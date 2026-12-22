---
id: site-says-how-to-get-past-smartscreen
title: Site: how to get past the Windows warning, and the first button's real name
status: open
priority: 1
area: site
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The only blocker for a new person, before lumap ever opens: site/index.html 171 says 'Windows may ask whether you trust it', but SmartScreen shows only 'Don't run'; 'More info' then 'Run anyway' is written nowhere in site/ or docs/. Line 169 says 'press Start from the demo' while the app's bright button is 'Light up my wall'. Done: both lines are right with a picture of the SmartScreen box, the get-started page says the same, and check_site.py fails if the site names a button the app does not have. Signing the installer is the real cure: add it as its own task if the owner wants to pay for a certificate.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## State on 2026-12-22

When this list was reviewed, the working tree (not yet on main) already had both lines changed: `site/index.html` says "Open lumap and press Light up my wall" and tells of the blue box "Windows protected your PC", "More info", then "Run anyway"; `docs/get-started/first-light.md` says the same. Check `origin/main` before starting. What may be left: the picture of the box, and the check in `scripts/check_site.py`.

## Where it lives (checked by grep)

- The page: `site/index.html`, the list `install-steps` and the paragraph `install-note`. The site is static, in the REX ink and signal style.
- The app's first button: `START` = "Light up my wall" in `crates/lumap-app/src/editor/panels/first_light/words.rs`.
- The site's gate: `scripts/check_site.py`, tested by `tests/site/`; `cargo xtask site` runs it with the page script's tests. The guide page is Markdown under `docs/get-started/`; its HTML in `site/docs/` is made by `cargo xtask docs` and committed with it.

## Done looks like

- Both lines right on main, and the get-started page says the same in the same words.
- A picture of the SmartScreen box with "More info" marked, then one with "Run anyway" marked, drawn or photographed by us (not copied from Microsoft's site), with alt text that says what to click. Stored under `site/` with the other images; small enough for a phone.
- `check_site.py` fails when the site names an app button the app does not have: it reads the button words from one list (for a start `first_light/words.rs`) and looks for quoted or bold button names in `site/index.html`. A test in `tests/site/` proves it fails on "press Start from the demo" if that button is gone, and passes on today's words.

## UI/UX

The reader is somebody who has just downloaded a file and met a warning with one button that says no. The words must be the ones on their screen, in order, as steps: 1. A blue box says "Windows protected your PC". 2. Click the small words "More info". 3. A new button appears: click "Run anyway". Say why once and honestly: the installer is not signed, and where it comes from. No "simply", no jargon ("SmartScreen" may appear once in brackets for those who search for it). The pictures are not the only way to follow it: the text stands alone, and the alt text repeats it. Check the paragraph on a phone's width. CHANGELOG: not needed for the site; the guide page is.

Signing the installer needs the owner's yes and money: its own task, as the text says.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: owner's standing rule 2026-12-22: nothing may cost money, so there is no paid code-signing certificate; this page explaining 'More info, Run anyway' is the answer. Its dead-button check belongs to docs-dead-labels-and-the-list-that-excuses-them (audit U5): cite it, do not build a second check.

Note (2026-12-22, worktree-agent-aca9693fbc00491bf): Written 2026-12-22, not built or run: see docs/plans/untested/site-says-how-to-get-past-smartscreen.md

Note (2026-12-22, worktree-agent-aca9693fbc00491bf): Left: the two pictures of the box (they need a real Windows screen), and trying the steps and the Get-FileHash line on Windows. The dead-button check stays with docs-dead-labels-and-the-list-that-excuses-them, which has to name site/index.html too.
