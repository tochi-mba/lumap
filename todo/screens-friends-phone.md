---
id: screens-friends-phone
title: Idea: a friend's phone or laptop on the wall, without a cable
status: open
priority: 3
area: media
files: [crates/lumap-app/src/editor/panels/steps/content.rs, docs/design/media.md, crates/lumap-sources/src/live_input/os.rs]
depends: []
added: 2026-12-15
---

An idea, not asked for. Somebody wants to show holiday photos. Windows can receive another screen
over Wi-Fi (Miracast) in its own optional app, *Wireless Display*
(https://support.microsoft.com/topic/5af9f371-c704-1c7f-8f0d-fa607551d09c). lumap then only has to
show that window.

What: in the picker, *A friend's phone or laptop*. If the app is there, **Start receiving** opens
it, lumap waits for its window and puts it on the chosen surface. If not: three numbered steps to
add it, with a button that opens Windows' settings page. lumap changes no setting itself.

Say plainly, before starting: "Works with Windows laptops and with phones that can cast to Miracast.
Not with an iPhone." Which Android makers leave it out must be checked first. A receiver for an
iPhone (AirPlay) would need another program and its own licence check: not part of this.

Edges:
- This laptop's Wi-Fi cannot do it: Windows says so in its app; say it in lumap too.
- The Wi-Fi may stutter meanwhile (a guess): warn when a camera is on Wi-Fi.
- The friend stops: the surface fades to black and gets its old look back after ten seconds.
- It starts covered, and **Take off** also closes the receiver.

Done when: tried once with a real phone and a real laptop, with the camera running, and the guide
says what worked.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

The picker: `crates/lumap-app/src/editor/panels/steps/screens_picker.rs`. Finding and capturing a window: `crates/lumap-sources/src/live_input/screens/`. Opening Windows' own app or settings page is platform code: `crates/lumap-sources/src/live_input/os.rs` holds such launchers. "A friend's phone or laptop" is not found by grep: new.

## UI/UX (beyond what the task already words)

- Where: the screen picker, a tile *A friend's phone or laptop*, under the windows and displays.
- The three steps when the app is missing are numbered text with one button, *Open Windows settings*; lumap says "lumap changes nothing in Windows itself."
- While waiting: "Waiting for your friend to connect. On their phone: Cast or Smart View, then choose this computer's name (NAME)." with *Stop waiting*. Show the computer's name, since that is what they must pick.
- It starts covered: the friend's screen is not on the wall until the host presses *Show it*. Say so: "Connected. Nothing is on the wall yet." *Show it* / *Take off*.
- Failures with a next step: this computer's Wi-Fi cannot receive: "This computer cannot receive a screen over Wi-Fi. A cable (HDMI capture) or a shared window is the other way."; nobody connects in 2 minutes: stop waiting and say so.
- Accessible names for the tile and each button; all by keyboard.
- Live show: starting to receive is allowed, showing it is the host's press; blackout and *Cover* work on it like on any screen. Phone remote: the host page may *Cover* it; a guest may not start it.
- Privacy: a friend's notifications will show. Say it before *Show it*: "Whatever is on their screen will be on the wall, messages too."
- Guide: `docs/design/screens.md` (what worked, with which phones). CHANGELOG under Added.

## Done looks like

A test with a fake window that appears after "Start receiving" lands covered on the chosen surface and *Take off* closes the receiver; a UI test for the missing-app steps; and the real try (a phone and a laptop, the camera running) as a try-out card in `tryout/`, since it cannot be claimed from here.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/media.md` -- already named in task; update behavior and examples to match final code.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-friends-phone.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
