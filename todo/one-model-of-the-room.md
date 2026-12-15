---
id: one-model-of-the-room
title: One drawing of the room is kept with the scan, and every surface is cut from it
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/mappings.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/store.rs, docs/rig/scan.md, crates/lumap-vision/src/facets/mod.rs]
depends: [scan-planes-fitted-properly]
added: 2026-12-15
---
room.toml is what stages 4 to 8 write into and what the screens read. Settle its form first; it
may start nearly empty.

The plan: One model of the room, kept with the scan.

What: A single file, `room.toml`, beside the scan: planes, lines, corners, faces and things, each
with where it came from, how sure it is and an id that stays.
Why: Removes the faults listed at the end. All stages write into one place and read from it.
Surfaces can be made again later with a better version of lumap, without a new scan. The user
notices that a scan from last month still opens with the same doors and names.
How:
1. Contents:

   ```
   [[plane]]   id, map (3x3, camera to projector), error_px, readings, share_fitting, flat, pose?
   [[line]]    id, angle, offset, error (2x2), kind = colour|crease|step|frame, plane, behind?, seen (share), from
   [[corner]]  id, lines = [a, b], error (2x2)
   [[face]]    id, plane, loop = [line ids], curve?, frame = 4 points, parent?, kind, name, name_from, size?, sure
   [[rule]]    kind, ids, kept, cost
   [[edit]]    what the user changed, in order (`a-correction-teaches-the-rest`)
   ```
2. A face points to lines, never to copies of their numbers.
3. `seen` is the share of a line backed by real points. `from` says which photos. "I worked this
   side out from the other three" is then a fact the screen can show.
4. Two shapes for each face: `frame`, the flat rectangle pictures are drawn in, and `loop`, where
   light may go.
5. Each stage takes the model and returns it fuller. One check, `RoomModel::validate`: loops
   close, no face is its own parent, no id is missing, faces with one parent do not overlap.
6. Save it last in a scan. Read it if its version is known and the scan's id matches. Otherwise
   build it again from the photos, as `derive` does today, and play `[[edit]]` over it.
7. Add `room.toml` to `SCAN_FILES` in `mappings.rs`, or saved room spots lose it.
Files: new `crates/lumap-vision/src/room_model/{model,validate}.rs` (types);
`crates/lumap-session/src/scan/data.rs`, `scan/store.rs`, `crates/lumap-session/src/mappings.rs`;
`docs/vision.md`.
Needs: agreement from all stages on these names. Best designed first, filled bit by bit: today's
finder can fill `[[face]]` on day one.
Risk and fallback: a damaged or newer file: ignore it, rebuild, say "remade from the photos". Old
scans have none: the same path.
Done when: save, load and compare gives an equal model; a furnished bench room (door with two
panels, box, shelf front, frame, round lamp) gives the right tree of parts; deleting the file and
reopening gives the same faces within 0.1 px. On the wall: close lumap, open it, nothing has
moved.
Size: medium. Value: 5. Sure: 5.

The faults:

- **"Flat" does not mean flat.** [code] In `facets/mod.rs`, `flatness` is the share of pixels that
  have a reading. A face is a patch of one colour step (18 levels wide), so a shadow splits a
  wall, and a white door on a white wall disappears.
- **No comparison between suggestions.** [code] Nothing removes doubles, checks overlap, or knows
  that a panel is in a door.
- **No memory.** [code] `Surface` does not say which scan or object it came from, how sure it is,
  or what the user changed. Names given to found areas live until the next scan.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
