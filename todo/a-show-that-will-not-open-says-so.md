---
id: a-show-that-will-not-open-says-so
title: Start-up: a show that will not open says so in a window, never a silent exit
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/main.rs, crates/lumap-app/src/editor/panels/start.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. A show that fails to open at start (double-click, or lumap show --start-up) makes lumap exit silently: editor/mod.rs 159 'Editor::open(path)?' ends in main.rs 445 eprintln! in a windows_subsystem = windows binary (main.rs 8), so nothing is seen. Open errors elsewhere are parser text with no next step (editor/mod.rs 737). Done: the app opens on the welcome page with a card: which file, why in plain words, and Open the autosave / Open an earlier version / Choose another; a test starts with a broken file.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked): `first_show` in `crates/lumap-app/src/editor/mod.rs` (about line
150) does `Editor::open(path)?`; the error ends in `failed` in `crates/lumap-app/src/main.rs`
(`eprintln!`), and `main.rs` line 7 sets `windows_subsystem = "windows"`, so a double-click
shows nothing. Opening from inside the app puts `"{path}: {e}"` into `panels.error`
(`editor/mod.rs` about line 737). The welcome page is `panels/start.rs`; earlier versions are
`panels/versions.rs`; the autosave is found by `autosave::recoverable`.

Done looks like:
- A UI test in `ui_tests/startup_tests.rs` starts the app the way a double-click does, with
  a file that is not TOML, with one from a newer lumap, and with one that is not there: each
  time the window opens on the welcome page with the card, and each button on it works.
- A CLI test in `crates/lumap-app/tests/cli.rs`: `lumap show broken.lumap.toml` does not
  exit with nothing; `lumap show --start-up` with a broken last show opens the window.
- The error text of every open path (menu, drag and drop, recent list, start-up) goes
  through one function, with a test for each kind of failure.

UI/UX:
- Where: the welcome page, a card at the top, above *Party now*, in the plain card style
  (not red all over: one live-coloured word, "Could not open").
- Words, for a person who barely uses computers:
  "lumap could not open Birthday.lumap.toml. The file is damaged: something in it is not
  written the way lumap writes it." Then the way out, as buttons: *Open the autosave from
  21:40* (only when there is one), *Open an earlier version*, *Choose another show*, *Start
  a new show*. The other reasons in the same voice: "The file is not there any more. It may
  have been moved or its drive unplugged." and "This show was made with a newer lumap.
  Update lumap to open it."
- For an expert: a fold *Details* with the parser's own message, the line and column, and
  *Copy*; the same text goes to the log.
- The file is never changed or deleted by any of this. The broken file stays in *Recent
  shows* with "could not be opened" beside it.
- Started for a show (`lumap show`, start-up after a power cut): the projector stays black,
  never the desktop and never the card; the card is on the laptop's window only. If an
  autosave or an earlier version opens cleanly, say on the laptop which one is playing.
- Keyboard: the first button has focus; Escape closes the card and leaves the welcome page.
  Every button has its own name.
- Docs: `docs/reference/troubleshooting.md` ("A show will not open"),
  `docs/ambient/after-a-restart.md`; CHANGELOG under Fixed.

Size: one change. A reviewer reads it: it touches how a show starts.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, a-show-that-will-not-open-says-so): Written 2026-12-22, not built or run: see docs/plans/untested/a-show-that-will-not-open-says-so.md

Note (2026-12-22, prove): From the second reading: file_did_not_open stays set when the person mends the file by hand, so saving then goes over the mended file (a copy is kept in the earlier versions) without a word that it had changed. An error written by lumap's own types (ControllerRole, ParamAddress, schema_version in migrate.rs) still quotes the wrong value; none of those is a place for a secret.
