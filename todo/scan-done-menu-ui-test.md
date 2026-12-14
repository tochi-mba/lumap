---
id: scan-done-menu-ui-test
title: Un-ignore the scan results right-click menu UI test
status: open
priority: 2
area: tests
files: [crates/lumap-app/src/editor/ui_tests/rig_menu_tests.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-14
---
rig_menu_tests::the_finished_scans_picture_has_a_menu_that_goes_to_map is ignored: on CI the 'What the projector sees' pane is never found after the test starts a fake scan of 'left', puts a hand-built ScanData in editor.scans and calls ScanSession::set_done_for_test. Find why the results view is not drawn (the sheet not open, a closer in progress, the Verify tab, the session's projector list not holding 'left', or the app's tick ending the session) and build the Done state the way the app reaches it, then remove the ignore. Done: the test runs and passes on CI.
