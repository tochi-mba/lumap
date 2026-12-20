---
id: command-copies-the-show-only-for-the-companion
title: A command does not copy the whole show unless the companion sent it
status: open
priority: 1
area: control
files: [crates/lumap-session/src/state/command_bus.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20: every command copies the whole project on the draw thread for every sender (command_bus.rs 349-351), fed by OSC drains with no cap (editor_ops.rs 251-279) and MIDI (control.rs 358-400). The copy is only used for Actor::Companion. Take the copy and the runtime snap only then, and cap how many OSC messages one frame drains.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
