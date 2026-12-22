---
id: ci-trial-branches-can-ask-for-windows
title: A trial branch can ask for the Windows and macOS tests
status: open
priority: 2
area: ci
files: [.github/workflows/ci.yml, CONTRIBUTING.md]
depends: []
added: 2026-12-22
---
A push to todos/... runs lint, the site, licences and the Linux suite only. That is right for most trials, but a change that touches Windows paths, the installer's inputs, processes or the GPU cannot be proved before it lands, and on 2026-12-22 two workflow changes had to be held out of landings for that reason.

Do: the hand-started run (workflow_dispatch) takes a choice 'which systems: linux / all' and runs the Windows and macOS test jobs on the chosen branch; or a branch named todos/all/... runs all three. Publishing stays impossible from anything but main.

Done looks like: CONTRIBUTING.md says how to prove a change on all three systems before it lands, and one such run is linked in the plan.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
