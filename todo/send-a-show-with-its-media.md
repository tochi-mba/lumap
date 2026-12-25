---
id: send-a-show-with-its-media
title: Files: a show can be packed with its media and opened on another computer
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Media outside the show's folder is stored as an absolute path (scan/home.rs 97) and there is no pack-to-send command; relinking is one file at a time; recents that are missing vanish; a show file dropped on the window is refused; there is no settings reset. For git users: .autosave, .history and .tmp-* side files are undocumented, saving drops comments and migrates silently, permissions are keyed by full path. Done: File > Pack to send writes a folder or zip with relative paths; relink by folder; a dropped show opens; missing recents are shown greyed with Find; a docs page with a .gitignore; `lumap pack` in the CLI.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22; `files:` is empty, fill it when taken)

- The File menu: `crates/lumap-app/src/editor/panels/shell.rs` (*New show*, *New show, keep the projectors*, *Save as...*). The start page with *Recent shows* and *Locate show...*: `panels/start.rs`. Relinking one file: `panels/steps/library_menu.rs` (`RELINK`, "Relink file..."). Dropped files: `crates/lumap-app/src/editor/file_drop.rs` and `crates/lumap-session/src/state/dropped.rs`. Absolute media paths: `crates/lumap-session/src/scan/home.rs`. The CLI: `crates/lumap-app/src/cli.rs` (render, validate, migrate, new). Guide: `docs/get-started/files.md`, `docs/reference/cli.md`, `docs/reference/project-file.md`.
- "Pack": not found by grep in the app; it is new. Read from the code, not run: try each fault first.

## UI/UX

- File > *Pack to send...* (the dots because it asks where). A dialog: where to put it, and *A folder* or *One zip file*. Then a summary before anything is written: "Bedroom show: 14 files, 380 MB. 2 files are missing and will be left out: holiday.mp4, logo.png." *Pack* / *Cancel*. Progress with *Stop*; stopping removes the half-made pack.
- Done: "Packed to FOLDER." *Show in folder*. The show that is open is not changed and does not point at the pack.
- It never overwrites: an existing name gets "(2)" or asks. Scans are large: a tick "Include the room scan (1.2 GB)" that is off by default, with a line on what the other computer loses without it.
- Opening a pack on another computer: just Open; paths are relative, nothing is asked. Missing files show the existing relink line plus *Find the folder...*: pick one folder and every missing file found under it is relinked ("Found 9 of 11.").
- A show file dropped on the window opens it, after the usual "Save changes?" question when the open show is unsaved. During a live show a dropped show is refused with "Stop the show first".
- Missing recents stay in *Recent shows*, greyed, with the word "missing" (not colour alone) and *Find...* / *Remove from list*.
- Reset settings: Settings, at the bottom, *Reset lumap's settings...* with a question that names what is kept ("Your shows are not touched") and a copy of the old settings left beside the new.
- Expert: `lumap pack SHOW [--zip] [--with-scan] -o OUT`, listed in `docs/reference/cli.md`, same summary on stdout, exit code not 0 when a file is missing unless `--allow-missing`.
- Accessible names for every button and tick; keyboard reach. Phone remote: nothing.
- Guide: `docs/get-started/files.md` (send a show; the side files `.autosave`, `.history`, `.tmp-*`; a `.gitignore` to copy; that saving drops comments and migrates). CHANGELOG under Added. It writes and deletes a person's files: reviewer who did not write it.

## Done looks like

A CLI test packs a show with media outside its folder and opens the pack from another temp folder with every source found; a UI test drives File > Pack to send with a fake file dialog and reads the summary; UI tests for relink by folder, a dropped show, and a greyed recent with *Find...*.

## Split when taken

(1) `lumap pack` and File > Pack to send, with relative paths. (2) Relink by folder and missing recents. (3) A dropped show opens. (4) The docs page for git users and the settings reset. Permissions keyed by full path is a fault of its own: add it as a task.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
