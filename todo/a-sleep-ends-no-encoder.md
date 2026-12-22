---
id: a-sleep-ends-no-encoder
title: A computer that slept ends no healthy recording by force
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/alive.rs]
depends: [a-long-film-is-not-a-dead-disk]
added: 2026-12-22
---
Found in the second reading of a-long-film-is-not-a-dead-disk, 2026-12-22, read from the code.

Vital::look ends an encoder by force once 15 s have passed since the stop and since the encoder was started, by the clock. If the computer sleeps between the stop and the end of the film (up to ten seconds after it) on a system whose clock runs on through a sleep, the first frame after waking may end a healthy encoder before its writer has woken: the film loses its last moments and its music, and a disk is blamed. Giving up a writer already counts only time in which the recorder looked (quiet, at most a second a look); ending an encoder should count the same way. The hung-disk tests in tests.rs and finish_tests.rs jump 15 s in one poll and would have to look once a second instead.

UI/UX: nothing new to see.

Done looks like: a test in which the clock jumps eight hours between two polls just after the stop ends no encoder, and one in which 15 s are looked through still does.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
