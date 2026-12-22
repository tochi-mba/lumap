---
id: one-powershell-helper
title: One shared PowerShell helper in place of several
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/device_status.rs, crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-control/src/platform.rs]
depends: []
added: 2026-12-22
---
Split off rumble-goes-through-the-command-bus on 2026-12-22, where it was one wish in a sentence.

By grep, about a dozen modules of crates/lumap-sources/src/live_input/ build their own PowerShell call: most through live_input::background("powershell"), with -NoProfile, -NonInteractive and their own waiting and reading. crates/lumap-control/src/platform.rs starts it five times with a plain Command. Not checked: how far the arguments and time limits differ, and whether each difference is wanted.

Done looks like: one function in live_input that starts a script hidden, with the common arguments, and one that also reads what it printed with a time limit; the callers use them and their own copies are gone. Work out what lumap-control can share before touching it. No cfg outside the platform modules. A test reads the arguments the helper makes. This starts programs, so it is built and tested, never written first. helpers-back-off-and-hide touches the same files: take it first or together.

## Docs & ADRs to update

- none: nothing a person sees changes.
