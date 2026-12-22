---
id: somebody-is-in-the-light
title: Light goes low on whoever stands in the beam, and lumap says how well it can do that
status: open
priority: 1
area: vision
files: [docs/ambient/presence.md]
depends: [beam-dimming-gets-its-name, beam-over-the-window-dims-by-share, beam-light-comes-back-softly, beam-says-when-it-cannot-tell, beam-no-flash-for-who-stands-still, beam-patch-as-wide-as-the-camera-is-late, beam-three-ways-by-delay, beam-camera-lost-is-thirty-percent, beam-somebody-right-at-the-lens]
added: 2026-12-15
---
Grows the beam dimming that came with the side camera (crates/lumap-session/src/beam.rs);
beam-dimming-on-the-real-rig is its check with real people.

What is wrong: **The new dimming gives somebody who stands still a flash of full light again and
again.** Code in the branch (`d4e130d5`), repeated as arithmetic.
- *You meet:* dark room, you stand in the beam, the light goes off you. Then it comes back, full,
  for as long as the camera is late, and goes off again.
- *Evidence:* where the light is off the camera cannot see you, so `beam.rs: Hold` lets it back
  after 3 s and doubles the wait to 30 s at most (`HOLD`, `HOLD_MAX`). With a camera 0.64 s late
  that is full light at about 0, 4, 12, 25, 50 and 81 s and every half minute after, 0.7 s each.
  With a phone 1.5 s late, 1.5 s each.
- Its edge is 3 cells, 4.7 cm on a 2.5 m picture. In the drawn room somebody walking needs 21 cm
  with a camera that is 0.1 s late.
- The branch is honest in its words ("comfort, not a safety device"). The sums can still be
  better. *Fix:* this task.

The plan: Somebody is in the light.

**What:** Light goes low on whoever stands in the beam, as well as the camera allows, and lumap
says in plain words how well that is.
**Why the user would notice:** You can turn round without being blinded.
**How:** grow the branch's `session/beam.rs`; keep its best ideas (comparing with the darkest and
brightest picture of the last moments; dark when it cannot tell).
1. **Never black: 8 % light, plain grey.** The shadow stays visible to the camera, so there is no
   guessing and no flash when somebody stands still; light returns 0.3 s after the shadow is gone.
   Outside the patch a 10 cm edge fades. This replaces `Hold`.
2. **Width** = `5 cm + speed x (delay + one picture + 50 ms) x D/(D-z)`, speed from the track, at
   least 0.3 m/s. D/(D-z) is 1.5 when not known.
3. **Three ways, chosen from the delay, never by the user:**

   | Delay | Way | Words on the card |
   |---|---|---|
   | under 0.25 s | the shape goes low | "Light stays off people. Quick turns may still catch some." |
   | 0.25 to 1 s | the shape goes low only for somebody standing; while anybody walks, the whole picture goes to 30 % | "This camera is 0.6 s behind: people walking are lit for a moment." |
   | over 1 s | the whole picture to 30 % while anybody is in the beam | "This camera is 1.6 s behind. It can dim the picture after you stepped in, not before. A webcam would be quicker." |

4. **Any scanned camera may do it**, also Main, not only *Second view*. Two cameras: the darker
   answer wins.
5. **Very close:** one shadow over 45 % of the picture: the whole picture to 10 % at once, for
   children at the lens.
6. **No sudden white:** when somebody was in the beam in the last 10 s, brightness may not rise
   faster than from dark to full in 0.5 s.
7. **People walk here:** draw an area on the projection, "the path to the sofa". It never gets
   more than 40 % light. Works with **no camera at all**.
8. When the camera is lost: not black for the whole room but 30 %, and the card says so. Black at
   a party reads as broken. Face following (face-follow-a-face-with-light) stops at once when the
   guard camera is lost: no face is lit that nothing watches.
9. First time switched on: "This is a comfort, not a safety device. Do not look into the lens, and
   keep small children away from it."
