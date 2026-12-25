---
id: ci-one-failure-does-not-hide-the-others
title: One failing job or test does not hide the others
status: open
priority: 1
area: ci
files: [.github/workflows/ci.yml]
depends: []
added: 2026-12-22
---
Three things hid results on 2026-12-22. (1) The macOS test job was cancelled when another job of the same matrix failed first (the matrix has the default fail-fast), so a run gave no macOS answer. (2) The coverage gate stops at the first failing test: it reported one name of 37. (3) Finding which tests failed means downloading a log of thousands of lines and stripping colour codes.

Do: 'fail-fast: false' on the test matrix. The coverage job runs with --no-fail-fast, or runs only after the test jobs passed (it cannot say anything useful about coverage when tests fail). Every test job writes the failing test names to the job summary ($GITHUB_STEP_SUMMARY) and uploads nextest's JUnit file as an artifact, so a person or an agent reads twenty lines, not a log.

Done looks like: a run with one failing test on Linux still gives a full Windows and macOS result; the summary page of a red run lists the failing names per system.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
