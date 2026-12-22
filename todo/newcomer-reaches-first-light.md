---
id: newcomer-reaches-first-light
title: Docs: the newcomer's first link, the README and the site all lead to Light up my wall
status: open
priority: 1
area: docs
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (docs against the app: every bold, italic and backticked phrase on the 105 guide pages and the README looked up in crates/), not run. Blocker for a new person: the welcome button 'New here? Follow the first show' opens window.md (crates/lumap-app/src/editor/help_topics.rs 13-14); README and site/index.html never mention Light up my wall, though docs/get-started/first-light.md is good and every label on it matches. window.md 131 says F1 or ? jumps to the matching guide page; it only toggles the shortcuts list (shortcuts.rs 342). Card help covers 9 old cards and none of this round's features; terms.json has no entry for Party now, song strip, Fit all to scan, Try your hands and four more. Only go-live lines link to troubleshooting; status-bar, scan and recorder errors do not, and the page has no entry for party, notifications, quiet hours, first light or the companion, and its go-live table misses two lines the app shows (live_checks.rs 43, 185). See site-says-how-to-get-past-smartscreen. Done: the welcome link opens first-light.md; README and site lead with it; F1 opens the page for the card under the pointer or the doc says what it does; terms and card help cover this round; every error has a 'Why?' link that lands on a troubleshooting entry (an xtask check).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
