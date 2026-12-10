---
id: test-e2e-live-http-lab-osc
title: Add live HTTP Remote, LabServer, OSC, CLI, crash-recovery, and multi-output E2E tests
status: open
priority: 2
area: control
files: [crates/lumap-app/src/editor/state/control_tests.rs, crates/lumap-app/src/editor/lab/mod.rs, crates/lumap-app/tests/cli.rs]
depends: []
added: 2026-12-10
---
Add live HTTP Remote to Editor round-trip tests covering Companion (/view.png, /zones, /events), /notify, and /game/input, live LabServer plus LabRuntime::start_in E2E tests, UDP OSC to IFTTT/haptics/companion chains, missing CLI subcommands (export-mapping, import-mapping, mappings, export-stage, render --ambient, icon), autosave crash recovery, GPU-loss resume, and multi-output lifecycle E2E tests. Done when full client-server, CLI, and recovery flows are verified end to end.
