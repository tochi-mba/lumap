---
id: crate-licences-ship-with-lumap
title: The installer carries the copyright lines of every crate that is built into lumap
status: open
priority: 2
area: release
files: [installer/build.ps1, installer/lumap.iss, deny.toml, NOTICE.md]
depends: []
added: 2026-12-15
---

MIT, BSD, ISC and Apache all ask that their copyright line and text go with a built program. lumap's
installer and zip carry its own licence, ffmpeg's, the hand models' and the typeface's, but not those
of the several hundred crates in Cargo.lock.

Do: make one THIRD-PARTY-LICENCES.txt while the installer is built, from the crates really linked on
Windows (cargo-about with a template, pinned like the other tools; or our own walk over `cargo metadata`
in xtask that reads each crate's licence file). Ship it beside NOTICE.md and link to it there. A crate
without a licence text stops the build with its name.

Done when: the file is in the installed folder and the zip (smoke-test.ps1 looks for it), it names egui,
wgpu, tract and spout2, and adding a crate with no licence file fails the installer job.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
