---
id: shadow-tricks-keep-out-of-faces
title: Shadow fill and Shadow monsters draw round, beside and after the shadow, never on the person
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/room.rs, docs/design/room-effects.md]
depends: [catch-a-still-shadow]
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
Head guard as in 4. With two projectors that reach the same spot, the second may draw inside the
first one's shadow: say so in the code and leave it for later.
**Files:** `vision/shadowplay.rs`, `session/room.rs: shadow_mask`, `core/room_catalogue`,
`docs/room-effects.md`.
**Needs:** `catch-a-still-shadow`. It is also the ground for the planned shadow effects.
**Risk and fallback:** Old shows look different: they gain the rim and lose light that only fell
on people.
**Done when:** a test: no pixel inside the mask is brighter than the backlight, for both effects,
at every age of the shape.
**Size:** small to medium. **Value** 4. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-shadow-tricks-keep-out-of-faces.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
