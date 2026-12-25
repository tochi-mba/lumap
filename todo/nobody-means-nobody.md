---
id: nobody-means-nobody
title: Presence asks every camera, so a sofa camera and a wall camera both have a say
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/presence.rs, crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-session/src/state/presence_gap.rs, crates/lumap-app/src/editor/watching.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: []
added: 2026-12-15
---

What is left of the plan "Nobody means nobody", checked against the code on 2026-12-22.

**Done already, for one camera.** "I cannot see" never counts as "empty": a picture too dark to
judge and pictures that stop both hold presence, the empty minutes and an override's wait
(`feed_presence`, `presence_gap.rs`), a busy camera pauses instead of resetting, and the card says
"Last seen 4 min ago. The camera's picture has stopped." (`Editor::presence_held_line`). The
plan's "held for an hour, then the clock takes over" became: after 30 seconds without pictures
(`GONE_SECS`) the scene is drawn as it is set, and presence holds what it knew. A picture that is
only too dark is held for as long as it is dark.

**What is missing.** Presence reads one camera. `watch_vision` in
`crates/lumap-app/src/editor/watching.rs` takes the first people camera (`people_camera()`), and
the wall's camera is not asked for presence at all while there is one. A people camera that is
stuck is a gap although the wall's camera can see somebody walk past.

**How:** each camera says *somebody*, *nobody* or *cannot see* (stuck, black, carried, too dark).
One *somebody* is enough. *Nobody* needs at least one camera that can judge, and no camera whose
last word was *somebody* and which has gone blind since: that state is held. Keep the vote pure in
`core/presence.rs` with a gap per camera; `feed_presence` takes the readings with their camera
names; `watching.rs` asks every camera whose `Trust::presence` (`session/src/eyes/trust.rs`) is
true. An action camera is never spent on it. More cameras mean more workers: at most what is
already open.

**Also here:** somebody last seen in the middle of a view, not at its edge, gets twice the quiet
time (`PresenceFlow::last_pos` is there and unused for this). Say so beside *Rest after quiet*,
which would otherwise be untrue, and leave the empty minutes the rules hear as real minutes.

**UI/UX.** The presence card's one line names the camera: "Somebody is here (the sofa camera sees
them)", "Nobody is here", or the held line with the camera's own name. During a show it says
"Paused while the show runs". The phone remote's Room tab shows the same held line (today it only
shows the state). Nothing about a person is kept beyond "somebody". Blackout is untouched.

**Not here:** `presence-ignore-a-place` (a drawn place that does not count) and
`presence-people-not-pets` (needs the person finder).

**Done when:** driven through the app's own path with two fake cameras: sofa *somebody* and wall
*nobody* stays awake; the sofa camera stuck after *somebody* holds while the wall says *nobody*; a
stuck sofa camera does not stop the wall camera from waking the room; a UI test reads the camera's
name on the card.
**Size:** medium.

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
