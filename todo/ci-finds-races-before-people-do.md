---
id: ci-finds-races-before-people-do
title: A nightly run finds the tests that fail one time in ten
status: open
priority: 2
area: ci
files: [.github/workflows/ci.yml, .config/nextest.toml]
depends: []
added: 2026-12-22
---
Two races were met by chance on 2026-12-22: the weather widget's test (about one run in three on the base, Linux) and the phone watcher's test (once, Windows). Each cost an investigation in the middle of other work, and a race in a test is often a race a person can meet.

Do: a scheduled workflow, once a night on main, runs the suite several times over on each system under different load ('cargo nextest run --stress-count' or a loop of five, with -j varied), never retries, and opens or updates ONE issue that lists each test that failed at least once with its count, its system and the panic line. It never blocks anything. Also: the CI profile of nextest gets a slow-timeout that ends a hung test with its name instead of the job's six-hour limit, and reports the 'leaky' tests on Windows by name (to-do windows-tests-leave-things-running).

Done looks like: the issue exists, was filled by a real night, and the two known races are on it or are fixed.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
