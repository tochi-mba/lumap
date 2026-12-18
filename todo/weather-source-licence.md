---
id: weather-source-licence
title: Decide where the weather comes from: the free service is not for commercial products
status: blocked
priority: 2
area: ambient
files: []
depends: []
added: 2026-12-15
---

Waits for the owner. Since 2026-12-15 lumap is free for non-commercial use only, which fits the free
service much better. Left to settle: whoever buys a commercial licence needs a weather source that
allows it (their own Open-Meteo key, or MET Norway), and Open-Meteo may still count a company's free
program as commercial: one question to them settles it. Nothing here is legal advice.

What is wrong: **The free weather service is not for commercial products. Terms read, not a legal
opinion.**
- Open-Meteo's [terms](https://open-meteo.com/en/terms) limit the free service to non-commercial
  use and list commercial products as commercial. lumap is a company's product. Settle it before
  relying on it: a paid plan, or another source. [MET
  Norway](https://docs.api.met.no/doc/TermsOfService) gives data under CC BY 4.0 with credit, but
  wants the app named in each request, caching, and counts its limit over all installs together;
  its pages did not plainly say commercial use is allowed, so ask.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
