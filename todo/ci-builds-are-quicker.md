---
id: ci-builds-are-quicker
title: CI builds are quicker: less debug info, a faster linker, one cache
status: open
priority: 2
area: ci
files: [.github/workflows/ci.yml, Cargo.toml, .cargo/config.toml]
depends: []
added: 2026-12-22
---
Each job builds the workspace and its tests from a cache that may be cold or shared badly. Ideas to measure one at a time, keeping what helps: (1) tests built with debug info 'line-tables-only' (or none) on CI: smaller objects, faster links, a smaller cache; panics still show file and line. (2) mold (Linux) or lld (Windows, macOS) as the linker for test builds: the workspace links about forty test binaries, some over 400 MB. (3) one rust-cache key per system shared by the jobs that build the same thing (tests, default features, coverage do not), saved only from main and from the pull request's base so branches do not fill the 10 GB limit and evict each other. (4) CARGO_INCREMENTAL=0 on CI. (5) the default-features job checks and runs only what differs without the optional features (a 'cargo check' of everything plus the tests of the crates that have optional features), not all 6,300 tests again. (6) sccache only if (3) is not enough.

Done looks like: a table in the plan of minutes per job before and after, over five runs each; nothing is kept that saved under 5 %.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-30, audit): Items (1) `line-tables-only` debug info, (2) `lld` linker on Linux, and (4) `CARGO_INCREMENTAL=0` are already landed in `.github/workflows/ci.yml`. Remaining work is Windows/macOS fast linkers, cache-key tuning, and scoping the `default-features` test job.
