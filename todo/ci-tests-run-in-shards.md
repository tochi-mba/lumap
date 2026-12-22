---
id: ci-tests-run-in-shards
title: The test suite runs in shards from one build
status: open
priority: 2
area: ci
files: [.github/workflows/ci.yml, .config/nextest.toml]
depends: []
added: 2026-12-22
---
The test step alone is 10 to 16 minutes on each system (6,300 tests), after a build of about the same length, and four jobs each build and run all of it (Linux, Windows, macOS, default features), plus coverage.

Do: build once per system with 'cargo nextest archive', upload the archive, and run it in N shard jobs with 'cargo nextest run --archive-file ... --partition hash:k/N' (start with 3 on Windows and 2 on Linux and macOS; measure). Each shard uploads its JUnit file; one last small job per system joins them, fails if any shard failed, and is what the 'required' job waits for, so branch protection needs no change. The shards need the same environment the tests need today (lavapipe, ffmpeg, the hand models, LUMAP_PICTURES).

Think about: golden diffs and the pictures artifact come from several shards (name them by shard); the coverage job cannot use an archive built without instrumentation; a test that depends on another test's leftovers will show up as a failure in one shard only: that is a find, not a reason to stop.

Done looks like: time from push to a full result on the slowest system is under 15 minutes on a warm cache, measured over five runs before and after; no test is run twice or not at all (the joined JUnit files hold exactly the list 'cargo nextest list' gives).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
