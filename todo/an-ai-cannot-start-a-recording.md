---
id: an-ai-cannot-start-a-recording
title: /record/start from MCP or the Assistant is refused, with an answer it can read
status: open
priority: 2
area: record
files: [crates/lumap-session/src/state/command_bus.rs, crates/lumap-session/src/state/control.rs, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs]
depends: []
added: 2026-12-22
---
Split from recorder-leftovers-are-its-own (fault 6 of the review of 2026-12-20). ABOUT RIGHTS: it needs a second reviewer, who did not write it and has not seen the writer's reasoning.

SetParam /record/start from MCP or the Assistant starts a recording though the rights table says never for the companion (docs/developers/companion.md). Where: Command::SetParam in command_bus.rs goes on to handle_control, and record_control in control.rs takes /record/start, /record/toggle and /record/active from anybody.

It must be refused, with an answer the caller can read. Decided (D2 in todo/owner-decisions-2026-12-22.md): a recording starts only from a person (a key or button on this computer, or the owner's phone link), never a hand sign, a guest link, OSC from the network or an AI. The rule is stated in keys-that-act-in-a-live-show.

UI/UX: no new controls. The Assistant or companion says "I am not allowed to start a recording. Press Record now in Perform, or R." Nothing changes on the wall.

Done looks like: an MCP and an Assistant SetParam of /record/start, /record/toggle and /record/active 1 are refused with that answer and no recording is asked for; a hand sign, a guest link and OSC from the network are refused too; a key, the button and the owner's phone link still start one.

## Docs & ADRs to update

- CHANGELOG.md, one line under fixes; docs/perform/recording.md, docs/developers/companion.md and the OSC address list, wherever they say OSC may start a recording.
