---
id: lamp-numbers-follow-everywhere
title: A lamp's number follows it everywhere when another is forgotten
status: open
priority: 2
area: game
files: [crates/lumap-core/src/project/forget.rs, crates/lumap-core/src/project/rewrite_extra.rs, crates/lumap-session/src/state/undo_live.rs, crates/lumap-session/src/state/lamps.rs, crates/lumap-session/src/state/pads.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of cues-remember-each-lamp (read, not run); it is to be done with that change, before a cue that keeps lamps lands. A lamp's number is its place in game.lamps, so forgetting one moves the later ones up. Project::renumber_lamps mends cues, MIDI and camera mappings and rules. It misses: (1) Undo of 'Forget it' after a GO: LiveSet in undo_live.rs keeps live values by address, so the lamp that comes back is given the colour of the lamp that had taken its number, and that one loses its own; Redo has the same fault. (2) A fade that is running (CueRunner's entries, under included) goes on with the old numbers and leaves its end colours on the wrong lamps. (3) The tables in Project::extra: a wall button's param action and a held rule's param target (rewrite_extra.rs walks both for other ids), and the live copy in the editor's rules.held, which persist_held writes back over the file's. (4) known_at_last calls same_pad outside Undo, but an older SetGame step holds only the game: undoing it brings the old list back while the cues stay renumbered, and the next frame renumbers them a second time. Consider naming a lamp in stored addresses by something that does not move, or leaving an empty place in the list, instead of mending each place. Done when: with lamps A, B, C and a cue that lights each its own colour, forget A, GO, undo gives A, B and C the colours they had and the cue its three lamps, and redo is right too; forgetting A in the middle of a fade leaves B and C on the cue's colours for them; a wall button and a held rule on lamp 3 act on the same controller after lamp 1 goes; and undoing an older game edit after same_pad never moves a cue's lamp twice. Each through the editor (forget_pad, cue_go, tick_cues, undo, set_pads). UI/UX: nothing new on screen; the lamp a person set is the lamp that lights.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
