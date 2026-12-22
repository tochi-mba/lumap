---
id: midi-map-by-touching
title: MIDI without the word MIDI: click a control, move a knob, and no value jumps
status: open
priority: 3
area: control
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
`panels/steps/{midi,control_menus}.rs`. Needs: `remote-taps-land-and-say-so` (done) for speed. Old files
load as they are (optional fields). Risk and fallback: a light loop when a device echoes what it
gets: ignore an input equal to what was sent within 50 ms. Done when: tests cover pick-up from
both sides, an endless knob, and an echo; with a fake device the master's light follows a fade.
Size: large; (b), (c) and (d) alone are small. Value 4. Sure 4.

Paths: `web/` is crates/lumap-control/src/web/, `assets/` is crates/lumap-control/assets/,
`state/` is crates/lumap-session/src/state/, `lab/` is crates/lumap-app/src/editor/lab/. Read from
the code on 2026-12-15, not run: line numbers may have moved.

Note (2026-12-15, every-control): From the audit of every control: the two messages a person sees hold raw addresses, 'move a control to map it to /surface/logo/opacity' and 'forgot the control for /show/master' (state/control.rs:409,435), and while opacity waits for a fader there is no way out beside the button (surface_precise.rs:88). The function from address to words is in controls-hands-and-lamps; use it here too.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done, split; read from the code, not run)

Where it lives, checked by grep. `parse` and `translate` are in
`crates/lumap-core/src/midimap.rs`; `MidiMode` there has `Fader`, `Button` and `Switch` and
no `Turn`, and there is no pitch bend key. The listener is `crates/lumap-control/src/midi.rs`,
the learn state in `crates/lumap-session/src/state/control.rs` and `control_midi.rs`, the
card in `crates/lumap-app/src/editor/panels/steps/midi.rs` (its words today: "Waiting for a
control", "Controller heard", "Forget ...") and `control_menus.rs`. "Map a control" is not in
the code. `remote-taps-land-and-say-so` and `controls-hands-and-lamps` are no longer on the
list, so the function from an address to words that the note asks for must be found (grep
the right-click parameter menu, `crates/lumap-app/src/editor/panels/param_menu.rs`) or
written here.

UI/UX.
- The word MIDI is not on the screen where a plain word does: "controller", "knob", "fader",
  "pad". An expert still finds "MIDI" in the search (Ctrl+K) and in the guide.
- Plugging one in says, once, on the status line and on the card: "Your controller is ready:
  the first fader is the master, the first pad is GO." only when a starter map matched, and
  "Use this map" / "No thanks" beside it. Never forced.
- "Map a control" on the controllers card turns map mode on. Every control that can be
  mapped gets a thin outline; the status line says "Click something on the screen, then move
  a knob or press a pad". A click arms it: "Now move the control for Door brightness". A
  clear move (8 steps, or a press) maps it: "The second knob now moves Door brightness".
  Escape, or "Done", leaves map mode; there is always a way out besides the button.
- Messages name things in words, never raw addresses: "Door brightness", not
  `/surface/door/opacity`. The address is on hover, for the expert.
- Pick-up: a fader that stands elsewhere does nothing until it passes the value, and the
  card says "Move the fader up to meet 60 %". Per control it can be turned off ("Jump to
  the fader at once").
- Mistakes: a trembling knob no longer steals the learn (the clear-move rule); mapping a
  control that is already mapped asks "This knob moves Master. Use it for Door brightness
  instead?"; a controller unplugged says so and its maps are kept.
- "Forget" is undoable; forgetting every map asks first.
- During a show, map mode is off and cannot be turned on; mapped controls work, and blackout
  from a pad works whatever else is happening.
- The outline in map mode is not the only sign: each mappable control's hover and spoken name
  gain "can be mapped", and mapped ones say what moves them.
- Pads light up to show state where the controller is one lumap has a colour table for;
  otherwise on and off only.
- Phone remote: nothing new.
- Words to update: `docs/rig/controllers.md` and `docs/perform/control.md`, new names in
  `docs/terms.json`, `CHANGELOG.md`. (The Docs list below names the phone remote page, which
  this does not touch.)

Done looks like: core tests for pick-up from both sides, an endless knob, pitch bend and an
echo within 50 ms; a UI test turns on "Map a control", clicks a slider, feeds a fake
controller's messages and finds the map and its sentence; an old show file with maps opens
unchanged; with a fake output device the master's light follows a fade.

Split when taken (the to-do says large, and that b, c and d alone are small).
1. Pick-up, endless knobs and pitch bend in `midimap.rs`, with the card's "move up to meet"
   line.
2. Map mode, the clear-move rule and messages in words.
3. Lights back to the controller.
4. Two or more devices.
5. Starter maps and the "ready" sentence.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/phone-remote.md` -- phone remote controls, guest permissions, and offline/HTTPS behavior.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-midi-map-by-touching.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
