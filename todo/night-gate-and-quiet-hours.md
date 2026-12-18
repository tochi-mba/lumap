---
id: night-gate-and-quiet-hours
title: Quiet hours: everything bright or loud asks first whether it may, and how bright
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/helpers.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/follow_run.rs, crates/lumap-session/src/state/rules.rs, crates/lumap-session/src/state/notify.rs, crates/lumap-session/src/state/ambient.rs]
depends: []
added: 2026-12-15
---

What is wrong: **Flashes, toasts and notices ignore night and an empty room. Seen in code.**
- A rule's flash is added at full strength after the scene is dimmed (`helpers.rs:92-111`), the
  toast is painted after everything (`outputs.rs:434-445`), and only a blackout stops either.
  There are no quiet hours anywhere in the app.

The plan: The night gate.

**What:** One question that everything bright or loud must ask first: may I, now, and how bright?
**Why the user would notice:** Nothing white, flashing or loud at three in the morning.
**How:** `room_allows(kind, moment) -> level 0..1`, pure, in core. Kinds: white check, flash,
toast, notice, lamp flash, sound. The moment holds blackout, presence, quiet hours, how bright the
wall is now and whether a show runs. Rules: a white check is never allowed in a blackout, in
Resting or Dark, or in quiet hours. In quiet hours flashes and toasts are held to about the
brightness already on the wall, with a small floor, and sounds are off. One exception the person
picks, such as the doorbell. Quiet hours are on from 23:00 to 7:00 at first, as one line with two
times. Every place that lights or sounds asks it.
**Files:** new `core/quiet.rs`; `app/editor/follow_run.rs`; `session/helpers.rs`;
`session/state/{rules,notify,ambient}.rs`; `app/editor/outputs.rs`; a row in the Ambient panel.
**Needs:** `room-clock-never-stops`.
**Risk and fallback:** Somebody has a party at 1 am: a running show and On Now both lift it, and
the wall line (4) says "Quiet until 7:00" with a button to lift it for tonight.
**Done when:** A table test of kinds by moments. A test that a whole simulated night in a dark
room draws no frame brighter than the scene. Visible: the quiet line.
**Size:** medium. **Value:** 5. **Sure:** 5.

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-night-gate-and-quiet-hours.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
