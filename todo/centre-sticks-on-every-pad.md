---
id: centre-sticks-on-every-pad
title: Centre sticks on each controller card, and forget a bad centre
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/panels/steps/pads_ui.rs, crates/lumap-session/src/state/stick_rest.rs, crates/lumap-session/src/settings.rs]
depends: []
added: 2026-12-14
---
Centre sticks (controller card, gamepad_ui.rs sticks_row; Editor::centre_sticks in lumap-session state/stick_rest.rs) only measures Player 1. With several controllers (the room-lamp pad, a show remote) a worn stick on another pad still drifts: its rules and room effects see the rest. Rests are kept per pad id in settings.toml [stick_rests]; a pad known only by its XInput slot is keyed slot:N, so a different pad plugged into that slot inherits the old rest, and there is no way to clear one. Wanted: on each device card in pads_ui.rs a small 'Centre Pad N (...)' button (unique label per pad) that starts the same RestSampler on that pad's id, the stored rest shown muted (rest LX +0.00 LY +0.15), and a 'Forget centre of Pad N' that removes the entry (the app saves settings when StickCare.rests changes, mod.rs persist_settings). Generalise Editor::centre_sticks_at to take a pad id. Done: a session test that centres pad 2 while pad 1 plays and a UI test that Forget removes the entry.
