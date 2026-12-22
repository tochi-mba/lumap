---
id: action-camera-cut-short-pictures-counted
title: Scans leave out the rows an action camera did not send
status: open
priority: 3
area: vision
files: [crates/lumap-sources/src/live_input/camera/jpeg_facts.rs, crates/lumap-sources/src/live_input/camera/actioncam.rs]
depends: [rig-check-actioncam-multicam]
added: 2026-12-15
---

The action camera's picture has shown a grey band along its foot. The log now says whether a picture's data covers all of it (jpeg_facts counts its blocks). If the rig check finds the pictures are cut short, the missing rows are still handed to scans and vision as if the camera saw grey there. Done: a frame from a cut-short JPEG carries how many rows are real, scans take the rest as not seen, and the card says how much of the picture is missing.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `crates/lumap-sources/src/live_input/camera/jpeg_facts.rs`
counts the coded blocks (`unit_rows`, `whole()`); `actioncam.rs` beside it reads the camera.
The card is the camera's row on the **Camera** card in Rig (`panels/steps/camera_slots.rs`,
`camera_slots_wifi.rs`). It waits for `rig-check-actioncam-multicam`: if that finds the
pictures are whole, delete this task.

Done looks like:
- A test decodes a JPEG cut short on purpose through the same function the camera uses and
  gets a frame that says how many rows are real.
- A scan test with such frames marks the rows below as not seen (no surface, no depth
  there), instead of grey wall.
- A UI test sees the words on the card with a fake camera that sends cut pictures, and does
  not see them with whole ones.

UI/UX:
- Words on the camera's row: "This camera sends only the top 85 % of each picture. lumap
  ignores the rest." with a next step: "Move the camera nearer the Wi-Fi, or pick a smaller
  picture size." The exact rows are in the hover text and the log.
- The camera's preview draws the missing band hatched with the word "not sent", not grey
  and not colour alone.
- A scan started with such a camera says before it starts what will be missing: "The bottom
  of the picture is not sent. Things there will not be found." with *Scan anyway* and
  *Cancel*.
- Nothing of this goes on the wall, in a show or out of it.
- Docs: `docs/rig/action-camera.md`, `docs/reference/troubleshooting.md`; CHANGELOG.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