**Files:** `session/beam.rs`, `app/editor/beams.rs`, `panels/steps/beam_ui.rs`, `core/project`
(the area, a mask kind), `docs/presence.md`.
**Needs:** the branch merged; `shadow-body-or-only-dark` makes it better.
**Risk and fallback:** Looks and games lose their light where people stand. A surface can say
*People welcome* (costumes, shadow games) and is left alone, except for the head: the top quarter
of the shape plus 10 cm. **The one rule for light and people (decided, D1):** light stays off
people, heads most of all. The one exception is a face lumap was asked to follow
(face-follow-a-face-with-light): it is lit on purpose, with a dark patch over each eye always and
no switch to turn the patches off. The feature's name on screen is 'Beam dimming', never
'Eye-safe'.
**Done when:** drawn room: a still person gets no light over 10 % after the first second, for
three minutes; with 0.1 s delay, under 2 % of "face pixels x time" over 10 % at 0.3 m/s; the
table's three ways are chosen at 0.1, 0.6 and 1.6 s. On the wall: turn round in front of the
webcam.
**Size:** medium. **Value** 5. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Checked against the code 2026-12-22

- `crates/lumap-session/src/beam.rs`, `crates/lumap-app/src/editor/beams.rs`, `crates/lumap-app/src/editor/panels/steps/beam_ui.rs` exist (so "the branch merged" is met). Tests: `ui_tests/beam_tests.rs`, `crates/lumap-session/src/scan/dimming_tests.rs`. The guide is `docs/rig/beam-dimming.md`; it says "This is a comfort and not a safety device: do not look into the lens."
- **The tick box in the app is called "Eye-safe beam dimming with CAMERA"** (`beam_ui.rs`, about line 17). That name promises what the guide and this task say it is not. Rename it in this change to "Beam dimming (with CAMERA)" (the decided name, D1), and keep "eye-safe" out of every label.
- "People walk here" is not found by grep: new. `docs/presence.md` and `docs/ambient/presence.md` both exist; the guide page in the nav is the second.

## UI/UX (beyond the words in the table above)

- Where: Rig, the camera's card, the tick box above. The card's one line says how well it can work with this camera (the three sentences in the table), with the measured delay as a number for an expert.
- First time it is switched on, the comfort sentence is shown once and must be answered with *I understand* before it turns on; it stays readable on the card afterwards.
- *People walk here*: Design, a tool that draws an area on the projection ("Draw where people walk, for example the path to the sofa"). It is a mask kind, so it has handles, keyboard nudges, a name, one undo step, and works with no camera. Its hover: "Never brighter than 40 % here."
- *People welcome* on a surface is a tick with an accessible name; its hover says what it means and what it still protects: "Light stays on people here (costumes, shadow games). Heads are still kept dim."
- Camera lost: 30 % and "The camera stopped, so lumap cannot see people. The picture is dimmed to be gentle. Fix the camera or turn dimming off." *Retry camera* / *Turn dimming off*.
- No sudden white and no flash: every change of brightness eases; the 0.5 s limit in point 6 is tested.
- Live show: dimming keeps working in a show; its messages are in the editor and on the host's phone page, never on the projector. Blackout always wins.
- Phone remote: the host page shows "Dimming on people: on / camera lost"; no control needed.
- Guide: `docs/rig/beam-dimming.md`, `docs/ambient/presence.md`. `docs/terms.json` for the renamed tick box and "People walk here". CHANGELOG under Changed. This is about light on people: reviewer who did not write it, and a try-out card (beam-dimming-on-the-real-rig is the real check).

## Split when taken

(1) Never black: the 8 % grey patch, the width from speed and delay, no sudden white; replaces `Hold`. With the rename of the tick box. (2) The three ways chosen from the delay, any scanned camera, the very-close case, camera lost at 30 %. (3) *People walk here* (the mask kind, no camera needed). (4) *People welcome* with the head guard.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- already named in task; update behavior and examples to match final code.
  - `docs/presence.md` -- already named in task; update behavior and examples to match final code.
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C1-C3): this task owns the rule for light and people. Proposed, for the owner to confirm (decision D1 in todo/owner-decisions-2026-12-22.md): light stays off people, heads most of all, with one exception - a face lumap was asked to follow (face-follow-a-face-with-light), and then a dark patch sits over each eye always. The number for a lost guard camera (8 %, 30 % or black) is settled here and beam-dimming-on-the-real-rig tests whatever this says. The name on screen must not say 'Eye-safe': this is a comfort, not a safety device.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D1 is decided (todo/owner-decisions-2026-12-22.md), no longer a proposal: light stays off people; the one exception is a followed face, eye patches always, no switch; guard camera lost = face following stops at once and the wall goes to 30 % with a card, not black; the name is 'Beam dimming', never 'Eye-safe'. Written into the risk paragraph and item 8.

