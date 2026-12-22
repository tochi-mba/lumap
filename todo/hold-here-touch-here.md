---
id: hold-here-touch-here
title: Buttons of light on the wall: hold a hand on one, or touch it
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs]
depends: [things-that-answer-people]
added: 2026-12-15
---
The plan: Hold here, then touch here.

**What:** Buttons of light on the wall. First: hold your hand on one while a ring fills. Then,
where it can be trusted: touch.
**Why the user would notice:** The wall has buttons. No app, no phone, no teaching.
**How:**
- **Hold here.** A surface or a pin becomes a button with an icon and an action. Something
  covering more than a quarter of it (`what-the-camera-should-see`) starts a ring after 150 ms
  that fills in 0.8 s; 1.5 s for weighty things. lumap's own clock draws the ring, so it runs
  smoothly although the camera is late; when the camera later says the hand left, it runs back.
  After firing, the hand must leave before it can fire again. Place: at least 12 cm wide, at hand
  height, taken from the scan's sizes. With a late camera the ring also starts late, so the button
  says *Hold* from the beginning.
- **Touch here.** When covered, and the camera's delay is under 400 ms, change the button's colour
  for one or two pictures and compare. Covered cells that did *not* change are shadow; little
  shadow means touching. Ask for the same answer twice. The scan gives each button its size and
  slope, so the limit is worked out per button; VIRTOS used 8 % of an 8 to 12 cm button as its
  limit.
- With a slower camera, touch is not offered. The card says: "This camera is 1.6 s behind. Hold
  works; touch needs a quicker camera."
**Files:** new `vision/wall_button.rs` (pure); `session/vision.rs`; a button kind for surfaces or
pins in `core/project`; the card of `things-that-answer-people`.
**Needs:** `what-the-camera-should-see` (done), a scan, and the camera standing well to one side of the
projector, or the shadow hides behind the hand. The scan knows whether it does.
**Risk and fallback:** In a dark room the published method failed for 6 to 19 % of touches;
holding is always there as well. Dark or patterned walls: hold only.
**Done when:** Tests with drawn hands and shadows at 0, 2 and 5 cm from a wall: only 0 is a touch;
one hold is one press at delays of 0.1 and 2 s. Visible: a light switch made of light.
**Size:** large. **Value:** 4. **Sure:** hold 4, touch 2.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on.
Read from the code on 2026-12-15, not run: line numbers may have moved.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** crates/lumap-session/src/vision.rs (the camera's worker); `wall_button.rs` does not exist. `what-the-camera-should-see` is no longer on the list; crates/lumap-vision/src/expect.rs looks like its result: read it before starting. The card comes from todo/things-that-answer-people.md, which is still open.

**On the wall:** a soft-edged disc of light at least 12 cm wide with a plain icon (a lamp, a note, a moon) and the word "Hold" under it. A hand on it: a ring runs round the edge and closes in 0.8 s, the disc swells once and the thing happens. It never flashes; a press is one swell over a quarter of a second. With nobody near it rests at a low glow. It ends when the button is removed or the show ends.

**UI/UX:**
- Making one: Interactive workspace, the card of things-that-answer-people: "Add a button of light", then pick a surface or a pin, an icon and what it does. The same from a surface's menu: "Make this a button".
- Words: on the wall "Hold" (and "Touch" only where touch is offered). On the card: "Hold a hand on it until the ring closes". For weighty things (Blackout, stop the show): the ring takes 1.5 s and the card says so.
- Too small or too high: "This button is 8 cm wide. Make it at least 12 cm so a hand can find it." with the size from the scan.
- Slow camera: "This camera is 1.6 s behind. Hold works; touch needs a quicker camera." Touch is then not offered at all, not offered greyed with no reason.
- No camera or camera off: the button is drawn dim with a small crossed-out hand, and the card says "The camera is off, so buttons of light do not answer" with **Turn the camera on again**.
- Every button of light also has an ordinary button on the card and on the phone remote that does the same, so nobody needs the camera to switch the lamp.
- Undo removes a button; deleting one asks nothing (undo is enough).
- Live show: buttons are part of the show's picture. A button may not black out or record unless the owner ticked it (todo/hands-off-switch-while-live.md); the Hands switch turns buttons off too.
- Spoken names on the card: "Button of light: lamp, on the door".

**Safety:** no flashing; the colour change that tests for touch lasts one or two frames and is small (it must not read as a flash: under three a second and under a tenth of the level); never full white; buttons sit at hand height on a wall, so the light is not aimed at eyes.

**Frame time:** drawing is a disc and a ring. The reading runs on the camera's worker. 8 ms a frame, measured with ten buttons up.

**Done looks like, besides the tests above:** a UI test makes a button from the card, covers it with a fake hand through the real camera path and sees its action fire once; the too-small and slow-camera words are read by a test; docs/interactive/zones-and-gestures.md; CHANGELOG.md. A reviewer who did not write it (show mode).

**Split when taken:**
1. `wall_button.rs`: hold, with the ring's clock and the late camera (pure; one hold is one press at 0.1 and 2 s).
2. The button kind in the project, its drawing, the card and the phone's twin button.
3. Touch, where the camera is quick enough (the shadow test at 0, 2 and 5 cm).

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22 (list audit C5): see hands-off-switch-while-live for what a hand may do in a live show and the one hold time for weighty things.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit C5 settled: 0.8 s, and 1.5 s for weighty things, are the hold times everywhere (hands-off-switch-while-live states it); a hand never starts a recording (D2).
