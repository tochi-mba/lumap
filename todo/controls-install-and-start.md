---
id: controls-install-and-start
title: The installer and the welcome page use plain words, and nothing for developers is ticked
status: open
priority: 2
area: release
files: [installer/lumap.iss, crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/settings.rs]
depends: []
added: 2026-12-15
---
`first-light`, `continue-last-night` and, on main, `welcome-page-reads-plainly` change what is on the
welcome page: the rows on start.rs go with whichever is done first.

The uninstall question names the saved rooms since 2026-12-15. Left there: say how many there are.

| Where | Now | Should be |
| --- | --- | --- |
| lumap.iss:62-63 | "Plug in the projectors and click Create projector(s) on the welcome screen"; the button reads "Create 1 projector" or "Create 2 projectors" | "Plug in the projector, switch it on and start lumap. The welcome page does the rest" |
| lumap.iss, the PATH task | "Add the lumap command to my PATH", ticked | Not ticked: "For developers: use lumap from a command window" |
| lumap.iss, start with Windows | "go live with the show opened last" | "When this computer starts, put the last show on the wall (for a permanent installation)" |
| start.rs:431 (and shell.rs:689, with `controls-top-bar`) | "Living room (2p - 5s + scan)" | "Living room: 2 projectors, 5 surfaces, scanned" |
| settings.rs:68,85 | "Close settings" on screen; frameless text sizes | "Close", spoken in full; `choice` (once `controls-shared-pieces` is in) |

Done when: installer/smoke-test.ps1 still passes; and no
"(s)" is left in the installer.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
