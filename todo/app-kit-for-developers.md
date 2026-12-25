---
id: app-kit-for-developers
title: Wall apps: a kit so a web page, Unity, Godot or TouchDesigner can be an app on the wall
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/game_kit.rs, docs/developers/game-kit.md]
depends: [wall-apps-a-third-kind]
added: 2026-12-22
---
Owner 2026-12-22. The developer's way in, as the game kit is for games (docs/developers/game-kit.md, todo/game-kit-in-ten-minutes.md): an app gets the hands, controllers, the phone and the stage's coordinates in, and sends a picture back (Spout, or a web page lumap draws), with the same 'Check my app' list as 'Check my game'. A manifest names it, its tile picture, what it needs (hands, camera, sound) and what it keeps. Done: a hello-app in docs/developers/app-kit.md that a person gets on their wall in ten minutes with the guide alone, an example of each of web page and Godot, and the manifest is checked with words when wrong.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the game kit this copies is
`crates/lumap-app/src/editor/panels/steps/game_kit.rs` and `game_dev_ui.rs` (*For game
developers* on the Game Mode card), `crates/lumap-session/src/stage_kit/`, and the guide
`docs/developers/game-kit.md` with the starters in `examples/` (unity, godot,
touchdesigner). `lumap export-stage` is the CLI side (`docs/reference/cli.md`). There is no
`docs/developers/app-kit.md` yet. `game-kit-in-ten-minutes` is on the list and touches the
same files: do that first or with it, and share the code, do not copy it.

Done looks like, added:
- The manifest has one parser with a test for each mistake, and each mistake's message
  names the field and says what to write ("needs: 'hand' is not known. Use hands, camera or
  sound.").
- A test starts the hello-app's web page inside lumap the real way (from its tile) and sees
  a frame come back.
- "Ten minutes with the guide alone" is checked by somebody who did not write the guide,
  and the pull request says who and how long. The Godot example needs Godot: if nobody ran
  it, say "written, not run".
- *Check my app* lists each thing checked with a tick or a cross and words, the same list
  and code as *Check my game*.

UI/UX:
- Where: the Wall apps part of the Library, a fold *For app developers* (as *For game
  developers* is on the Game Mode card). Buttons: *Make a starter app*, *Check my app*,
  *Open the guide*.
- A kit app's tile shows the name and picture from its manifest and a small "made
  elsewhere" tag in words.
- An app that needs the camera or sound says so on its tile before it starts, and the
  person's consents decide, not the manifest.
- Failures, each with a next step: the app sends no picture ("lumap is waiting for a
  picture from this app. Is it running?"), the manifest is wrong (the message above), the
  app stops (the wall goes dark, not to the desktop, and the card says it stopped).
- In a show: an app's window or errors never reach the projector; Blackout covers it.
- CLI for experts: `lumap export-stage` already writes the stage; add what an app needs to
  it rather than a new command, and document it in `docs/reference/cli.md`.
- Docs: new `docs/developers/app-kit.md` in `docs/nav.json`; CHANGELOG.

Security: a reviewer who did not write it reads this change. An app is another program: it
gets hands and stage coordinates, never files, never the camera's picture unless the owner
ticked it.

Split when taken: 1. the manifest and its checker; 2. a web page as an app with hands in
and a picture back, and the hello-app; 3. the Spout path with the Godot example; 4. *Check
my app* and the guide.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the name 'Wall apps' is settled; the helper in the editor is 'Co-Pilot', the character in the room is 'companion'.
