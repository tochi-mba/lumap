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

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/action-camera.md` -- wireless / Wi-Fi camera setup, gateway probing, password join, and Generalplus scope.
  - `docs/rig/several-cameras.md` -- multi-camera chooser wording and camera role notes.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
