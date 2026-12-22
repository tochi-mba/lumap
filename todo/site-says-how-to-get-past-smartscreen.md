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

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
