---
id: docs-reference-from-code
title: Keyboard, OSC and command-line reference pages written from the code, so they cannot drift
status: open
priority: 2
area: docs
files: [crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/cli.rs, crates/lumap-app/src/cli_assistant.rs, docs/manual.md, site/docs.html, site/index.html, README.md]
depends: []
added: 2026-12-14
---
From the docs review of 2026-12-14.

What is wrong: the reference tables are typed by hand in three or four places and have all
drifted from the app and from each other.
- Keyboard. The app's cheat sheet is `SHORTCUTS` in
  `crates/lumap-app/src/editor/panels/widgets.rs`, grouped Everywhere, Rig, Design and so on.
  `docs/manual.md` section 10 has 17 rows and lacks the workspace keys 1-5, `M`, `F1`,
  Ctrl+A, Alt+click, Tab, Ctrl+[ and Ctrl+]. `site/docs.html` has 8 rows and gives blend
  gamma as `[` / `]` where the app says `Alt+[ / Alt+]`. The README has a third version.
- OSC. The app's list is `OSC_ADDRESSES` in
  `crates/lumap-app/src/editor/panels/steps/controllers.rs` (40 rows). The manual's block has
  about 30. `README.md`, `site/index.html` and `site/docs.html` each print their own subset.
- Command line. The README's "Use" has 11 lines, `site/docs.html` has 10, and the manual
  mentions `export-mapping`, `import-mapping`, `mappings`, `assistant chat`, `fix-scan` and
  `mcp-companion` only in passing. No page lists every command with its flags.
What the others do: each has these as pages of their own. QLab: "Keyboard Shortcuts", "OSC
Dictionary". Resolume: "Keyboard Shortcuts", "MIDI Shortcuts", "OSC". MadMapper: "Keyboard
Shortcuts", "OSC Commands & Channels List".

Changes:
1. Three generated Markdown pages, `docs/reference/shortcuts.md`, `osc.md` and `cli.md`,
   written from the code by a test in `lumap-app`, in the manner of `UPDATE_GOLDENS`: a normal
   test renders each page from the tables in the code and fails with a message that names the
   file and the command to refresh it (an environment variable such as `UPDATE_DOCS=1`) when
   the committed file differs; with the variable set it writes the file. The pages say at the
   top that they are generated and from where.
2. Shortcuts: the groups and rows of `SHORTCUTS`, plus the rule about text fields (which keys
   still act while a field has the keyboard), which today is only prose in the manual: move
   that into the code as data if it is not there. A print stylesheet that fits it on one page
   is a nice extra.
3. OSC: every address grouped by its first part (`/show`, `/surface`, `/output`, `/source`,
   `/cue`, `/music`, `/record`, `/game`, `/lightbar`, `/companion`, `/notify`, `/paint`), each
   with its argument type and range, what it does, one example message, and whether cues
   capture it. Where the range lives in the parameter code of `lumap-core`, read it from
   there; do not type it. Add the two streams that go out: Vision OSC on port 9001 and OSC
   feedback.
4. Command line: this needs one table in the code (command, arguments, flags, one line each)
   that both the program's own usage text and the page come from. If `cli.rs` and
   `cli_assistant.rs` build their usage from scattered strings, gather them into that table
   first. Every command gets one worked example.
5. Replace the hand-typed copies in `docs/manual.md`, `README.md`, `site/docs.html` and
   `site/index.html` with a short excerpt and a link to the page.
6. `overhaul-p9-docs-site-installer-sync` plans an `xtask check-docs` that cross-checks counts
   and tables against the code. For shortcuts, OSC and the command line this task removes the
   need; leave a note on that task.

Edge cases: `SHORTCUTS` contains characters outside ASCII (an en dash in "1-5", a
multiplication sign); the pages must render them correctly and the test must compare bytes
the same way on Windows and Linux (fold `\r\n`, as `platforms()` in `xtask` does).

Done looks like:
- Changing a row of `SHORTCUTS` or `OSC_ADDRESSES`, or adding a command, without refreshing
  the page fails `cargo test -p lumap-app`.
- The three pages exist and are in the docs tree (or linked from `site/docs.html` until
  `docs-site-generator` lands).
- `grep` finds one full shortcut table, one full OSC table and one full command list in the
  repository's docs.
