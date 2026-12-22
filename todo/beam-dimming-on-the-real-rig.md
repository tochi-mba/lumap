---
id: beam-dimming-on-the-real-rig
title: Beam dimming keeps real people out of the light, checked in a real room
status: open
priority: 2
area: vision
files: [docs/presence.md, crates/lumap-session/src/beam.rs, docs/rig/beam-dimming.md]
depends: [somebody-is-in-the-light]
added: 2026-12-15
---
Beam dimming (crates/lumap-session/src/beam.rs) was written and tested with made-up pictures only. Needs the rig and a person: a second camera scanned with the projector, the show playing, somebody walking into the beam, standing still in it, and leaving. Check that they go dark, how long after they step in (the camera's lag adds to it), that an empty room is never dimmed by the show's own changes or by daylight, and that unplugging the camera takes the whole picture to 30 % with the card saying so (not black: the rule is item 8 of somebody-is-in-the-light), and stops any face following at once. Tune the thresholds at the top of beam.rs if needed. Done: the measured delay and what was tuned are in docs/presence.md, which says today that it was not tried on people.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/beam.rs`; the numbers to tune are
at its top (`STALE` 1 s, `HOLD` 3.0, `HOLD_MAX` 30.0, `RELAPSE` 2.0, `LAG_SLACK` 0.35,
`LAG_UNKNOWN` 1.5); the card is `crates/lumap-app/src/editor/panels/steps/beam_ui.rs`; the
guide is `docs/rig/beam-dimming.md`, which says at line 49 that it was tested with made-up
pictures only. `docs/presence.md` also exists. There is no beam card in `tryout/` yet.

This is a check on the real rig with a real person. An agent cannot do it: it writes the
try-out card and the owner (or somebody in the room) does the steps. Operating the
projector is the owner's to allow each time.

Done looks like:
- `tryout/beam-dimming-on-the-real-rig.md` lists the steps one by one (second camera
  scanned with the projector; show playing; walk in, stand still 30 s, leave; empty room
  through a bright and a dark scene; daylight on and off; unplug the camera) and what to
  write down for each.
- The measured delay from stepping in to dark, in seconds, with which camera, is in
  `docs/rig/beam-dimming.md`, and line 49 is replaced by what was found.
- Any threshold changed has its old and new value in the commit, and the made-up-picture
  tests still pass. If a fault is found that tuning does not cure, it becomes a task.

UI/UX to look at while there (write what was seen on the card):
- Does the card say, in words a person understands, that the light is off where they stand
  and why? Does it say when it cannot protect ("The camera stopped, so lumap cannot see
  people. The picture is dimmed to be gentle.": the words of somebody-is-in-the-light)?
- Is the edge of the dark patch calm, or does it flicker at a person's outline? Flicker
  faster than 3 times a second is a fault, not a tuning matter.
- Does Blackout still work while dimming is active, and does the show carry on by itself
  once the person leaves?
- Safety is the point of this feature: the person in the beam must not have light in their
  eyes for longer than the measured delay. If the delay is over 1 s with the owner's
  camera, say so plainly in the guide.

No change in the app is expected. Docs: `docs/rig/beam-dimming.md`; CHANGELOG only if a
threshold changed.

## Docs & ADRs to update

- User documentation pages:
  - `docs/presence.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/beam-dimming.md` -- projector beam dimming behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: camera lost is tested as 30 % and a card, not black (D1, owned by somebody-is-in-the-light item 8); the check and the card's words were changed to that.
