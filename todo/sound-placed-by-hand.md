---
id: sound-placed-by-hand
title: "Drag a sound to anywhere in the room, also behind you"
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/room_canvas.rs, crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs, crates/lumap-core/src/project/ambient_sound.rs]
depends: [sound-comes-from-where-it-is, sound-knock-where-are-your-speakers]
added: 2026-12-15
---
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
