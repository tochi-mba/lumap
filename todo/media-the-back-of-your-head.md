---
id: media-the-back-of-your-head
title: Project Media: The back of your head, a door that mirrors you from behind
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/camera_hub/mod.rs, crates/lumap-vision/src/motion.rs, crates/lumap-core/src/geom.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, assistant-never-sees-private-pictures]
added: 2026-12-15
---
Pitch: A door becomes a mirror that shows you from behind, walking up to yourself.

The moment: You step closer to check your hair and see the back of your own head.

How it works: The camera stands behind you and faces the wall, so its picture is exactly what a
mirror must not show. lumap cuts you out against the empty room it has been watching and stands
you in the door, feet on its lower edge, with a thin light frame on the door's real edges. The
second thing you notice: the door in the mirror is a mirror too, with a smaller, later you in it.
Leave, and your reflection leaves a few seconds after. No people: the empty room. No scan: a plain
framed picture on the chosen surface. No music needed. Kept: nothing; a few seconds of pictures in
memory.

Settings: Delay 0 to 5 seconds (0.6); Lingers after you leave 0 to 10 seconds (3); Your size 60 to
120 % (100); Mirrors within mirrors 0 to 3 (2).

Built from: `SourceKind::Camera` and `Tile::Camera`, `crates/lumap-sources/src/camera_hub/mod.rs`,
`shadow::expected`, `crates/lumap-vision/src/motion.rs`, `crates/lumap-core/src/geom.rs`.

Hard part: In a dark room the camera sees little. Ask for one lamp; when the picture is still too
dark, draw you as a black shape with a lit rim. The mirror must never show its own light, so the
door in the camera's picture is always replaced.

Done when: a test feeds a person crossing and gets the person alone, upright, and stable after
1,000 frames with no growing glow; on the rig three people laugh without being told.

Size: medium. Wow: 5.
