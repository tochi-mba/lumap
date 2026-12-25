---
id: app-share-and-install
title: Wall apps and games: one file to send to a friend, and a safe way to open it
status: open
priority: 3
area: library
files: []
depends: [app-make-your-own-in-a-sentence]
added: 2026-12-22
---
Owner 2026-12-22. A made app or game is kept with the show only; there is no way to hand one to a friend. Wanted: 'Send this app' writes one .lumapapp file (the sentence or the manifest, its pictures and sounds, no code that runs unasked); opening one shows what it is, who it says made it, what it needs, and asks before it is added to the Library; a kit app that runs a program is never started without a yes each first time. Done: round trip test, a file that names a path outside itself is refused, the guide says how. See security area before taking it.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): nothing writes or reads a `.lumapapp` file yet. A made
game is kept in the show (`own_game.rs`). Files dropped on the window are handled in
`crates/lumap-app/src/editor/file_drop.rs`; what a sent show may switch on is in
`crates/lumap-session/src/consents.rs` and `state/consent_keep.rs`: an app from a friend is
held to the same rules. "See security area" means: `python scripts/todo.py list --area
security`, and read what is open there first.

Done looks like, added:
- The round-trip test writes a file through *Send this app* and opens it through the same
  door a double-click or a drop uses.
- Refused, each with a test and words: a path outside the file, a link, a file over a
  stated size, a picture that is not a picture, a manifest that names a program.
- An app that asks for the camera or sound gets it only by this computer's own tick.
- Nothing in the file runs at opening. A kit app that starts a program asks each first time
  on each computer.

UI/UX:
- Send: the app's or game's tile menu, *Send this app...*. It says what goes in the file
  ("the sentence, 2 pictures, 1 sound. No personal things.") and where it was saved, with
  *Show in folder*.
- Open: double-click, drop on the window, or *+ Add*, *Open an app from a file*. A card,
  not a wall of text: its name and picture, "It says it was made by: Sam" (said that way,
  because nobody checked), what it needs in words ("hands, sound"), and *Add to my Library*
  / *Not now*.
- A refused file says why and that nothing was added: "This file points outside itself, so
  lumap did not open it. Ask your friend to send it again from lumap."
- Adding is one undo; an added app can be removed from its tile menu.
- Never offered or opened while a show is live: the file waits, and the status line says
  so.
- Docs: `docs/interactive/own-game.md` and `own-app.md`, `docs/get-started/files.md`;
  CHANGELOG.

A reviewer who did not write it reads this change (it opens files from other people).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): 2026-12-22: this is for every made thing, not only apps and games: looks, room effects and masks made through make-your-own-one-door are sent and opened the same way, as one file holding the recipe, its pictures and any shader, and go through made-things-stay-safe.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the name 'Wall apps' is settled; the helper in the editor is 'Co-Pilot', the character in the room is 'companion'.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: this to-do holds the one refusal list for a file somebody sent; the one saved form is the recipe of make-your-own-one-door (pets, masks, .lumapapp, .lumap-map and .lumap-story should not each invent a form).
