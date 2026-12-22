---
id: cli-speaks-on-windows
title: CLI: it prints in a Windows terminal, films and references get their second and line, and a build page
status: open
priority: 2
area: app
files: [crates/lumap-app/src/main.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/src/cli_faults.rs, crates/lumap-app/src/cli_moment.rs, docs/reference/cli.md, installer/lumap.iss, installer/build.ps1]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer). `lumap render --cue` and `--at`,
`lumap validate` with file:line:col and `--json`, and the sentence that saving drops comments
(docs/reference/project-file.md) are written: see docs/plans/untested/cli-speaks-on-windows.md.
What is left, each a change of its own:

1. **The CLI prints in a Windows terminal.** `crates/lumap-app/src/main.rs` line 8 sets the GUI
   subsystem, so a terminal gives lumap no console and does not wait for it either. A
   program that reads lumap through a pipe gets its output (`tests/cli.rs` does, on Windows CI);
   `2>&1 | more` typed in a terminal has not been tried, so docs/reference/cli.md says only that
   a terminal shows nothing yet. Attaching needs the Win32 call `AttachConsole`. Nothing in
   Cargo.lock offers it as a safe function (`windows` and `windows-sys` have it as `unsafe`, and the workspace
   forbids unsafe code). Two ways, the lead's choice:
   - a second, console-subsystem binary installed as `lumap.com` beside `lumap.exe`: Windows
     picks `.com` before `.exe` when somebody types `lumap`. It starts `lumap.exe` with its
     arguments, passes on what it prints and ends with its exit code. No new crate and no
     unsafe; the terminal waits for it. It needs `installer/lumap.iss`, `installer/build.ps1`
     and the smoke test, and a double-click still opens `lumap.exe` with no console.
   - a crate that wraps `AttachConsole` safely (`win32console` is one to look at; check its
     licence, age and that it needs nothing else), called from a thin function in
     `crates/lumap-sources/src/live_input/os.rs`. The terminal's prompt still comes back
     before lumap has finished.
   Done: on Windows CI `lumap validate` started in a console prints into it, and a double-click
   opens no console window. Take the sentence that nothing is shown out of `cli_page` in
   `crates/lumap-app/src/editor/docs_reference.rs` and docs/reference/cli.md.
2. **Films at `--at`.** A film is not wound on to the second asked for (the render does not wait
   for its pictures). `SourceSet::seek` and `buffering_among` are where to start.
3. **A line for what `Project::validate` finds** (a surface that names a projector that is not
   there): `Issue` in lumap-core holds a sentence only, so `--json` gives `line: null` there.
4. **The schema number and the build page.** `examples/two-projector-demo.lumap.toml`,
   `examples/atelier-room-game.lumap.toml`, README.md, docs/reference/project-file.md and
   `docs_reference.rs` say `schema_version = 1` while `SCHEMA_VERSION` is 2 (they still open).
   There is no `docs/developers/build.md`: write one that somebody who has not built lumap can
   follow on a clean machine, add it to `docs/nav.json`, and have `cargo xtask ci` name a
   missing tool and how to get it rather than skip it.

Not here: "blackout and master are saved into the show" belongs to show-stop-save-and-crash.

## Docs & ADRs to update

- User documentation pages: `docs/reference/cli.md` (through `cargo xtask reference`),
  `docs/reference/project-file.md`, new `docs/developers/build.md` with its line in `docs/nav.json`.
- UI copy, glossary & validation: rebuild `site/` with `cargo xtask docs`.
- Architecture Decision Record (ADR / Plans): none expected, unless a new crate is taken.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-aa1233dddbe0f3519): Written 2026-12-22, not built or run: see docs/plans/untested/cli-speaks-on-windows.md
