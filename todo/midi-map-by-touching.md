---
id: midi-map-by-touching
title: MIDI without the word MIDI: click a control, move a knob, and no value jumps
status: open
priority: 3
area: remote
files: [crates/lumap-core/src/midimap.rs, crates/lumap-session/src/state/control.rs, crates/lumap-control/src/midi.rs, crates/lumap-app/src/editor/panels/steps/midi.rs, crates/lumap-app/src/editor/panels/steps/control_menus.rs]
depends: []
added: 2026-12-15
---

What is wrong: **MIDI knobs jump, and common hardware does not work.** Seen in code. Touch a fader
that stands elsewhere than the value and the wall jumps (`midimap.rs:translate` sets the value as
it comes). Endless knobs that send "one up / one down" are read as positions, so a click to the
right throws the value to one end. Pitch bend, which some desks use for faders, is ignored
(`midimap.rs:parse`, 40-67). Learn takes the first message that arrives (`control.rs:444`), so a
trembling knob steals it. One device only, and nothing is sent to it, so pads stay dark. *Fix*:
this task.

The plan: MIDI without the word MIDI.

What: plug in a controller and lumap says "Your controller is ready: the first fader is the
master, the first pad is GO." To change it, press **Map a control**, click anything on lumap's
screen, move anything on the controller. Pads light up. Why the user would notice: it works in the
first minute, and no value jumps when a fader is touched. How: (a) *Map mode*: while on, every
widget that has a parameter address gets a thin accent outline and a click arms learn for it. The
right-click menu already knows the address, so share its helper. Learn waits for a clear move: 8
steps of a knob, or a press. (b) *Pick-up*: keep the last value per control; a fader does nothing
until it has passed the current value, and the card shows "move up to meet 60 %". Default on for
faders; off per control. (c) *Endless knobs*: `MidiMode::Turn` with steps; found during learn when
values cluster near 1 and 127 or near 64. (d) Pitch bend as a 14-bit `MidiKey`. (e) *Lights back*:
open the output with the same name through midir and send each mapped note or control its value
when it changes, at most 30 a second; a colour table only for controllers we have tested. (f) Two
or more devices: the key gets a device slot. (g) Starter maps for common small controllers as
plain TOML in `assets/midi/`, matched by port name and offered, never forced. Files:
`crates/lumap-core/src/midimap.rs`, `crates/lumap-control/src/midi.rs`, `state/control.rs`,
`panels/steps/{midi,control_menus}.rs`. Needs: `remote-taps-land-and-say-so` for speed. Old files
load as they are (optional fields). Risk and fallback: a light loop when a device echoes what it
gets: ignore an input equal to what was sent within 50 ms. Done when: tests cover pick-up from
both sides, an endless knob, and an echo; with a fake device the master's light follows a fade.
Size: large; (b), (c) and (d) alone are small. Value 4. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): From the audit of every control: the two messages a person sees hold raw addresses, 'move a control to map it to /surface/logo/opacity' and 'forgot the control for /show/master' (state/control.rs:409,435), and while opacity waits for a fader there is no way out beside the button (surface_precise.rs:88). The function from address to words is in controls-hands-and-lamps; use it here too.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-midi-map-by-touching.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
