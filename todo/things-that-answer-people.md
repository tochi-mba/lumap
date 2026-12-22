---
id: things-that-answer-people
title: One card where you see what the camera sees, pick what people can do, and try it
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-app/src/editor/panels/steps/residents.rs, crates/lumap-core/src/cammap.rs]
depends: []
added: 2026-12-15
---
Written on 2026-12-22, not built or run (docs/plans/untested/things-that-answer-people.md): Camera
learn asks whether it is a sign or a zone, waits 3 s, counts three times and ties nothing before a
yes (crates/lumap-core/src/camlearn.rs, panels/steps/camera_learn.rs). That is steps 1 and 2 of
*Teach it* below; the card of this task shows the same thing in its own place.

The other fault this began with was already mended when it was taken: a fist wipes the paint only
after 1 s with a closing ring, and Undo brings it back (`WIPE_AFTER` in live_hands.rs, and
`a_fist_held_for_a_second_wipes_once_and_undo_brings_it_back`).

Split off: `teach-it-counts-false-alarms` (step 3) and `signs-are-held-and-say-why-not` (the hold
times and *Why not?*). What is left here is the card.

The plan: Things that answer people.

**What:** One card in *Interactive* where you see what the camera sees, pick what people can do,
and try it.
**Why the user would notice:** "When somebody *opens a hand*, lumap *goes to the next cue*", made
in under a minute, with proof on screen that it worked.
**How:** The screen is sketched below. Each row is one sentence: *When* (a zone, a gesture, hold
here) *then* (plain names: Next cue, Blackout while held, Brightness, never a recording; *Something
else...* for the address). Both the learned ties and the automations on people are shown as these
rows, so there is one list, not two. *Teach it* takes three steps: (1) "Do it now, three times",
with the live picture, the hand's outline drawn in the accent colour and three empty rings that
fill; (2) "I saw *Open hand* 3 times. Is that it?" with the runners-up as other choices; (3) "Now
do something else for ten seconds", counting false alarms: 0 is good, 1 or more offers *Hold it
for a second*. During teaching nothing really fires. Weighty actions (GO, blackout)
start with a 1.5 s hold and a ring (the one hold time, in hands-off-switch-while-live; a hand sign never
starts a recording: D2). The old places keep a link: "People and hands moved to
Interactive."
**Files:** new `app/editor/panels/steps/people.rs`; `steps/watch.rs` (picture and zones move);
`steps/residents.rs`; `steps/camera_learn.rs` (the teaching moves in).
**Needs:** 1 and 2.
**Risk and fallback:** With no hand models the gesture choices are greyed with the reason, and
zones still work.
**Done when:** A kittest goes from the empty card to a working row by buttons alone, by mouse and
by keyboard; a zone that moves by itself is never learned while a gesture is being taught; every
control has a name.
**Size:** large. **Value:** 5. **Sure:** 4.

The ideal screen.

*Interactive*, first card, above the games.

```
 Things that answer people                                   ( Camera on )
 +---------------------------------------+   Wall camera, 1.6 s behind
 |   live picture, 480 wide              |   Good for presence, zones and slow magic.
 |      [ Sofa ]   outline of the zone   |   Too slow to steer a game.
 |      fills from below as it reads     |   ( Point with a controller )
 |            o--o  a hand, its outline  |
 |            |     and the word         |   I see: 1 person, 1 open hand
 |           Open hand                   |
 +---------------------------------------+   [x] Hide lumap's own picture

 When somebody opens a hand    ->  Next cue          held 0.8 s    Try  ...
 When somebody is in  Sofa     ->  Brighter          slowly        Try  ...
 When somebody holds  Lamp     ->  Lights out        ring 1.5 s    Try  ...

 ( + Add something people can do )        Nothing is recorded. Nothing leaves this computer.
```

- **Empty:** "Let the room answer people. Pick what they do." Three large choices: *Walk into a
  place*, *Show a hand*, *Hold a spot on the wall*. Picking one starts *Teach it*. The camera
  comes on only then, and the card says so first.
