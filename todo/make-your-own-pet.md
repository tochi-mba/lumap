---
id: make-your-own-pet
title: Make your own pet: ten kinds, mixed and dressed the way you like
status: open
priority: 1
area: library
files: [crates/lumap-core/src/pet.rs]
depends: []
added: 2026-12-21
---
Asked by the owner on 2026-12-21: 'can we make it more customizable? we only have one type of pet, boring'. Today PetConfig has one body, a colour and a size.

Kinds, each with its own outline, walk and habits, not one body with other ears: Mote (as today), cat, dog, dragon, owl, axolotl, slime, ghost, octopus and robot. A slime squashes and leaps, a ghost floats off the ledge and passes behind things, an octopus reaches arm over arm, an owl hops and turns its head right round, a dragon has a small light in its throat.

Mix: ears or horns, tail, eyes, pattern (plain, spots, stripes, patches, stars), two colours and a glow colour, body shape (round to long), fluff, what it is made of (fur, light, glass, neon line, paper), and things to wear (hat, scarf, glasses, collar, tiny backpack). Every part fits every kind, or is not offered. A name, shown when it is tapped.

The way in: 'Make your pet', a big live preview on black that moves while you choose, with pictures of each choice instead of lists; 'Surprise me' for a whole random pet with Back; start from a kind and change anything; Save it to your pets and use it in any show; duplicate; send it as a file. On the wall it changes as you choose. Undo is one step per choice. Phone: pick and dress the pet from the sofa (after phone-remote-new-layouts).

Drawn: bright on black, readable at 3 metres, eyes first, soft lit edges, no dark parts that turn into holes on a wall. Old shows keep exactly the Mote they have: new fields are optional. OSC, cues and rules can change kind, clothes and colours. pet.rs is near its limit in both crates: new files. Draw cost stated per kind at 1920x1080.

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/make-your-own-pet at 9463ff4a in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example pet_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Known flaws: ghost's lower body lumpy, hats cut at the top, axolotl gills cut at the frame, star pattern missing on dog, bunny, axolotl.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
