---
id: test-ui-visual-snapshots-and-e2e
title: Add deterministic visual snapshot regressions and zero-shortcut UI E2E journey test
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/ui_tests/mod.rs, crates/lumap-app/src/editor/ui_tests/a11y_tests.rs]
depends: []
added: 2026-12-10
---
Turn the ignored WgpuTestRenderer harness pattern into deterministic screenshot snapshot regressions for Welcome, Setup, Map, Content Library, Show Mode, Go Live, and 1280x720 views, and add a strict zero-state_mut() UI-only E2E journey test from Welcome through Setup, Scan, Map, Content, Show, Go Live, and Show Mode. Done when visual regressions and full GUI user journeys are automatically gated.
