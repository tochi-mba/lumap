---
id: projector-really-off
title: In an empty room the projector itself rests, and comes back for people
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-sources/src/live_input/awake.rs]
depends: []
added: 2026-12-15
---

What is wrong: ***Dark* "to save the lamp" does not. Seen in code.**
- Dark is black pixels. `keep_awake` (`app/editor/live.rs:128`) holds the display on whenever a
  projector window is open, whatever presence says. A computer sending black is still a signal:
  Epson's [support page](https://epson.com/faq/SPT_V11H772020~faq-288265) says the projector will
  not go to sleep while one is present. The lamp runs all night in an empty room.

The plan: The projector really off.

**What:** In an empty room the projector rests, and comes back when someone is there.
**Why the user would notice:** Quiet, cool, and no lamp wasted overnight.
**How:** Three steps, each only if the one before it is there. (a) When Dark has lasted N minutes,
let go of the hold on the displays (`keep_awake`) so Windows can turn them off and the projector
sees no signal. (b) If the projector is on the network and the person turned it on, send PJLink's
power off and on, and ask its state. (c) Otherwise say so: "Dark, but the projector is still on".
Never switch more than once in 30 minutes, and never during a show. Watch with the camera how long
it takes to come back, and say it: "Ready in about 40 s".
**Files:** `app/editor/live.rs:keep_awake`; `sources/live_input/awake.rs`; new `control/pjlink.rs`
behind a trait with a fake; a row in Rig beside the projector.
**Needs:** `what-the-camera-should-see` (it must be sure the room is empty),
`night-gate-and-quiet-hours` (not on the list: done or renamed), `wall-says-what-and-why` (not on the list: done or renamed).
**Risk and fallback:** Windows may shuffle the windows when the display returns: the same display
search used at start puts them back. Some projectors answer PJLink badly: one failure turns it off
with a sentence. The address and password stay on this computer.
**Done when:** Tests against a fake projector: off once after N minutes, on at movement, never
twice in 30 min. On the rig: the lamp goes out and returns.
**Size:** medium. **Value:** 4. **Sure:** 3 (step a needs the rig; b depends on the projector).

Paths: `core`, `session`, `app`, `sources`, `vision` stand for crates/lumap-core/src and so on;
`state/` is crates/lumap-session/src/state/. Read from the code on 2026-12-15, not run: line
numbers may have moved.

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): `keep_awake` is in
`crates/lumap-app/src/editor/live.rs` (193 today, not 128); the hold itself is
`crates/lumap-sources/src/live_input/awake.rs`. No PJLink code exists (grep for `pjlink` finds
nothing): `crates/lumap-control/src/pjlink.rs` is new, behind a trait with a fake. Platform code
stays in the three places CLAUDE.md names.

UI/UX:
- Where: Rig, on the projector's row (the task's "a row in Rig beside the projector"), and the
  line about the wall in Ambient.
- Words. A switch: "Let the projector rest when the room is empty", with under it "After 10
  minutes of dark, lumap stops sending a picture so the projector can switch itself off. It
  comes back when someone walks in." The minutes are a labelled drag value (5 to 120).
- For a projector on the network, a second, separate choice the person must make: "Switch this
  projector off and on over the network" with fields "Address" and "Password", and a "Try it
  now" button that says what happened: "The projector answered: it is on" or "No answer from
  192.168.1.40. Check the address, and that network control is on in the projector's menu."
- What the person reads while it rests: "Resting. The projector is off." and on the way back
  "Waking the projector: ready in about 40 s". When it cannot be switched off: "Dark, but the
  projector is still on (it stays awake while a computer is plugged in)".
- Failures: one bad PJLink answer turns that choice off with the sentence above. Windows moves
  the windows when the display returns: they are put back by the display search used at start,
  and if that fails the wall line says so with one button that opens the projector window
  again (use the words `wall_says` in `crates/lumap-session/src/state/wall_says.rs` already has).
- Never during a show, never more than once in 30 minutes; a person can always wake it with
  "Wake now" on the row or any key in the editor.
- The address and password stay in this computer's settings, never in the show file; say so
  under the fields.
- Every control has an accessible name and is reachable by keyboard; state is said in words.
- Phone remote: the Home tab's status line carries "Resting"; waking from the phone is part of
  `remote-sofa-page`.
- Guide: `docs/ambient/power.md`, `docs/rig/projectors.md`; CHANGELOG line.

Done looks like, by the real way in: the fake-projector tests in the task (off once after N
minutes, on at movement, never twice in 30 min, never live), plus a UI test that ticks the
switch, runs the clock forward with presence Dark and reads "Resting" on the row, and a test
that going live while resting wakes it first.

Split when taken: 1. step (a), letting go of the hold, with the switch and the words; 2. step
(b), PJLink behind a trait with a fake; 3. the try on the rig (does the lamp go out).

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/presence.md` -- presence detection and timed manual override rules.
  - `docs/ambient/room-lamp.md` -- Room Lamp behavior.
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-projector-really-off.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
