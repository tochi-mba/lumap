---
id: library-a-second-pet-is-a-second-pet
title: Putting a second pet on another surface makes a second pet, not the same one twice
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/residents.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `apply_to_all` in `content.rs` looks for a source with exactly the same kind and settings and reuses it. A pet nobody has changed yet equals a fresh one, so the second tile gets the first pet's source. *Add Mote Pet* (`residents.rs`) and dropping a tile (`content_drop.rs`) always make a new one.

**What a person meets.** Somebody puts a pet on the door and one on the shelf. Rename or change one and the other changes too.

**Done looks like.** A pet's tile always makes a source of its own, whichever way it is put on a surface; several surfaces selected in one click still share one. A kittest clicks the pet tile for one surface, then for another, and finds two pets with two names; it changes one and the other stays.

**UI/UX.** No new control. The second gets its own name ("Mote 2"), which the content list, the phone and a screen reader all say. Check the same for anything else that has a life of its own, such as creatures; plain looks go on being shared. `widgets-are-easy-to-find-and-set` has the same question for widgets. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/creatures-and-illusions.md`.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
