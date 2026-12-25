---
id: light-walks-across-the-room
title: Light walks across the room: the chorus answers in turn and the lines fill toward the star
status: open
priority: 2
area: music
files: [crates/lumap-core/src/autoshow/cast.rs, crates/lumap-core/src/autoshow/mod.rs, crates/lumap-core/src/autoshow/looks.rs]
depends: [every-surface-knows-its-part]
added: 2026-12-22
---
Split from every-surface-knows-its-part, which gives every surface its part. The made show uses only two of the rules so far: Keep dark gets no looks, and the Star waits for the first big part. Every other surface still gets the same accent look at once.

What is wanted, in `autoshow/mod.rs` (`Stage::light`, `Stage::hit`, `cue_list`):
1. The Chorus answers in turn, left to right (`SurfaceCard::middle.x`, projectors in the show's order), one a beat, and turns round every eight bars.
2. Lines carry the rise, filling toward the Star. The Star owns the big part: the others step back.
3. A door gets light through its crack, a frame a picture, a box its edges.
4. One surface only: its own edges and thirds are the chorus. More than seven on a projector (`MAX_ACCENTS`): the chorus chases in groups and none are left out; today the smallest get nothing.
5. Controllers take the palette and the hit through their light bars (`/lightbar/*` is already a cue value).

Built and reviewed, never written-first: a chase is repeated flashes of light, and at 200 beats a minute one a beat is over three a second. It must stay inside decision D7 (three flashes a second, whole wall).

Done when: with a door, two frames and a box in any order, the frames are lit one after the other in order of place, no two of the chorus start together in a chase, and a flash test covers a made show at 180 and 200 beats a minute. Visible: light walks across the room.

## Docs & ADRs to update

- `docs/perform/show-maker.md` (the table of parts), `CHANGELOG.md`, `docs/reference/whats-new/0-17.md`.
- A try-out card in `tryout/`: the chase on a real door and frames.
