---
id: docs-requirements-measured
title: Measure lumap on a real machine for one projector and for two with a camera, and put the numbers in docs/requirements.md
status: open
priority: 3
area: docs
files: [docs/reference/requirements.md]
depends: []
added: 2026-12-14
---

docs/requirements.md says nothing has been measured yet. On the rig, run a show on one projector, then two projectors with the camera open, and note the machine (CPU, GPU, RAM, Windows version) and the frame rate the status bar shows, with and without a heavy look and a 1080p video. Write the machine and the numbers in the 'How fast a computer it needs' section; state only what was measured.

Added 2026-12-22 (to-do review).

Where it lives: the page in the guide is `docs/reference/requirements.md` (section "How fast a
computer it needs"); `docs/requirements.md` has the same heading and is the old copy, so
check `docs/nav.json` for which one the site uses and change that one. The frame rate comes
from `crates/lumap-session/src/pace.rs` (p50, p95 and p99 in ms): write those, not only the
status bar's number.

This needs the real rig and a person at it: an agent cannot do it from a container. Until
then it is a `tryout/` card; do not write numbers nobody measured.

UI/UX: the reader wants one answer, "will my computer do". Give a small table: the machine,
one projector, two projectors with a camera, each with a plain look, a heavy look and a
1080p film, and one sentence above it in plain words ("A laptop from the last five years with
its own graphics chip runs one projector smoothly"), only if the numbers bear it out.

Done looks like: the table is on the page with the date and the lumap version, `cargo xtask
docs` was rerun, `check-site-docs` passes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/requirements.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
