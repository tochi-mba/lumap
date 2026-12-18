---
id: overhaul-p9-docs-site-installer-sync
title: Sync docs/site/README/installer with lumap 2.0 and validate snippets automatically in xtask
status: open
priority: 3
area: site
files: [README.md, docs/get-started/window.md, docs/platforms.json, site/index.html, site/docs.html, installer/build.ps1, installer/lumap.iss, xtask/src/main.rs]
depends: [overhaul-p9-ci-perf-coverage-harness]
added: 2026-12-12
---

What is left of the docs, site and installer sync (the rest landed in PR 46: `cargo xtask
check-docs`, the drift fixes, docs/workspaces.md, docs/vision.md, docs/widgets.md, the site, the
portfolio card, and the installer bundling every user guide and both engine starter packs).

1. The installer change is unverified: `installer/build.ps1` now copies `docs/*.md` (all but
   `changelog-archive.md`, `platforms.md`, `audience-view.md`) and `examples/unity-starter`,
   `examples/godot-starter` into the payload, and `installer/smoke-test.ps1` now also checks
   `docs\workspaces.md`, `examples\unity-starter\LumapStage.cs` and
   `examples\godot-starter\lumap_stage.gd`. Build it on Windows with Inno Setup 6
   (`installer/build.ps1 -Version x.y.z`) and run the smoke test; fix any path that is off.
2. Out-of-date pictures (regenerate on a Windows machine with DX12 through the ignored
   `render_doc_screenshots` test, never by hand): `site/images/steps/{setup,map,content,show}.png`
   and `docs/images/editor.png` / `site/images/editor.png` show the old four-step editor (Setup,
   Map, Content, Show) instead of the Rig / Design / Ambient / Interactive / Perform workspaces;
   `docs/images/welcome.png` likely predates the current welcome screen.

Done looks like: the installer installs the guides and starter packs and the smoke test passes;
the screenshots show the workspaces.

Note (2026-12-15, docs-site): The manual is split: installer/build.ps1 now copies the whole docs tree and smoke-test.ps1 looks for pages in it (item 1 names old paths). The keyboard, OSC and command line pages are written by cargo xtask reference and a lumap-app test keeps them current, so no drift check is needed for those three tables.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- already named in task; update behavior and examples to match final code.
  - `docs/platforms.json` -- already named in task; update behavior and examples to match final code.
  - `docs/workspaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/vision.md` -- already named in task; update behavior and examples to match final code.
  - `docs/widgets.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
