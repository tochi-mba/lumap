---
id: overhaul-p9-docs-site-installer-sync
title: Sync docs/site/README/installer with lumap 2.0 and validate snippets automatically in xtask
status: open
priority: 3
area: site
files: [README.md, docs/manual.md, docs/platforms.json, site/index.html, site/docs.html, installer/build.ps1, installer/lumap.iss, xtask/src/main.rs]
depends: [overhaul-p9-ci-perf-coverage-harness]
added: 2026-12-12
---
Eliminate codebase-vs-documentation drift permanently with automated `xtask check-docs` validation.

What & Why:
- Docs & site claim 45 Looks (actually 47), 4 Phone Remote tabs (5 tabs + Ask), 9 `SourceKind`s (20 exist), outdated defaults (`Notify` vs `Download`, `35%/20%` vs `25%`), `--features spout` instead of `spout,hands`, and omit CLI commands & v0.9-2.0 features; `docs/manual.md:569-590` has a pasted mid-sentence break; `site/docs.html:430` has an invalid `.lumap.toml` snippet failing `lumap validate`; `docs/plans/{lab-ui-parity,multi-camera}.md` still claim `"plan, not built"`; `installer/build.ps1` omits `companion.md`/`lab.md`/`audience-view.md`/`unity-starter`.

Changes:
1. Add `cargo xtask check-docs` to cross-check dynamic counts/tables (`LOOKS`, `SourceKind`, CLI commands, Remote tabs, Settings defaults) against code and validate every `.lumap.toml` snippet in `README.md`, `docs/manual.md`, and `site/docs.html` through `Project::from_toml` + `validate()`.
2. Fix `docs/manual.md:569-590` prose break, `site/docs.html:430` invalid TOML, `--features spout,hands`, default tables, archive completed plan docs, and document all 2.0 Workspaces, Vision, Multi-Cam, Companion, Widgets, Perform & Remote 2.0 features.
3. Update `installer/build.ps1` & `installer/lumap.iss` to bundle full docs & engine starter packs with accurate wizard copy.

Done looks like:
- `cargo xtask check-docs`, `cargo xtask site`, `python scripts/check_site.py`, and `installer/smoke-test.ps1` pass with zero doc/code drift.

Note (2026-12-14, claude/lumap-docs-ui-ux-review-b5edc3): The docs review of 2026-12-14 split work out of this task so it need not wait for the perf chain. Taken by docs-fix-stale-facts: the look count (LOOKS has 57 today, not 45 or 47), the phone remote's tab count, the pasted break in docs/manual.md, the invalid .lumap.toml snippet in site/docs.html. Taken by docs-reference-from-code: shortcut, OSC and command-line tables generated from the code. Taken by docs-developers-area: validating every TOML and JSON snippet. Taken by docs-manual-split-by-workspace and app-help-opens-docs: the installer bundling the full docs. What is left here: the xtask check-docs cross-checks nothing else covers (SourceKind count, settings defaults), --features spout,hands, archiving the finished plan docs, the installer wizard copy and engine starter packs.
