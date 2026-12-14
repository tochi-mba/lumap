---
id: ux-clarity-ambient-disabled-reasons
title: Ambient inspectors and widget gallery: every greyed-out control says why
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/ui_tests/disabled_reason_tests.rs]
depends: []
added: 2026-12-14
---
The disabled-reasons walk (ui_tests/disabled_reason_tests.rs, every_control_that_can_be_greyed_out_says_why) skips ambient_inspectors.rs and ambient_widgets.rs (its NOT_YET list) while the Ambient workspace is rebuilt. Once that lands: give the clock's 24 hours and Wide digits, the notification picture group, the banner entrance, the frame colour and the gallery's Add buttons an on_disabled_hover_text, empty NOT_YET, and let the walk cover them.
