---
id: crate-licences-ship-with-lumap
title: Decide whether a crate that ships no licence file may use the standard text
status: open
priority: 3
area: release
files: [xtask/src/licences.rs, xtask/src/licences_tests.rs]
depends: []
added: 2026-12-15
---
Built, and checked 2026-12-22: `cargo xtask licences` writes `THIRD-PARTY-LICENCES.txt` for the
crates linked on Windows, `installer/build.ps1` makes it and stops if that fails, the installer and the zip
carry it, `installer/smoke-test.ps1` looks for it in both and for egui, wgpu, tract and spout2 in it,
and `NOTICE.md` links to it. Nothing is left in `installer/`.

What is left is one choice, the owner's (it is about licences). The task asked that a crate with no
licence file stop the installer build with its name. As built, a crate stops it only when it has
neither a licence file nor an SPDX licence the build knows. Otherwise it gets the standard text under
a copyright line made from its Cargo authors, which is not always the line its own project writes.

On 2026-12-22 that was 18 of the 312 linked crates, from 8 projects:

- AccessKit/accesskit: accesskit, accesskit_consumer, accesskit_windows, accesskit_winit
- emilk/egui: ecolor, eframe, egui, egui-wgpu, egui-winit, egui_glow, emath, epaint
- one each: clipboard-win, nom-language (rust-bakery/nom), profiling, spirv (gfx-rs/rspirv),
  tract-extra (sonos/tract), yasna

Beside them, epaint_default_fonts carries only its fonts' licences, so its own MIT or Apache text is
not under its name.

- Keep it: say yes here, and delete this file. No code changes.
- Make it strict (what the task first asked): copy each project's own licence file, at the commit in the
  crate's `.cargo_vcs_info.json`, into a small table in xtask with where it came from; a crate with no
  file and no entry fails with its name. A test proves that, and that profiling's own copyright line is in
  the file. The cost: a new crate, or a new version that changes its licence, needs a look.

Done looks like: the choice is made, the code and its test match it, the Windows installer job is
green, and this file is deleted. No UI, and no guide page changes. The changelog line on
`THIRD-PARTY-LICENCES.txt` describes the build as it is now; change it if strict is chosen.

## Docs & ADRs to update

- `CHANGELOG.md`: the line on `THIRD-PARTY-LICENCES.txt`, only if strict is chosen.
- User guide, glossary, site and ADR: none expected.
