---
id: crate-licences-ship-with-lumap
title: The installer carries the copyright lines of every crate that is built into lumap
status: open
priority: 2
area: release
files: [installer/build.ps1, installer/lumap.iss, deny.toml, NOTICE.md, xtask/src/licences.rs, installer/smoke-test.ps1]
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

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

State on 2026-12-22 (checked by grep): this is built. `xtask/src/licences.rs` and
`licences_tests.rs` exist; `installer/build.ps1` (lines 73 to 75) makes
`THIRD-PARTY-LICENCES.txt` and fails if that fails; `installer/smoke-test.ps1` looks for
it in the installed folder and in the zip and checks the crates it must name.

One thing is left, and it is the owner's to decide (see the note below): a crate that has
no licence file of its own but an accepted SPDX field passes, and gets the standard text
with a copyright line made from its Cargo authors. The task says such a crate should fail
the installer job.
- Keep it as built: change "A crate without a licence text stops the build" above to what
  the code does, and close the task.
- Or make it strict: such a crate fails with its name, and each one found today gets its
  licence text added by hand in a small table in xtask, with where it was copied from.

Done looks like: the choice is written here, the code and its test match it, the Windows
installer job is green, and the file is deleted.

No UI: nothing in the app changes. A person meets it as `THIRD-PARTY-LICENCES.txt` beside
`NOTICE.md` in the installed folder. The Docs list below names `docs/get-started/
window.md`: that is a mistake, nothing there changes; `docs/get-started/files.md` may say
where the licence files are.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-20, claude/lumap-todos-1f7576): lumap-todos: built, tested and in the changelog. One thing for the owner to decide before closing: a crate with no licence file but an accepted SPDX field passes and gets the standard text with a copyright line made from its Cargo authors (xtask/src/licences.rs:462-509), where the task says such a crate fails the installer job.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 4: lints-and-splits-mean-something says this looks built: check it against its done-list and close it.
