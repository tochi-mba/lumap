---
id: installer-double-click-and-running-show
title: Installer: a double-click opens a show, and it asks before closing a running lumap
status: open
priority: 2
area: release
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The 'Open .lumap.toml projects with lumap' task only adds .toml\OpenWithProgids (installer/lumap.iss 116), so a double-click does not open lumap. Running the installer by hand kills an open lumap after 5 s, a live show included, with no question (prepare-upgrade.ps1 59 '$process.Kill()'). A portable-zip copy 'updates' by installing a second lumap and stays old itself (update/mod.rs 363). Uninstall leaves %LOCALAPPDATA%\lumap without a word; lumap-Setup.exe has no .sha256; the options page is jargon (lumap.iss 68, 70). Updates download unasked by default (flow.rs 17). Done: shows get their own extension handling so a double-click works (smoke-test.ps1 checks it); the installer asks, and refuses while a show is live; the zip says 'download the new zip'; uninstall asks about the kept settings.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** installer/lumap.iss (the tasks page: line 70 `associate`, "Open .lumap.toml projects with lumap"; line 68 `addtopath`; line 69 `firewall`), installer/prepare-upgrade.ps1 (line 59 `$process.Kill()`), installer/smoke-test.ps1, the updater in crates/lumap-session/src/update/ (mod.rs, flow.rs). It can only be run on Windows: CI's Windows job and the release job run smoke-test.ps1.

**UI/UX:**
- Double-click: a show file opens in lumap. `.lumap.toml` ends in `.toml`, which belongs to text editors, so the audit asks for the show's own handling; say in the pull request which way was chosen and what happens to shows people already have.
- The options page, in plain words, each a full sentence a newcomer understands:
  - "Put a lumap icon on the desktop"
  - "Open my shows in lumap when I double-click them"
  - "Let phones on my home network reach lumap (needed for the phone remote)"
  - "For developers: use lumap from a command window"
- Installing over a running lumap: the installer asks "lumap is running. Close it and go on?" with **Close lumap and install** and **Cancel**. Cancel is the default key. lumap is asked to close properly, so unsaved work gets its question.
- A live show: the installer refuses. "A show is live on the projector. Stop the show first, then install." with **OK**. Nothing is killed. The updater's own rule (nothing during a show) already says this; the hand-run installer must too.
- The portable zip: where it offers an update it says "This is the portable copy. Download the new zip from the website and unpack it over this folder." with a button that opens the download page. It never installs a second lumap.
- Uninstall asks: "Keep your settings and saved scans? Your shows are not touched either way." **Keep** (default) / **Delete them**. It names the folder.
- Updates downloading unasked by default (flow.rs): that is the owner's decision, not a bug to change here.
- `lumap-Setup.exe` gets a `.sha256` like the versioned installer.
- All of it works with the keyboard (Inno's pages do); no message is a code.

**Done looks like:** smoke-test.ps1 installs, double-clicks a show (starts it by its association) and finds lumap open on that file; starts lumap, runs the installer and finds the question, not a kill; runs it with a live show and finds the refusal; uninstalls with Keep and finds the settings, with Delete and finds them gone. A unit test for the zip's words in update/flow.rs. docs/get-started/files.md; CHANGELOG.md. A reviewer who did not write it (installer, deleting a person's files).

**Split when taken:** 1. Ask before closing, refuse when live. 2. Double-click. 3. The zip's words. 4. Uninstall's question, the `.sha256`, the options page.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
