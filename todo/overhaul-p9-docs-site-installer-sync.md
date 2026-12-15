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
