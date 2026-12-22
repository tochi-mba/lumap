---
id: midi-map-by-touching
title: MIDI without the word MIDI: click a control, move a knob (values no longer jump)
status: open
priority: 3
area: control
files: [crates/lumap-core/src/midimap.rs, crates/lumap-session/src/state/control.rs, crates/lumap-control/src/midi.rs, crates/lumap-app/src/editor/panels/steps/midi.rs, crates/lumap-app/src/editor/panels/steps/control_menus.rs]
depends: []
added: 2026-12-15
---
**Part 1 is written (2026-12-22), not built or run**: see docs/plans/untested/midi-map-by-touching.md.
A fader waits until it meets the value, but one pulled down below a level of light dims it at once;
Escape stops learning, and a message that learns a control moves nothing. This to-do is what is left.

What is still wrong, read from the code: learning needs the word MIDI (the *MIDI* chips,
`midi_learn_button` in `panels/mod.rs`, *MIDI Learn* in `panels/param_menu.rs`) or a list on the card.
The first message is learned, so a trembling knob steals it (`handle_midi_event` in
`state/control_midi.rs`). A mapped row says "CC 7, channel 1" and learning ends with only "mapped".
One device only, and nothing is sent to it, so pads stay dark. An endless knob ("one up / one down") is
read as a place, and pitch bend, which some desks send from their faders, is ignored.

## What is left, each part one change

1. **Map mode.** *Map a control* on the controllers card. Every control that can be mapped gets a thin
   outline (signal); the status line says "Click something on the screen, then move a knob or press a
   pad". A click arms it: "Now move the control for Door brightness". Escape, or *Done*, leaves. Share
   the address the right-click menu knows (`param_menu`). Hover and spoken name gain "can be mapped",
   and mapped ones say what moves them. Off in a show, and it cannot be turned on there.
2. **A clear move and plain words.** Learn waits for 8 steps of a knob, or a press. The old mapping
   of that knob stays silent meanwhile, as now. "The second knob now moves Door brightness"
   instead of "mapped". Rows name the knob in words, with CC and channel under *Details*
   (`lumap_session::plain_words::address` gives the words for an address). A knob that is mapped
   already asks "This knob moves Master. Use it for Door brightness instead?". Forgetting every map
   asks first. Several existing tests learn from one message: they need a clear move then.
3. **Lights back.** Open the output of the same name through midir and send each mapped control its
   value when it changes, at most 30 a second; a colour table only for controllers we have tested. An
   input equal to what was sent within 50 ms is ignored, or a device that echoes makes a loop.
4. **Two or more devices.** The key gets a device slot (`MidiKey`, and `touch::Touch` with it).
5. **Starter maps** for common small controllers, plain TOML in `assets/midi/`, matched by port name:
   "Your controller is ready: the first fader is the master, the first pad is GO.", with *Use this map*
   and *No thanks*. Never forced.

6. **Pitch bend, endless knobs and "may jump".** Taken out of part 1 by the lead: they put something new
   in the show file, which an older lumap cannot read. All three together, in one change that has
   (a) a `SCHEMA_VERSION` bump, (b) a `migrate_N_to_N+1` arm in `project/migrate.rs`, and (c) a test
   with a literal old file. In the file: a `bend` kind of `MidiKey` (14 bits, so `MidiEvent::value`
   gets wider), and on a mapping how it follows: meets the value (usual), jumps to the fader, or an
   endless knob that moves the value a hundredth a click. A knob is known as endless when learning
   hears the same small step three times (1 or 127, 65 or 63). The code is in commit `fdbdefae`
   (`midimap.rs`, `midimap/touch.rs`), written and never compiled.

Always: Blackout from a pad works whatever else happens, and pulling a light down never waits. A MIDI
button may start a recording: it is a hand. A controller that is unplugged says so and its maps are kept. An old show opens unchanged.
"MIDI" is still found in the search (Ctrl+K) and the guide.

Done looks like: a UI test turns on *Map a control*, clicks a slider, feeds messages through
`handle_midi_event` and finds the map and its sentence; with a fake output device the master's light
follows a fade; a test for an echo within 50 ms.

## Docs & ADRs to update

- `docs/perform/control.md` ("MIDI learn"), new names in `docs/terms.json` or
  `docs/ordinary-names.txt`, `CHANGELOG.md`; then `cargo xtask docs`.

Note (2026-12-22, second-reader): Second reading, decided by the lead: a pull counts from 3 steps down, with no exception at the end of the travel, and a first message never acts. Left open: a single push 10 to 127 over a value of 0.5 lands on 1.0; a trembling fader on Master stops a timed Master fade; a pad's strength mapped as a fader still jumps; colours wait from both sides; a fader trembling at the top of a range that ends below a value that is not light still sets it; a controller that sends its buttons when plugged in can still press a Blackout switch or a GO.

Note (2026-12-22, worktree-agent-ac4484829b0e388da): Decided by the lead 2026-12-22, to build later: a controller that sends its buttons' state when it is plugged in must not press a mapped GO or Blackout. The rule: messages that arrive within half a second of the port opening are the controller's own report, not a hand, and are not acted on, for buttons and faders alike. Do not ignore "the first message of each button" instead: that first message may be the real first GO of the night.