Note (2026-12-22, lane-text): Second reading 2026-12-22 (crew 3's readers; read, not run): the name is still on screen. `beam_ui.rs` line 17 is 'Eye-safe beam dimming with <camera>' and line 45 names the same row's button 'protect eyes with <camera>', which is the same promise in other words: change both. The guide says it too: docs/rig/beam-dimming.md line 26, docs/rig/several-cameras.md line 161 and docs/perform/party.md line 73. The UI test's `SWITCH` (ui_tests/beam_tests.rs 22) changes with it. The words alone are safe to land ahead of the rest of this task.

Note (2026-12-22, w4/somebody-is-in-the-light): AUDIT against the code at 8f95c5cd (read, and two sums run in a script; nothing built). TRUE: the light comes back in full on somebody who stands still, after 3 s doubling to 30 s (beam.rs:39,41,220-235), at about 0, 4, 11, 25, 50 and 81 s with a camera 0.64 s late. TRUE: the edge is 3 places, 4.7 cm on 2.5 m (beam.rs:51,244-246). TRUE: only a Second view may dim (beams.rs:38, beam_ui.rs:12). TRUE: a lost camera gives black, not 30 % (beams.rs:149, beam.rs:57). TRUE: the box says 'Eye-safe' (beam_ui.rs:17). TRUE: no limit on how fast light rises, no very-close case, no choice by delay, no People walk here, no People welcome, nothing on the phone page. TRUE: Blackout wins (state/stage.rs:336-342). FALSE: the flashes last 0.7 s: about 1.0 s, because somebody is only seen once the whole window of lag plus 0.35 s shows them lit (beam.rs:46,285,297-318); 1.9 s with a camera 1.5 s late. FALSE: at 8 % light 'the shadow stays visible to the camera': 8 % of a wall at 200 over 20 is 14 levels and 18 are needed (vision/shadow.rs:19); it takes 10 % to be seen at all and 20 % to be sure. FALSE: 'plain grey' as things are: BeamRaster only multiplies the picture (render/scene.rs:447-449), and grey would light people where the show is black. FALSE under the rule of three steps a second: 'light returns 0.3 s after the shadow is gone' lets a flickering detection switch the light 3.3 times a second. FALSE: 'speed from the track': the type exists (vision_clock.rs:286) and nothing in the app feeds it. FALSE: scan/dimming_tests.rs tests this: it is about a scan turning the projector down for a burnt photo; the tests are beam_tests.rs beside beam.rs. FALSE: docs/presence.md is a page to update: it only points to docs/ambient/presence.md; the page is docs/rig/beam-dimming.md. FALSE: whats-new/0-17.md: it is 0-16.md. DONE ALREADY: two cameras, the darker wins (beam.rs:67, beams.rs:160-164); the guide says comfort, not safety device (docs/rig/beam-dimming.md:44). NOT IN THE TEXT: a place the camera cannot see, or too dark to show a shadow, is lit in full (beam.rs:162-172); outputs_paint.rs:55-82 paints any raster value from 128 up as solid black and none below, over a scene already dimmed. CLASH: over 45 % of the picture is a child at the lens here, over 60 % is 'the light, ignore it' in shadow-body-or-only-dark. NEEDS A DECISION: the 8 % (see beam-no-flash-for-who-stands-still) and People welcome, which lights people on purpose. SPLIT 2026-12-22: this task is the umbrella and is done when the parts in its depends are; beam-main-camera-may-watch-too, people-walk-here, people-welcome-on-a-surface and beam-dimming-on-the-hosts-phone stand on their own. The first piece is written, not built or run, and called by nothing yet: crates/lumap-vision/src/in_the_light.rs, see docs/plans/untested/somebody-is-in-the-light.md.
