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

## Added 2026-12-22 (todo review: where it lives, UI/UX, safety, done, split; read from the code, not run)

Where it lives. `PetConfig` (pose, mood, position, scale, colour, path) is in
`crates/lumap-core/src/pet.rs` (898 lines) and the drawing in `crates/lumap-sources/src/pet.rs`
(811 lines), both near the 1000-line limit, so kinds and parts go in new files. The tile is
"Mote Pet" under "Creatures & 3D" in the Library
(`crates/lumap-app/src/editor/panels/steps/content.rs`, `Tile::Pet`), with its panels in
`pet_canvas.rs`, `pet_ledge.rs` and `pet_illusion_ui.rs` beside it. The branch in the note
below is on the owner's computer and cannot be reached from here; it names a bunny among its
flaws, which is not one of the ten kinds listed above. `phone-remote-new-layouts` is no longer
on the list.

On a real bedroom wall. A pet is about a hand to a forearm tall on a shelf edge, bright on
black, with the eyes the brightest part, readable at 3 metres. No part is dark enough to read
as a hole in the wall. A glass or neon pet is an outline of light; a paper one is flat and
pale.

UI/UX.
- Where: Design workspace, Library tab, "Creatures & 3D". The "Mote Pet" tile stays, so old
  habits work. Beside it "Make your pet" opens the maker; saved pets are tiles of their own
  under the same header, named by the name the person gave.
- The maker: a big moving preview on black on the left, choices on the right as pictures, not
  lists, in the order a child would choose: kind, colours, ears or horns, tail, eyes, pattern,
  what it is made of, things to wear, name. Only parts that fit the chosen kind are offered.
- "Surprise me" makes a whole random pet; "Back" returns to the one before. Every choice is
  one undo step.
- The wall changes as the person chooses, when the pet is on a surface.
- "Save to my pets" keeps it for any show; "Duplicate"; "Send as a file..." writes one small
  file, and opening such a file adds the pet. "Delete" asks first ("Delete Biscuit? Shows that
  use it keep their copy.").
- Mistakes: a name too long for the tag is cut with "..." on the wall and kept whole in the
  list; two colours too alike to tell apart get a line saying so, not a refusal; a pet file
  from a newer lumap says "This pet was made with a newer lumap. Update to use it."
- Old shows keep exactly the Mote they have: every new field is optional with a default.
- The expert's way: kind, clothes and colours have parameter addresses (OSC, cues, rules),
  each with a test, listed in `docs/reference/osc.md`.
- During a show the maker is closed; a cue or OSC can still change the pet. Nothing of the
  maker is ever on the projector.
- Every choice picture is a button with a spoken name ("Ears: pointed"), reached with the
  arrow keys; the chosen one is marked by a frame and a word, not by colour alone.
- Phone remote: choosing and dressing from the sofa is a later change, as the to-do says.
- Words to update: `docs/design/creatures-and-illusions.md`, new names in `docs/terms.json`,
  `cargo xtask docs`, `CHANGELOG.md`.

Safety and cost. Nothing flashes: a dragon's throat light and a neon pet pulse slowly, under
three changes a second. No kind is drawn at full white over its whole body. Cost: 8 ms a
frame is the target with one pet at 1920x1080; state the draw time of each kind (a release
test that prints them, as `generator_costs` does for looks) in the hand-back, as the to-do
asks.

Done looks like: a UI test opens "Make your pet", chooses a kind and a hat, presses "Surprise
me" and "Back", saves it, and finds the tile; an old show file with a Mote opens and draws the
same pixels as before (a golden or a frame compared with the old drawing); a core test sets
kind and colours through their addresses and undoes them; a saved pet file round-trips; each
kind has a frame test that its eyes are the brightest part and nothing in its outline is
black. The sheets from the branch, looked at, are evidence for the drawing only.

Split when taken.
1. The format: kinds and parts in `PetConfig`, optional, with addresses; old shows unchanged.
2. The drawing of the ten kinds with their own walk and habits, a few kinds per change.
3. Parts, patterns, materials and things to wear.
4. The maker, "Surprise me", my pets, duplicate and the file.
5. The phone.

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/make-your-own-pet at 9463ff4a in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example pet_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Known flaws: ghost's lower body lumpy, hats cut at the top, axolotl gills cut at the frame, star pattern missing on dog, bunny, axolotl.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
