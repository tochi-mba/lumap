---
id: every-surface-knows-its-part
title: Every surface knows its part: stage, star, chorus, line, spark, reading place or keep dark
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-session/src/state/music.rs]
depends: []
added: 2026-12-15
---
Shared groundwork. The show maker, the ambient designer, the one-button room show and the
library's suggestions all have to know what a surface is good for, and each audit invented its own
answer. Build one card for each surface (size, shape, flat or broken, where it is sharp, how much
light it gives back, ledges, clutter, hidden or not, its name) and one function that casts it,
then let each caller use it. 'Reading' (sharp, wide, high enough for words) and 'Keep dark' come
from the ambient audit.

The plan: Every object has a part to play.

**What.** The door, the frame, the box and the ledge are cast in roles, and light travels between
them.
**Why the user would notice.** The show could only be in their room.
**How.** Cast each surface once from what lumap already has: its name and nicknames, its shape and
size, its place from left to right, the scan's ledges, lips and corners (`room_features.rs`), out
of focus or dark (`scan/surface`). Roles: **Stage** (the big wall), **Star** (the most distinct
named thing, or a door), **Chorus** (two or more of like size), **Line** (ledges and long edges),
**Spark** (small and sharp), **Keep dark** (clutter). Rules: the Star is dark until the first big
part, then owns it. The Chorus answers in turn, left to right, one per beat, and turns round every
eight bars. Lines carry the rise, filling toward the Star. The Stage carries the quiet parts. A
door gets light through its crack, a frame a picture, a box its edges. Controllers take the
palette and the hit through their light bars (`/lightbar/*` is already a cue value). The owner
sees the cast as chips on the map, **Star: door**, and changes it with a click.
**Files.** new `autoshow/cast.rs`, `autoshow/mod.rs` (replace `canvases` and the single accent
list), `crates/lumap-session/src/state/music.rs:566` to hand over features as it hands over
`soft`, the surface inspector.
**Needs.** `a-show-with-a-story`. A scan makes it better; without one, shape, name and place are
enough.
**Risk and fallback.** One surface only: use its own edges and thirds as the chorus. Many
surfaces: the chorus chases in groups, none are left out.
**Done when.** With a door, two frames and a box in any order, the door is the Star, the frames
are lit one after the other in order of place, and no two of the chorus start together in a chase.
Visible: light walks across the room. **Size** medium. **Value** 5. **Sure** 4.

Paths: `music.rs`, `control.rs`, `reconcile.rs`, `editor_ops.rs` are in
crates/lumap-session/src/state/; `autoshow/`, `cues.rs`, `beatmap.rs` in crates/lumap-core/src/;
`listen.rs`, `mixer.rs`, `player.rs`, `sink.rs` in crates/lumap-sources/src/audio/; `jukebox.rs`,
`showmaker.rs`, `phase.rs`, `bands.rs` in crates/lumap-sources/src/; `bus.rs`, `soundtrack.rs`,
`beat_strip.rs`, `show.rs`, `music_menus.rs` in crates/lumap-app/src/editor/panels/steps/. Read
from the code on 2026-12-15, not run: line numbers may have moved.
