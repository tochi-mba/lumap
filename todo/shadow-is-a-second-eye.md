---
id: shadow-is-a-second-eye
title: Real touch on the wall from one camera at the side: the finger meets its shadow
status: open
priority: 3
area: vision
files: []
depends: [shadow-body-or-only-dark, hold-here-touch-here]
added: 2026-12-15
---

Three ways to feel a touch are on the list: this one, the change of a button's own light
(hold-here-touch-here) and two cameras (fingertip-touch-from-two-cameras). They share the button,
its cue and its words; the card offers whichever the cameras here can do.

The plan: The shadow is a second eye.

**What:** Height over the wall and real touch from one camera that stands to the side, using hand
and shadow.
**Why the user would notice:** Touch the light switch made of light, and it clicks. Hover, and it
does not.
**How:** from a fingertip in the picture, follow its direction (the line `D, b` gives; with
`room3d()` the real one) to the shadow's tip. The gap `g` gives `z = g D/(b + g)`. Without D and
b: one **teaching touch**, "put your finger on the dot", gives the zero, and *touching* means "gap
back at zero", which needs neither number. Count a touch when the gap is under 2 px in 3 pictures
of 4 and the finger slows down; let go over 4 px. Average 5 pictures. The true place of the finger
is the shadow's tip, not the map of the hand. Offer it per button: the card says *Touch works
here* where the camera's angle gives at least 2 px for 2 cm, else *Hold works here*
(`hold-here-touch-here`).
**Files:** new `vision/finger_shadow.rs`; `session/eyes.rs`; the button of `hold-here-touch-here`;
next to `fingertip-touch-from-two-cameras`, with the same cue.
**Needs:** `shadow-body-or-only-dark`, a quick camera at least `look-before-you-move-the-scene` (not on the list: done or renamed) m
to the side, the hand tracker that points at the right place. Two cameras' places make it better,
not necessary.
**Risk and fallback:** The shadow hides behind the hand, or falls on dark content: say "cannot
tell" and offer hold. Two lamps make two shadows: only the one that *is* the projector's counts,
because its place is known.
**Done when:** drawn room, camera 2 m to the side: 100 touches and 100 hovers at 4 cm, at most 2
wrong; beside the projector it refuses to offer touch.
**Size:** medium. **Value** 4. **Sure** 3.

The geometry, once and simply.

Projector at distance **D** from the wall, camera **b** to the side of it, something **z** in
front of the wall.

1. **The wall map is only right on the wall.** Anything in front lands beside its true place by `b
   x z / (D - z)`. With D = 3 m: a hand 4 cm off the wall is 3 cm out with a camera 2 m to the
   side, and half a centimetre with the phone beside the projector. A body 1 m off the wall is **1
   m** out with the side camera and 17 cm with the phone.
2. **A shadow is never out.** The wall pixels in shadow are exactly the pixels you block, from
   whatever camera you look. So:
   - every camera that sees the shadow gives the *same* answer in projector pixels, however
     different the bodies look. **The shadow is the name tag that ties two cameras' views of one
     person together**, with no need to know where the cameras stand;
   - to keep light off a face, use the shadow, not the body. Drawn room, adult at 0.5 to 1.5 m
     from the wall:

   | Camera | Face covered by the body's outline | By the shadow | Both | Light lost on the wall for nothing |
   |---|---|---|---|---|
   | beside the projector | 6 to 84 % | 67 to 100 % | 100 % | 3 to 14 % of the picture |
   | 2 m to the side | **0 %** | **100 %** | 100 % | up to 16 % |

3. **The projector is a second eye.** The tip of your finger and the tip of its shadow are `g = b
   z / (D - z)` apart on the wall. So `z = g D / (b + g)`. When they meet, you touch. With a
   reading good to 1.5 px in each picture (drawn sums, 9 of 10 readings, anything below zero
   written as 0):

   | Camera | Finger touching reads as | 4 cm off reads as | 15 cm off |
   |---|---|---|---|
   | 2 m to the side, 1280 px | 0 to 2 cm | 2 to 6 cm | 13 to 17 cm |
   | 1 m to the side, 1280 px | 0 to 3 cm | 1 to 7 cm | 12 to 18 cm |
   | beside the projector, 1280 px | 0 to 9 cm | 0 to 13 cm | 6 to 24 cm |
   | 2 m to the side, 640 px (action camera) | 0 to 3 cm | 1 to 7 cm | 12 to 18 cm |

**A phone next to the projector cannot tell touching from hovering. A camera well to the side can,
after a few pictures.**
4. **Being late.** The dark patch must be wider by `speed x (delay + one picture) x D / (D - z)`.
   Drawn room, body 1 m off the wall:

   | Camera | Slow step (0.3 m/s) | Walking (1.4 m/s) |
   |---|---|---|
   | Webcam, 0.1 s | 5 cm wider, 22 % of the picture dark | 21 cm wider, 35 % dark |
   | Good phone, 0.64 s | 29 cm, 41 % | 78 cm or more, 72 % |
   | Your phone, 1.5 s or more | 68 cm, 68 % | 78 cm or more, 72 %: the whole middle |

Past about 35 cm a shaped patch is pointless: dim everything, or say it cannot be done.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Paths (checked by grep 2026-12-22)

`crates/lumap-session/src/scan/eyes.rs` exists (the text's `session/eyes.rs`); `finger_shadow.rs` is new. Hands: `crates/lumap-vision/src/hands.rs`, `crates/lumap-session/src/state/hands.rs`; zones and buttons of light are in the Interactive workspace ("Do something when somebody moves here", "Gestures"); guide `docs/interactive/zones-and-gestures.md` and `docs/interactive/hands.md`.

## UI/UX (beyond what the task already words)

- Where: Interactive, on a button of light's card. One line says which way works here, chosen by lumap from where the camera stands: *Touch works here* or *Hold works here*, each with a reason a person can act on: "Hold works here: the camera stands next to the projector, so it cannot see how far your finger is from the wall. A camera 1 m or more to the side can."
- The teaching touch: *Teach it a touch* shows a dot on the wall and says "Put your finger on the dot and keep it there." Then "Got it." or, after 10 s, "lumap did not see your finger's shadow. Is the dot on a dark part of the picture? Try again." *Try again* / *Use hold*. It can be redone at any time and undone.
- "Cannot tell" (shadow hidden, or on dark content) falls back to hold by itself and says so on the card; a person at the wall is never left pressing nothing: the button of light shows a ring that fills while held, as hold-here-touch-here does.
- A touch gives an answer on the wall within a quarter of a second (a click of light, and sound if on), so a person knows it counted. No flash: the answer brightens over at least a tenth of a second and is not white.
- The dot and the ring are part of the show's picture, not editor UI. Teaching cannot start during a live show. Blackout works.
- Accessible names for *Teach it a touch* and the state line; all by keyboard. An OSC address fires when a touch counts, like other triggers, listed in `docs/reference/osc.md`.
- Guide: `docs/interactive/zones-and-gestures.md`. CHANGELOG under Added.

## Test that drives the real way in

The drawn-room figures in the task, run through the session with a fake camera to the side and one beside the projector, ending at the trigger a rule would see; a UI test reads *Touch works here* and *Hold works here* for the two camera places.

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
