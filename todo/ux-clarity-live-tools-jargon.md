---
id: ux-clarity-live-tools-jargon
title: Live tools and settings: explain or hide protocol jargon (OSC, Spout, Stage Kit, Power mode)
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/steps/companion_ui.rs]
depends: []
added: 2026-12-13
---
controllers.rs: "Listen", "Stop OSC", "Accept OSC from other devices on LAN" and "Apply feedback" assume OSC knowledge. Group them under "Control from other apps (OSC)" with a one-line explanation, a status line ("Listening on port 9000, 3 messages received") and a copyable example address. MIDI: show the port state and a "move a knob to test" indicator. game.rs: "Enable Spout receiver", "Export Stage Kit..." and "Stream camera events over OSC" need plain descriptions and should move under an "For game developers" section shown in Studio mode. settings.rs: "Power mode" needs a description of each option. companion_ui.rs: 10+ unrelated checkboxes in one column; group them into Where it goes / What it avoids / Voice, with defaults that work. Coordinate with overhaul-p6-wall-residents-companion and overhaul-p7-perform-console-livelock (cue button naming: "Store this look" vs "Update cue" vs "Update with the live look").

Source: UI/UX clarity audit 2026-12-13 (scan/setup and show/live panels, user screenshots).
