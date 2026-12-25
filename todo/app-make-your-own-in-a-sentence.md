---
id: app-make-your-own-in-a-sentence
title: Wall apps: make your own as one sentence with gaps, as games are made
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/panels/steps/own_game.rs, docs/interactive/own-game.md]
depends: [wall-apps-a-third-kind]
added: 2026-12-22
---
Owner 2026-12-22: 'users need a way to make apps as well like we do for games'. Games are made as one sentence with gaps (docs/interactive/own-game.md, the Game Mode card). The same for a Wall app, with no score and no winner: 'When [a hand / two hands / a controller / the phone / a clap] [touches / draws on / pinches / points at] [this surface / anywhere], [draw a line / place a picture / zoom / move / change the colour / play a sound / write the time]'. Start from Endless canvas, Whiteboard, Photo wall. It runs on the wall while the words are chosen, starts again on a change, is kept with the show, Ctrl+K finds it by name. Sentences that can do nothing are said under it and do not start. Done: three starters, a UI test builds an app by choosing words and sees it draw, a guide page docs/interactive/own-app.md beside own-game.md.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the game version is *Make your own game* on the Game Mode
card, `crates/lumap-app/src/editor/panels/steps/own_game.rs` (*Start from*, *Play this
game*, *Remove this game*), with its guide `docs/interactive/own-game.md`. Use the same
sentence widget and the same way of keeping it in the show; do not write a second one.
Whiteboard and Photo wall, named as starters, were not found by grep: they are new, and the
first version may ship with Endless canvas and two simpler starters if those two are not
there yet (say which in the change).

On a real wall: whatever the sentence says, at once. Choose "a hand", "draws on", "the
door", "draw a line", and a line follows your hand on the door while the menu is still
open.

Done looks like, added:
- Every word in every gap has a test that the sentence either does something or is in the
  list of sentences that can do nothing, with its reason.
- The UI test in `ui_tests/` builds an app by choosing words by their names with the
  keyboard only, sees a drawn frame change, changes one word and sees it start again.
- An app made this way survives save and open, and Ctrl+K finds it by its name.
- Removing an app is one undo.

UI/UX:
- Where: the Wall apps part of the Library, *+ Add*, *Make your own app*. Same place and
  shape as *Make your own game*, so a person who learned one knows the other.
- The sentence reads as a sentence. Each gap is a drop-down with a name for screen readers
  ("Who: a hand"). Words stay plain: "a hand", not "hand landmark".
- A sentence that can do nothing does not start, and the line under it says why and what to
  change: "A clap cannot draw a line. Choose 'a hand' or 'place a picture'."
- A gap that needs something missing says so in the menu: "a hand (needs the camera)", "a
  controller (none connected)". Choosing it still works and the line under says the step.
- Buttons: *Name it*, *Keep this app*, *Remove this app*. The name box starts with a name
  made from the sentence.
- In a show: the sentence editor is never on the projector; an app can be a cue's content.
- Safety: "change the colour" on a clap is held to 3 changes a second and never full white.
- Phone remote: a made app that takes "the phone" is on the phone page under its name.
- Docs: new `docs/interactive/own-app.md` in `docs/nav.json`; CHANGELOG.

Split when taken: 1. the sentence and its gaps in core with the can-do-nothing list;
2. the editor on the card and three starters; 3. the phone as an input.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D10 decided: the name 'Wall apps' is settled; the helper in the editor is 'Co-Pilot', the character in the room is 'companion'.
