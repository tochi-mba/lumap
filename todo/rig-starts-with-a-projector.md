---
id: rig-starts-with-a-projector
title: Rig with no projector offers one first step: the projector
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/steps/camera_scan.rs, crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/ui_tests/setup_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. A new empty show opens in Rig. The one bright button is "Scan the room", though there is no projector to scan with. The thing to do first is offered four times in plain buttons and in two wordings: "Use every display" in the guide line and again in the left panel, "Add a projector" in the left panel, "Add projector" in the right panel. The right panel also shows "Select a projector" (there is none) and a grey "Suggest blends". A person who has never mapped anything has eight buttons and the bright one is wrong.

Where it lives (read). `scan_card` in `steps/camera.rs` and `section` in `steps/camera_scan.rs`; `rig_inspector` in `panels/inspectors.rs` ("Add projector", "Suggest blends"); `coach` in `panels/shell_chrome.rs` ("Use every display", "Add projector").

What is wanted, only while the show has no projector.
- One card at the top left, titled "1. Your projector". With a second display it says which: "Display 2 (1280 x 720) looks like your projector." and its bright button is "Use Display 2". "Use every display" stands under it when there are more. With one display it says to plug the projector in and choose Extend (Windows key + P), with "Look again" and a plain "Add a projector" for working without one.
- The scan card waits under it as "2. Scan the room", closed, with one line: "Needs a projector." No bright button.
- The right panel says "Your projector's picture and edges appear here." and has no buttons. The guide line has no button.
- After the first projector is there, the screen is as today and the scan is the bright button.

UI/UX: one bright button on the screen besides Go live. "Add a projector" everywhere, never "Add projector". Reads well after `newcomer-reaches-first-light`, which sends people here.

Done looks like: a UI test with an empty show and two displays finds exactly one primary button in Rig, presses it, finds the projector on Display 2, and then finds "Scan the room" as the primary one. The same with one display finds the words about plugging in.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/rig/projectors.md`, `docs/get-started/window.md`, the first-show page.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
