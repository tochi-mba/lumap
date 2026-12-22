---
id: cli-speaks-on-windows
title: CLI: it prints in a Windows terminal, renders a cue or a time, and validate names the line
status: open
priority: 2
area: app
files: [crates/lumap-app/src/main.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/tests/cli.rs, docs/reference/cli.md]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. On Windows the CLI prints nothing in a terminal: main.rs 8 sets the GUI subsystem and nothing attaches a console. lumap render has no --cue or --at. lumap validate gives no line, path or --json though docs troubleshooting.md 379 promises 'with the line'. The examples and docs say schema_version = 1 while the code is at 2. Saving from the editor drops TOML comments and layout (lumap-core project/mod.rs 403), and blackout and master are saved into the show. docs/developers has no build page: prerequisites are split across README, ci.yml and xtask, which skips missing tools quietly. Done: the console is attached when started from one (in lumap-sources live_input/os.rs, the platform module); render --cue N / --at S; validate prints file:line:col and --json; a docs/developers/build.md that works in 15 minutes and xtask says which tool is missing; the comment loss is said in the project-file reference or cured with toml_edit.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `windows_subsystem = "windows"` is line 7 of
`crates/lumap-app/src/main.rs`; the commands are in `crates/lumap-app/src/cli.rs`; the CLI
tests are `crates/lumap-app/tests/cli.rs`; the platform module for launchers is
`crates/lumap-sources/src/live_input/os.rs`; the guide is `docs/reference/cli.md` (sections
for show, render, validate, migrate, new and more). `SCHEMA_VERSION` is 2 in
`crates/lumap-core/src/project/mod.rs` while `examples/two-projector-demo.lumap.toml`,
`examples/atelier-room-game.lumap.toml`, `docs/reference/project-file.md` line 17 and
`crates/lumap-app/src/editor/docs_reference.rs` line 97 say `schema_version = 1`.
`docs/reference/troubleshooting.md` line 379 promises "with the line". There is no
`docs/developers/build.md`.

Done looks like, added (CLI tests run the built binary and read what it prints):
- `lumap validate broken.lumap.toml` prints `file:line:col: what is wrong` for a syntax
  fault and the path of the field for a wrong value; `--json` prints one object per fault;
  the exit code is not zero.
- `lumap render show.lumap.toml --cue 3` and `--at 12.5` write the picture of that cue or
  second; a cue that is not there says which cues are.
- On Windows CI: `lumap validate` started from a terminal prints into it (a test that
  captures the output), and a double-click still opens no console window.
- The examples and the docs say version 2 and still open; `lumap new` writes 2.
- `cargo xtask ci` names a missing tool and how to get it, and does not pass by skipping.
- Somebody who has not built lumap follows `docs/developers/build.md` on a clean machine
  and says how long it took.

UI/UX (the terminal is the interface here):
- Every message says what is wrong and what to do, in plain words first, then the detail:
  "show.lumap.toml:14:9: 'opacity' must be a number from 0 to 1 (found \"high\")".
- `--help` for each changed command shows the new flags with one example each.
- `--cue` and `--at` together is an error that says to choose one.
- No colour-only output; colour is off when the output is not a terminal.
- Saving from the editor still drops comments: say so at the top of
  `docs/reference/project-file.md` ("lumap rewrites this file when you save. Comments are
  lost."), or keep them with toml_edit (a new dependency is a decision: say why in the
  commit).
- "Blackout and master are saved into the show" is show-stop-save-and-crash (save writes the show as designed, not as it stands live): done there, not here. It was a separate question for the owner
  (should a show reopen blacked out?): see the review note; do not change it here without
  his answer.
- Docs: `docs/reference/cli.md`, `docs/reference/project-file.md`,
  `docs/reference/troubleshooting.md`, new `docs/developers/build.md` in `docs/nav.json`;
  CHANGELOG.

Split when taken (five things, four changes): 1. the console on Windows (platform module,
Windows CI proves it); 2. `validate` with line, column and `--json`; 3. `render --cue` and
`--at`; 4. the schema number in examples and docs, the build page and xtask naming the
missing tool.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U13: 'blackout and master are saved into the show' belongs to show-stop-save-and-crash; the bullet points there.

Note (2026-12-22, crew3): Written 2026-12-22, not built or run: see docs/plans/untested/cli-speaks-on-windows.md. That is validate naming file:line:col, and schema_version 2 in README.md, docs/reference/project-file.md and examples/. Wrong above: validate did name the line of a syntax fault, inside the TOML reader's own picture; it did not for a value of the wrong type.

Note (2026-12-22, crew3): Left, each its own change. (1) validate --json: the flag is declared in main.rs, which another crew held; one object a line with file, line, column, error, message. What validation finds has no line, because Issue in lumap-core holds only a sentence. (2) render --cue and --at: RenderArgs is in cli.rs and CueRunner::go and tick, start_times and part_of in lumap-core cues.rs are public, so no new plumbing is needed; do as put_cues_at in lumap-session state/music.rs does (for a hit, the part it is in first), refuse either with --ambient, and say in the guide that films and moving looks are drawn as they start. (3) The Windows console: NOT written-first. It is platform code (live_input/os.rs) called first in main.rs, the start-up path, and only Windows CI compiles it; unsafe is forbidden, so it needs a safe wrapper. (4) Comments lost on save: NOT written-first, it writes the show file; saying so in project-file.md is words only and can go first. (5) docs/developers/build.md, and xtask ci naming a missing tool instead of passing: the gate, so built and reviewed. (6) Still schema_version = 1: the sample in editor/docs_reference.rs and .claude/skills/lumap-show/references/project-format.md.
