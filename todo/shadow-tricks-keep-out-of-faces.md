---
id: shadow-tricks-keep-out-of-faces
title: Shadow fill and Shadow monsters draw round, beside and after the shadow, never on the person
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/room.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---
What is wrong: **Shadow effects put bright colour, eyes and teeth on the person, often on the
face.** Seen in the code; it follows from how shadows work.
- *You meet:* you cast a shadow to play with. The wall inside your shadow stays dark. The colour
  lands on your back, or in your eyes if you turn round.
- *Evidence:* `shadowplay.rs: fill` (252) and `face` (414) draw *inside* the mask, and
  `room.rs:609` puts the mask on the projector pixels that are in shadow. Those are, by
  definition, the pixels that hit the body. The eyes go 22 % from the top of the shape (line 421):
  where your head is. They are drawn pure white.
- Only lateness hides it: with a slow phone the drawing lands where you *were*, so a walking
  person sees a trail.
- Worthington's Shadow Monsters, the piece this is modelled on, uses a separate light box to make
  the shadow and projects the drawing elsewhere
  ([MoMA](https://www.moma.org/collection/works/110196),
  [MFAH](https://mfah.org/press/shadow-monsters), extracts).
- The to-do `catch-a-still-shadow` says one projector cannot light a person's shadow. The two
  effects in the Library still do it.
- *Fix:* this task.

The plan: Shadow tricks that keep out of faces.

**What:** *Shadow fill* and *Shadow monsters* draw round, beside and after the shadow, never
inside it.
**Why the user would notice:** You see the trick. Today the person in the middle of it sees only
glare.
**How:** the mask grown by 3 cm is *forbidden*; light may start outside it. Fill: a glowing rim 4
to 10 cm wide that breathes, and colour that fills the place you *leave* (the shape of a second
ago, minus where you are now). Monsters: horns, a tail, spikes and claws grow out of the edge;
eyes open on a second, bigger shadow that stands next to yours and copies you late. The later the
camera, the more of the trick lies in the late copy, so a slow phone makes it odder, not broken.
Head guard as in *People welcome* of somebody-is-in-the-light (the top quarter of the shape plus 10 cm), which owns the rule for light and people (D1). With two projectors that reach the same spot, the second may draw inside the
first one's shadow: say so in the code and leave it for later.
**Files:** `vision/shadowplay.rs`, `session/room.rs: shadow_mask`, `core/room_catalogue`,
`docs/room-effects.md`.
**Needs:** `catch-a-still-shadow` (not on the list: done or renamed). It is also the ground for the planned shadow effects.
**Risk and fallback:** Old shows look different: they gain the rim and lose light that only fell
on people.
**Done when:** a test: no pixel inside the mask is brighter than the backlight, for both effects,
at every age of the shape.
**Size:** small to medium. **Value** 4. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-vision/src/shadowplay.rs` (`fill`, `face`), `crates/lumap-session/src/room.rs` (the shadow mask), `docs/room-effects.md` and `docs/design/room-effects.md` both exist (the second is the guide page in `docs/nav.json`; check which the first is). "core/room_catalogue" is not found by grep under that name; the effects' names for people are in `crates/lumap-core/src/looks/` and the Library's filter *Room FX*. `catch-a-still-shadow` is not on the list under that name: find what it became before leaning on it. Line numbers may have moved.

Two other tasks touch the same two effects: roomfx-pops-and-whites (monster blinks, pure white eyes) and roomfx-the-rest-to-4-7 (Shadow fill and Shadow monsters up to 4.7). Do this one first: it decides where the light goes; the other two then polish what is left.

## On the wall

- You stand in the beam. Your shadow stays dark. A soft rim of colour breathes round it, 4 to 10 cm wide. When you step aside, colour fills the place you left and fades. Monsters: horns and a tail grow out of the shadow's edge; a second, bigger shadow next to yours copies you a moment late, and its eyes open.
- Start and end: the rim fades in over about a second when a shadow is first seen and out when it is gone. Music: the rim breathes with the level; a loud passage grows the horns.
- Safety is the point: no light inside the shadow grown by 3 cm, so none on the body or the face; eyes are tinted and capped, not white; no more than 3 flashes a second.
- Frame time: growing the mask is the new cost. 8 ms a frame at a third of 1080p, measured with `room_fx_sheets --film 20` before and after.
- Tiles: *Shadow fill* and *Shadow monsters* keep their names; retake their pictures.

## UI/UX

- No new control. The words on the tiles and in the guide change to say what now happens: "Colour follows the edge of your shadow" not "fills your shadow".
- Old shows look different (in the task). Say it in the CHANGELOG under Changed, with the reason: "so the light no longer lands on people's faces".
- With no camera, or one too slow, the effect says so as today; it never falls back to drawing inside the shadow.
- Guide: `docs/design/room-effects.md`. Live show: nothing but light on the projector; blackout works.

## Test that drives the real way in

The test in the task (no pixel inside the mask brighter than the backlight, both effects, every age of the shape), run through `render_room_effect` in `crates/lumap-session/src/room.rs` with a fake camera's shadow, not on `shadowplay` alone; plus the head guard with a person turned sideways.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-shadow-tricks-keep-out-of-faces.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: 'Head guard as in 4' pointed at a lost list number; it now names somebody-is-in-the-light, which owns the rule that light stays off people (D1). The only light meant for a face is face-follow-a-face-with-light.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U3: four to-dos change Shadow monsters / Shadow fill in crates/lumap-vision/src/shadowplay.rs: shadow-tricks-keep-out-of-faces (safety, first), roomfx-pops-and-whites, roomfx-first-seven-hear-the-room, roomfx-the-rest-to-4-7. Take them in that order, one at a time.

Note (2026-12-22, crew4-shadow-tricks-keep-out-of-faces): Written 2026-12-22, not built or run: see docs/plans/untested/shadow-tricks-keep-out-of-faces.md. Split: shadow-monsters-grow-and-copy-you, shadow-light-knows-delay-and-blind-spots.

Note (2026-12-22, claude/lumap-todos-1f7576): Written on a branch of the fourth crew (not landed) and SENT BACK by its second reading: beside-the-person trick light reaches people the old code did not light. Cases: a child holding a grown-up's hand whom the camera loses (face lit about half a second later), a lost child standing close beside, somebody stepping in beside a still person for the length of the camera's delay, crouching sideways with a late camera. Letting a frozen camera's shadow go also gives more light on a person from Snow, Letters, Bouncing light, Marbles, Waterfall and Fireflies. Flashes: one empty mask in 5 to 9 frames gives 3.3 to 6 switches a second. Decision by the fourth crew's lead under D1: no trick light beside people; only the half that removes light may land. A builder writes this failing test first: a_child_holding_a_hand_whom_the_camera_loses_gets_no_light_on_the_face, then one with a dropped mask every sixth frame counting switches (at most three a second).
