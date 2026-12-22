---
id: sound-placed-by-hand
title: Put a sound beside or behind you, let it walk a line, or stand without a picture
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/sound_place.rs, crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs, crates/lumap-core/src/project/ambient_sound.rs]
depends: []
added: 2026-12-15
---
Written 2026-12-22, not built (docs/plans/untested/sound-placed-by-hand.md): *From here...* in the piece's
inspector (`panels/steps/ambient/sound_place.rs`) opens the picture for the place a sound already has:
`at` (across its projector's picture) and `depth`. The dot is dragged, moved with the arrow keys or typed as two
numbers, snaps to the piece's own middle, and shows the other sounds dimmed and named.

What is left needs new fields in the show file, so it is built and tested, never written first:

- A sound beside or behind you. `at` and `depth` only reach the arc of the wall in front
  (`room_sound::place_on_wall`), so `PieceSound` needs an optional `place` (`room_sound::Place`: `round`, `far`).
  The picture then goes all round the seat, with *straight behind*, *left* and *right* to snap to and the
  hatched area. Give `place` an address in `get_param` and `apply_patch`.
- A line the sound walks along. `PieceSound::path` is already the sound's file, so the field needs
  another name (`walk`). `track` is a file and is measured in the wall's pixels.
- *+ Sound only*: a sound without a picture. The phone's soundboard already keeps loops that are not
  pieces (`WallSoundLoop` in `crates/lumap-session/src/state/soundboard.rs`, in `Project::extra`), but each
  hangs on a surface. Look there before making a list of its own.
- Quiet hours and "no speakers set up" do not have their own line on the picture yet.

The task as first written, for the parts above:

What is wrong: a sound must hang on a lit surface. *Piece sound* offers a list, *Near to far* is a slider
in another drawer, its place (`at`) can only be set through the lab, and nothing can be behind you.

What: *From here...* opens the small picture of the room from above (the one of the Speakers card). The
sound is a dot: drag it round the seat, nearer or farther. You hear it move as you drag. Draw a line
instead of a dot and it walks along it, there and back or round and round, with one slider for how long.
A sound can also stand alone, without a picture: *+ Sound only*.

Details: the dot snaps to the piece's own place and to *straight behind*, *left*, *right*. Dots of the
other sounds are shown dimmed. Where no speaker can play that side (two in front only), the area is
hatched and one line says "No speaker there: you will hear it from the front, quieter", so the show can
still be made for a better room. Undo takes one step per drag. Keyboard: arrows turn and move it, and the
two numbers are fields with names.

File format: `PieceSound` gets optional `place` and `path` fields with defaults, no schema bump. An
Ambient sound without a surface needs a home in the project: decide between a piece whose surface is
empty and a list of its own, and write down why.

Done when: UI tests drag a dot behind the seat and read it back from the saved file; an old show loads
unchanged; two sounds can be told apart by name in the accessibility tree.
Size: medium. Value: 4. Sure: 4.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

*Piece sound* is a combo in `crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs`; *Near to far* a slider in `panels/steps/ambient_sections.rs`; the small picture of the room in `panels/steps/ambient/room_canvas.rs` and on the Speakers card (`panels/speakers_card.rs`); `PieceSound` in `crates/lumap-core/src/project/ambient_sound.rs`. "From here..." and "+ Sound only" are not found by grep: new.

## UI/UX (beyond what the task already words)

- Where: Ambient, the piece's inspector, next to *Piece sound*: a button *From here...*. *+ Sound only* is in the Ambient scene's list of pieces, beside the way a piece is added.
- A sound with no picture needs a name a person gives ("Rain behind the sofa") and shows in the list with a speaker mark and the words "sound only", so it can be found and removed. Removing asks nothing and is undone by Undo.
- Hearing it move as you drag must not startle: it plays at the scene's level, never louder, and stops when the picture is closed. In quiet hours it does not play: "Quiet hours: you will not hear it now."
- With no speakers set up: the picture still works; one line says "Set up your speakers to hear where it is" with a link to the Speakers card.
- The line a sound walks along: drawn by clicks (each click a point, Enter to finish, Esc to cancel), so it works with a keyboard too.
- Live show: the picture is editor UI and never on a projector; a sound's place may change live through its address (give `place` an address in `get_param` and `apply_patch`, so OSC, cues and undo work).
- Guide: `docs/ambient/sound.md` and `docs/ambient/pieces.md`. CHANGELOG under Added.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/sound.md` -- spatial ambient sound routing and volume rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-sound-placed-by-hand.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, w4/sound-placed-by-hand): Written 2026-12-22, not built or run: see docs/plans/untested/sound-placed-by-hand.md
