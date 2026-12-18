---
id: changes-by-hand-end-by-themselves
title: A change by hand lasts until the next part of the day and never stops the evening
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_presence.rs, crates/lumap-session/src/state/ambient_atmosphere.rs, docs/ambient/presence.md, crates/lumap-session/src/state/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient/presence.rs]
depends: []
added: 2026-12-15
---

What is wrong: **A touch of the brightness stops the day. Seen in code.**
- Moving *Ambient brightness*, pressing *On Now* or picking an atmosphere over a scene with hours
  starts a manual override that holds the scene at that hour (`ambient_presence.rs:208`,
  `ambient.rs:245, 437`, `ambient_atmosphere.rs:332`). It ends by itself only when the camera sees
  an empty room. Presence is off by default, so for most people it never ends. `docs/presence.md`
  says so; it is a bad default, not a slip. Smart thermostats do the opposite (see below).

The plan: Changes by hand that end by themselves.

**What:** A change by hand lasts until the next part of the day, and the clock never stops.
**Why the user would notice:** Dimming the wall at noon no longer means no evening.
**How:** The override keeps what was changed (brightness, scene or off) and an end: *Until
Evening* (the next change, the default), *For 2 hours* or *Until I say*. The time never freezes;
the pieces chosen at that moment are pinned instead. A bare touch of the brightness changes only
the brightness and pauses nothing else. The empty room still ends it early. Kept over a restart,
so a relaunch does not undo it.
**Files:** `session/state/ambient_presence.rs`; `state/ambient.rs`;
`panels/steps/ambient/presence.rs`; `docs/presence.md`.
**Needs:** `room-clock-never-stops`.
**Risk and fallback:** Parts that change soon after the touch: if the next one is under 30 min
away, hold to the one after.
**Done when:** A test that brightness set at 12:00 gives the Evening scene at 20:00 with no
camera. Visible: "Yours until Evening", with three choices.
**Size:** small. **Value:** 5. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/presence.md` -- already named in task; update behavior and examples to match final code.
  - `docs/ambient/atmospheres.md` -- saving and recalling room atmospheres.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-changes-by-hand-end-by-themselves.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
