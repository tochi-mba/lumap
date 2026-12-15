---
id: tool-shrink-the-moon
title: Set-up tool: Shrink the Moon, focus from across the room
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/focus.rs, crates/lumap-sources/src/overlay.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: [library-patterns-become-light-and-set-up]
added: 2026-12-15
---
Kind: tool. Goes on: the whole projector.

Pitch: Five grey moons sit in wheels of fine spokes; turn the focus ring and they shrink, and the
smaller the moon, the sharper the picture.

The moment: You focus from across the room by making a moon smaller, with no squinting at small
text.

How it works: Spokes get finer towards the middle of a wheel. Where they are finer than the
projector can resolve, they melt into grey, and that grey disc is the moon. With 60 pairs of
spokes it is about 37 times as wide as the blur's radius: I worked it out at 74 px for a blur of 2
px and 186 px at 5 px, which is where lumap stops calling a picture sharp. So a fault too small to
see becomes a hand wide. Thin marks round the wheel say what each size is good for: text, big
text, shapes only. One moon in the middle and four near the corners show a lens that is sharp on
one side only. With a camera on, a soft tone rises as they shrink, and a thin ring stays at the
smallest size reached: past it, turn back. No camera or scan: the moons do all the work.

Settings: `Wheels` (1, 3 or 5, default 5); `Tone` (on/off, default on with a camera).

Built from: `Editor::scan_pattern` and `paint_pattern` (pixel for pixel, no sharpening in the
way); the bands in `crates/lumap-vision/src/focus.rs` for the marks; a new drawing beside
`crates/lumap-sources/src/overlay.rs`.

Hard part: From 5 m the eye makes a small moon of its own (about 60 px), and a phone may hunt for
focus. Say "take one step closer" once the moon is that small, and only ever compare the camera
with its own best.

Done when: a test blurs the wheel by 1, 2, 5 and 10 px and the measured disc grows in step, within
15 %; on the rig, someone who has never focused a projector gets it right in ten seconds.

Size: small. Wow: 4.
