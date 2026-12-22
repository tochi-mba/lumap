---
id: deferred-to-shell-steps-say-so
title: A Co-Pilot step lumap cannot run from the bus does not report success
status: open
priority: 2
area: assistant
files: [crates/lumap-session/src/state/command_bus.rs]
depends: []
added: 2026-12-21
---
Found in companion-yes-that-can-never-work (2026-12-21). Save, ToggleProjectors and ApplyRoomEffect return 'deferred-to-shell' from the command bus, so a plain Co-Pilot step reports success and nothing happens. Run them for real through the app, or refuse with a plain sentence.

Added 2026-12-22 (to-do review).

Where it lives: `crates/lumap-session/src/state/command_bus.rs`, the arm that sets
`message = Some("deferred-to-shell".into())` with `ok: true`. Seen there today: it covers
`ToggleProjectors`, `Save`, `RescanDisplays`, `ScanAll`, `AlignCheck` and `ApplyRoomEffect`,
six commands, not the three named above. `crates/lumap-core/src/companion/rights.rs` has a
comment on the same fault ("so a yes would run nothing"); the test that pins today's answer is
in `crates/lumap-session/src/state/command_bus_tests_tonight.rs`. The Co-Pilot card is `crates/lumap-session/src/state/copilot_card.rs`
and `crates/lumap-app/src/editor/copilot.rs`.

What to decide per command: run it through the app (the shell already does each of these from
a menu or a key, so hand the command to that same code), or answer `ok: false` with a sentence.

UI/UX: the person sees the Co-Pilot's step either do the thing or say plainly why not, with
what to do instead: "I cannot save from here. Press Ctrl+S." / "I cannot open the projector
windows from here. Press F10 or use the output pill." A refused step is never ticked as done
on the Co-Pilot card. During a show a step that would open or close projector windows or start
a scan is refused with "Not during a show". Accessible names unchanged. Guide:
`docs/interactive/co-pilot.md` if what it can do changes; `CHANGELOG.md` line under Fixed.

Done looks like: for each of the six commands a test sends it the way the Co-Pilot does (the
bus, then the app's frame) and finds either the effect (the file saved, the window open) or
`ok: false` with a sentence; no reply contains the word "deferred-to-shell"; a UI test in
`crates/lumap-app/src/editor/ui_tests/bus_tests.rs` runs a Save step and finds the file on disk.

Size: one change.

## Docs & ADRs to update

docs/developers/companion.md.
