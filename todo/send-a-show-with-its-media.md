---
id: send-a-show-with-its-media
title: Files: relink a whole folder, missing recents, a dropped show opens, a zip, a page for git users
status: open
priority: 2
area: app
files: [crates/lumap-session/src/pack.rs, crates/lumap-app/src/editor/panels/pack.rs, crates/lumap-app/src/cli_pack.rs]
depends: []
added: 2026-12-22
---
Done first (part 1): Menu > *Pack to send...* and `lumap pack SHOW --out FOLDER` put the show and all it plays into a new folder (`crates/lumap-session/src/pack.rs`; the window is `panels/pack.rs`, the command `cli_pack.rs`). What is left is below, each part able to stand alone.

Audit 2026-12-22, read from the code, not run: relinking is one file at a time; recents that are missing vanish; a show file dropped on the window is refused; there is no settings reset. For git users: .autosave, .history and .tmp-* side files are undocumented, saving drops comments and migrates silently. Try each fault first.

## What is left

1. One zip file instead of a folder (*One zip file* in the window, `--zip` in the command). The workspace has no zip crate (`tar` and `flate2` are in Cargo.lock, but only for the build scripts and libraries of other crates), so this waits for the lead's yes to a dependency, or for a hand-written store-only writer. Opening a zip then needs an unpacker that refuses names that climb, absolute names, links, two entries of one name in other capitals, and more bytes than the zip says; and never writes over a file. `pack::plain_name` is the rule for names.
2. Relink by folder: the relink line plus *Find the folder...*: pick one folder and every missing file found under it is relinked ("Found 9 of 11."). `panels/steps/library_menu.rs` (`RELINK`) relinks one.
3. Missing recents stay in *Recent shows*, greyed, with the word "missing" (not colour alone) and *Find...* / *Remove from list*. The start page is `panels/start.rs`, the menu `panels/shell.rs` (`cached_existing_recent` drops them).
4. A show file dropped on the window opens it, after the usual "Save changes?" question when the open show is unsaved. During a live show it is refused with "Stop the show first". `crates/lumap-app/src/editor/file_drop.rs`, `crates/lumap-session/src/state/dropped.rs`.
5. Reset settings: Settings, at the bottom, *Reset lumap's settings...* with a question that names what is kept ("Your shows are not touched") and a copy of the old settings left beside the new.
6. A docs page for git users: the side files `.autosave`, `.history`, `.tmp-*`, a `.gitignore` to copy, that saving drops comments and migrates.

Accessible names for every button; keyboard reach. Parts 1 to 5 write or replace a person's files or settings: a reviewer who did not write it.

## Known limits of the pack

- Files lumap finds only by their full place (widgets' photos and lists, the companion's face, own clock and controller sounds) are left out and said, see `personal-files-relative-to-the-show`.
- If lumap is closed while it packs, a `.packing-...` folder can stay; the guide says to delete it.
- The window is not in `active_modal` of `shortcuts.rs` (as *Remove unused scans* and *Earlier versions* are not), so the editor's shortcuts still work behind it.

## Done looks like

UI tests for relink by folder, a dropped show, a greyed recent with *Find...*, and the reset; a zip packed and opened by a CLI test, with a test for each refusal.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
