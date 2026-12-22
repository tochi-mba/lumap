---
id: ci-driver-install-is-cached
title: CI does not wait half an hour for a graphics driver
status: open
priority: 1
area: ci
files: [.github/workflows/ci.yml]
depends: []
added: 2026-12-22
---
On 2026-12-22 the step 'Install a software Vulkan driver (lavapipe)' took 21 minutes on one run and 28 on another (it is seconds on a good day): apt-get against a slow mirror. Every Linux job that tests pays it (tests, default features, coverage).

Do: install the driver from a cache. Either cache the downloaded .deb files keyed by the runner image and the package list (restore, then dpkg -i; on a miss download and save), or move the Linux test jobs into a container image that already holds mesa-vulkan-drivers, ffmpeg and libasound2-dev. Give the step a time limit of five minutes and one retry on another mirror, so a slow mirror fails fast instead of holding a run.

Done looks like: the step is under a minute on a cache hit, shown by three runs; a miss still works; the pinned package list is in one place.

Workflow changes land alone, after the pull request is green: a todos/ branch cannot prove the pull request's jobs.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
