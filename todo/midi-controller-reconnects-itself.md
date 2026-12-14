---
id: midi-controller-reconnects-itself
title: A MIDI controller that is plugged in again reconnects by itself
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/steps/midi.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-session/src/state/control.rs]
depends: []
added: 2026-12-14
---
The MIDI ports are listed every few seconds, and a controller that is pulled out is said on the MIDI card, on the Perform bus (MIDI: unplugged) and in the check before going live. Plugging it in again still takes a click on Connect, because the open port is dead. Wanted: when the port that was open is missing from one listing and back in a later one, lumap opens it again by itself (in a live show too) and says so in the status line; a port the user disconnected by hand stays closed. Done looks like: a unit test with a scripted port lister (PanelState.midi_lister) that goes present, gone, present and ends with one reopen asked for, and a line in the manual's MIDI learn section.
