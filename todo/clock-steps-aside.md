---
id: clock-steps-aside
title: A clock that somebody stands in front of shows itself beside them, then goes home
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/companion_runtime.rs]
depends: [shadow-body-or-only-dark]
added: 2026-12-15
---

The plan: The clock steps aside.

**What:** A clock, timer or message that somebody blocks fades and shows on the nearest free
place, then comes back.
**Why the user would notice:** You can read the time with a friend standing in front of it.
**How:** every piece says how it feels about people: *keep it readable* (clock, timer, message,
now playing), *stay* (a look on a door, anything mapped to a thing), *shadows welcome*. For
readable ones take the share of its pixels in shadow or behind a body, averaged over 2 s. Over 25
% for 2 s: fade out, find the best free spot with the companion's own map
(`companion.safe_map.resolve`), show it there, smaller if need be. Back when its home was free for
10 s. At most one move in 20 s. A message being read is never moved twice. No free place: stay, at
full light.
**Files:** new `session/state/step_aside.rs`; `state/companion_runtime.rs` (share the map);
`core/project` (the choice, default by kind); the piece's inspector.
**Needs:** a scan and `shadow-body-or-only-dark`. Works with the slow phone, because people stand
for minutes.
**Risk and fallback:** Restless wall: the limits above, a switch *Steps aside*, and nothing moves
in a running show unless the cue says so.
**Done when:** a test covers 30 % of a clock for 3 s: one move, one return; a passer-by causes
none.
**Size:** medium. **Value** 4. **Sure** 4.

Paths: `app/`, `session/`, `vision/`, `core/`, `sources/` stand for crates/lumap-app/src/ and so
on. Read from the code on 2026-12-15. The numbers come from a drawn room in a script (a flat wall,
a projector 3 m away, people made of ellipsoids), not from the rig. The table of every situation
and the sums behind this are in docs/plans/people-and-cameras.md.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-session/src/state/companion_runtime.rs`
(reads `presence.seeing_someone` and a person's place); the companion's safe map is used in
`crates/lumap-app/src/editor/lab/images/mod.rs` and the companion's own code (grep
`safe_map`); clocks are `crates/lumap-sources/src/timepiece/`; ambient pieces and their
inspectors are `panels/steps/ambient_widget_inspector.rs` and `ambient_inspectors.rs`.
`step_aside.rs` does not exist yet.

On a real wall: a friend stands in front of the clock. After two seconds the clock fades
out over half a second and fades in on the free wall beside them, a little smaller. Ten
seconds after they leave, it fades back home. It never slides, never jumps, never flashes.

Done looks like, added: the test in "Done when" drives a made shadow through the session's
frame step. More: no free place means it stays and is drawn at full light; at most one move
in 20 s whatever the shadow does; a camera gap (no pictures) causes no move; in a running
show nothing moves unless the cue says so. A UI test in `ui_tests/ambient_widget_tests.rs`
finds the switch by name and turns it off.

UI/UX:
- Where: the piece's own settings in Ambient (its settings button), a switch *Steps aside
  when somebody stands in front*, on by default for clocks, timers, messages and now
  playing; not shown for things mapped to an object.
- Under it, the other two choices in plain words for pieces that have them: "Stays put",
  "Shadows are welcome".
- With no camera or no scan the switch is there, greyed, with the reason and the step:
  "Needs a camera that sees the wall" and a button to Rig.
- The card says what it is doing while it does it: "Showing beside you. Goes home when the
  way is clear."
- A person who hates it turns it off in one click; the piece goes home at once.
- Calm rules, tested: both fades at least 0.4 s, never brighter in the new place than at
  home, never onto a face (the companion's keep-out zones are respected), never onto a
  window or mirror the scan marked.
- Blackout hides it in both places. Nothing of the editor is on the wall.
- Frame time: the share in shadow is read from the shadow report that already exists; the
  search for a free place runs at most once a move, off the frame loop.
- Docs: `docs/ambient/pieces.md`, `docs/design/clocks.md`; CHANGELOG.

Size: medium, one change once `shadow-body-or-only-dark` is in.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/people-and-cameras.md` -- already named in task; update behavior and examples to match final code.
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
