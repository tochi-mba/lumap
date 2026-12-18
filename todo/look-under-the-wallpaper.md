---
id: look-under-the-wallpaper
title: New look: Something under the wallpaper, a lump that runs about beneath it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---

Three brainstormers had this idea. Build it on one surface first; the room-wide one, which
squeezes past the real door frame, is a setting of the same thing.

Pitch: The door is papered, and a lump the size of a mouse is running about underneath.

The moment: The song stops and so does the lump. It waits, then makes a dash for the edge.

How it works: A striped or leafy paper covers the surface. A round bump moves beneath, pushing the
pattern apart and carrying its own shading, so it reads as real from anywhere. It scurries between
hiding places, stops to breathe, and runs round the light switch, whose place is the hole the user
cut in the mask. With music it runs on beats and freezes in the gaps. With none it naps and has a
run every ten seconds or so. Late at night there are two.

Settings: how big the lump is (3 to 12 cm on a door, default 6, the dial); paper tint (default
sage and cream); speed (0.5 to 2, default 1); Move with the music (on).

Built from: a baked paper layer, the relief part, `configure_project` to read `Surface::masks`,
the beat count.

Hard part: on a bare wall the paper has to stop somewhere. It suits a door, a panel or a wardrobe
side with real edges; on an open wall let it end as a torn patch that fades, and say so in the
blurb.

Done when: a test shows the path never enters a mask hole or leaves the surface; a render shows
stripes bending round the bump and straight elsewhere.

Cost: light. The paper is read back and only the disc round the lump is worked out again.

Size: small. Wow: 5.

Also asked for as "Under the Wallpaper" (creatures 3d), to fold in:

Pitch: A lump the size of a grapefruit is travelling about underneath your wall.

The moment: It goes under the light switch, and the plate lifts and settles again as it passes.
Nobody ever finds out what it is. The second thing: the creases it leaves behind take a minute to
smooth out.

How it works: One rounded bump, 3 cm high and 50 to 90 pixels across, with a steeper front, a few
wrinkles and a pool three times its width. It is bright on the lamp's side and black on the other,
which is all the eye needs to see a swelling. It moves in bursts, sniffing at corners, follows the
seams of the room, and cannot cross a depth step, so it goes round the door frame rather than over
it. Beats give it hiccups. When a person's shadow or hand covers it, it flattens and squirts out
sideways, at a speed that could really have got it there. Mote stalks it if Mote is up. After
midnight it settles in a corner and only rises and falls. With no scan it roams one surface and
stays inside its edges. With no lamp pinned the light comes from the upper left.

Hard part: the pool must not look like a torch beam following a ball. Keep it dim (about a quarter
of full light), ragged at the edge, and let only the lump's crest be bright.

Walking away: 3 cm deep, so it holds as far round as you can see the wall.

Also asked for as "Lump under the wallpaper" (room fx), to fold in:

Pitch: A lump the size of a cat runs about under the surface of your wall, squeezes past the door
frame, and lies flat when it thinks you have noticed.

The moment: It gets stuck at the light switch, wriggles, and pops through.

How it works: The lump is a small hill lit from one side: a bright crescent, a few creases
trailing behind it, everything else black. Real edges are where the paper is nailed down, so it
runs between them, keeping its distance, and stretches thin to pass a narrow gap. Shading is right
from every seat. On a loud bar a second lump chases it. People: it freezes when the room moves;
1.5 s late reads as listening first. No camera: it freezes when it likes. No scan: it has the
whole wall.

Hard part: Light cannot darken the far side, so the hill can read as a glowing ball. Keep the
crescent thin, let the creases do the work, and judge it on a photo of the wall before adding
behaviour.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-under-the-wallpaper.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
