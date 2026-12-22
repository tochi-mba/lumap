---
id: rig-check-people-and-cameras
title: Check with real people: delays, shadows, the light on a face, touch
status: blocked
priority: 3
area: rig
files: []
depends: [somebody-is-in-the-light, one-room-many-eyes]
added: 2026-12-15
---

Needs the real room and somebody in it. Do it in one evening, after somebody-is-in-the-light and
one-room-many-eyes.

What only a real room can prove.

1. The phone's and the webcam's true delay, how uneven it is, and whether it grows as the phone
   warms up.
2. How long the two hand models and the person finder take in lumap on your laptop, beside a
   running show.
3. Whether a webcam can tell shadow from wall in your evening light, and how far the phone's own
   exposure wanders.
4. Whether 8 % light on a face feels comfortable, and whether the edge of the patch is ugly.
5. Whether the hand finder sees a hand that has a moving picture on its skin. If it does not, the
   light must go low on the hand first.
6. Touch on your walls: real shadows have soft edges, softer the further the hand.
7. Whether a side camera ever stays where it was put, with children, cats and cables about.
8. Whether the clock that steps aside is charming or annoying after an evening.

Is it worth it with your gear?.

| You have | Worth building for | Not worth it |
|---|---|---|
| **The phone alone**, 1.5 to 4 s late | 1, 3, 5, 7, 9; the clock that steps aside; whole-picture dimming | Touch, shaped dimming, following a hand |
| **+ laptop or USB webcam at the wall**, about 0.1 s | Everything. This is the step that changes the most | |
| **+ action camera**, 640 x 360, about 12 a second | A third view of who is where; filming | Touch; small hands. Its picture starts once per battery, so do not spend it on tracking alone |
| **+ more phones** | Who is in which corner, presence, filming | Speed: ten slow cameras are still slow |

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Note (2026-12-15, room-safe): From the room-safe work (2026-12-15), tested on drawn rooms and fakes only. On the rig: 1) tick 'Check that the projector has not moved' with a scan, sit in the light during a check (nothing may move; after three checks lumap asks: Scan again, It stays there), then slide the projector 10 px (put right) and 40 px (asked about). 2) Read 'answer' of /lab/projector_check with a person low in the picture, at one side, and with the curtains open. 3) Between shows at an hour with no piece: the wall fades to black and stays there, with the card saying why. 4) Start with Windows at night: no flash of the show, and the Evening piece comes at 20:00.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