- **Working:** the row that fires lights up for a second, with "just now". If it did not fire, its
  *Why not?* says the nearest reason: "Saw an open hand for 0.3 s; it needs 0.8."
- **Failing:** the picture is replaced by one line and one button: "The phone stopped sending
  pictures 12 s ago. Everything it was holding has let go." ( Try again ). Hand models missing:
  the gesture choices grey, with the reason.
- **Colour:** the accent only for the outline, the fill and the one main button. Red never appears
  here.
- **Keyboard and screen reader:** each row reads as its sentence. The live picture has a words
  version, the "I see" line, spoken when it changes, at most every 2 s. A zone can be placed with
  the arrow keys.
- **Narrow window:** the picture on top, the words under it, rows on two lines. Nothing scrolls
  sideways.
- **In a show:** the same list, locked, still showing what fired; only *Turn the camera off*
  works.
- **The numbers** (sensitivity, hold time, address, OSC lines) live under *Fine tuning*, closed.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

Where it lives, checked 2026-12-22: crates/lumap-app/src/editor/live_camera.rs (learning),
crates/lumap-app/src/editor/panels/steps/watch.rs (the picture and zones) and residents.rs,
crates/lumap-core/src/cammap.rs, rules in crates/lumap-core/src/rules/ and
crates/lumap-app/src/editor/panels/steps/rules_ui.rs; UI tests in
crates/lumap-app/src/editor/ui_tests/hand_tests.rs and residents_tests.rs. Guide pages:
docs/interactive/zones-and-gestures.md and docs/interactive/hands.md. "Needs: 1 and 2" above
points at two items of the plan this was cut from and names no to-do: before starting, find what
they were (docs/plans/people-and-cameras.md) or treat it as needing nothing.

UI/UX, added to the screen above (which already covers empty, working, failing, colour, keyboard,
narrow window and a live show):
- Destructive: removing a row asks nothing but is one Undo.
- Blackout: a row whose action is "Blackout while held" must let go when the camera stops
  sending pictures (the failing state above says so); the B key and the bus always win over
  anything a camera triggers.
- The projector: the live picture, outlines and rings are editor UI and never reach the wall.
  *Hide lumap's own picture* is on by default.
- Phone remote: the list is shown read-only with what fired ("Open hand, just now") for the
  owner's role; teaching stays on the computer.
- Words to avoid on screen: gesture model, confidence, threshold, trigger, mapping.
- Guide: both pages above; CHANGELOG under Changed, with "People and hands moved to
  Interactive".

Split when taken (it is still large):
1. The rows as sentences, ties and automations in one list, in Interactive, with the old places
   linking to it.
2. The live picture with the outlines, and the "I see" line.
3. The teaching from any parameter's right-click menu shown where the person is: a window called
   beside `try_hand::window` in crates/lumap-app/src/editor/frame.rs (held by another crew on
   2026-12-22), so nobody has to go to the Camera card for it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-things-that-answer-people.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C5): hands-off-switch-while-live is the rule for a live show: no sign blacks out, goes or records unless the owner ticked it. One hold time for weighty things is to be chosen there (0.6 s here, 1.5 s in hold-here-touch-here) and cited by both.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C5 and D2: the hold for weighty signs is 1.5 s (hands-off-switch-while-live holds the one number, hold-here-touch-here draws the ring), and recording is no longer a thing a sign can do. In a show, no sign blacks out unless the owner ticked it. The example row 'held 0.6 s' in the table is an ordinary sign and was left.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C27: Interactive's first card is claimed twice: 'opens with the people, then the games' (game-launcher-screen) and 'first card, above the games' for People and hands (things-that-answer-people). Whoever lands second fits the first.

Note (2026-12-22, crew4-things-that-answer-people): Written 2026-12-22, not built or run: see docs/plans/untested/things-that-answer-people.md
