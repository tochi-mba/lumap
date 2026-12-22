---
id: nobody-means-nobody
title: Presence asks every camera, and 'I cannot see' never counts as empty
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/presence.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: [somebody-not-something]
added: 2026-12-15
---

The plan: Nobody means nobody.

**What:** Presence from all cameras, where "I cannot see" never counts as "empty".
**Why the user would notice:** The room does not go dark on people on the sofa, and does rest when
they have gone.
**How:** each camera says *somebody*, *nobody* or *cannot see* (stuck, black, carried, too dark,
most cells differ). One *somebody* is enough. *Nobody* needs at least one camera that can judge,
and no camera whose last word was *somebody* and which has gone blind since: that state is held,
with the words "Last seen 4 min ago. The phone's picture has stopped." Held for an hour, then the
clock takes over. Somebody last seen in the middle of a view, not at its edge or a door, gets
twice the quiet time. People who stay inside one small rectangle for ever are a television or a
poster: ignored, and shown as *Ignored here* with a way back. The user can draw *Ignore this* too.
Pets: not people; a switch *Pets count too*.
**Files:** `core/presence.rs` (a *cannot see* state), `session/state/ambient_presence.rs`,
`session/eyes.rs`, `panels/steps/ambient/presence.rs`.
**Needs:** `what-the-camera-should-see` (done), `position-check-stops-flashing-the-room` (pause instead
of reset), `somebody-not-something`.
**Risk and fallback:** Never rests because one camera is wrong: the card names the camera that
says *somebody* and where.
**Done when:** tests: sofa camera *somebody* and wall camera *nobody* stays awake; sofa camera
stuck holds; a drawn television for an hour still rests.
**Size:** small. **Value** 5. **Sure** 5.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

## Added 2026-12-22 (todo review: as the code stands, UI/UX, done; read from the code, not run)

As the code stands. `PresenceState` in `crates/lumap-core/src/presence.rs` has `Active`,
`Greeting`, `Resting` and `Dark`, and no "cannot see" state of its own. The presence card
(`crates/lumap-app/src/editor/panels/steps/ambient/presence.rs`) already shows "Presence:
Cannot see" with "Camera view is too dark or unavailable to judge presence; holding the last
state." for the one camera, so part of the idea is there for one eye. "Ignored here", "Pets
count too" and "Last seen ..." are not found by grep. `crates/lumap-session/src/eyes/` is a
folder (`mod.rs`, `trust.rs`), not `eyes.rs`. `what-the-camera-should-see` and
`position-check-stops-flashing-the-room` are no longer on the list.

UI/UX.
- Where: Ambient workspace, the presence card.
- One line says what lumap believes and why, in a person's words: "Somebody is here (the
  sofa camera sees them)", "Nobody is here", or "Last seen 4 min ago. The phone's picture
  has stopped." The last is the held state; after an hour the clock takes over and the card
  says so.
- When the room will not rest because one camera keeps saying somebody, the card names the
  camera and where ("The desk camera sees somebody by the window") with "Ignore this" beside
  it, so a television or a poster can be dealt with in one press.
- "Ignored here" places are drawn on that camera's picture with a way back ("Stop ignoring");
  a person can also draw one. Removing one is an undo step.
- The switch "Pets count too", off at first.
- Nothing about a person is kept or shown beyond "somebody"; no pictures are stored.
- During a show presence does not drive the wall; the card says "Paused while the show
  runs". Blackout is untouched.
- The state is words, not a coloured dot alone; the ignore rectangles can be made and
  removed by keyboard.
- Phone remote: the Room role's page shows the same one line if it shows presence today;
  nothing more.
- Words to update: `docs/ambient/presence.md`, `docs/ambient/room-switch.md`,
  `docs/plans/people-and-cameras.md`, `docs/reference/troubleshooting.md` ("The room goes
  dark while we are on the sofa" and "The room never rests"), `CHANGELOG.md`.

Done looks like: the three tests named above, driven through the editor with two fake
cameras (sofa somebody and wall nobody stays awake; the sofa camera stuck holds; a drawn
television for an hour still rests), and a UI test that reads the held sentence on the card
and presses "Ignore this".

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-nobody-means-nobody.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
