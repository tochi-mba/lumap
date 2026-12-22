---
id: blends-measured-per-camera-and-cleared
title: Blends: measured ones know which camera saw what, and go when the overlap goes
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-vision/src/overlap.rs, crates/lumap-render/src/scene.rs, crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22. 'Use measured blends' assumes every scan was taken by one camera from one place (live_camera.rs 459; overlap.rs 25 ignores the camera's size) and never clears a blend on an edge that no longer overlaps (overlap.rs 62). 'Suggest blends' guesses 12 % from how Windows has the desktops side by side, not from the wall (lumap-core project/mod.rs 669). Overlap is never found or blended by itself (frame.rs 962 is the only caller), and a neighbour that is unplugged leaves its dark ramp on the one still lit (scene.rs 167). See also todo/scan-sets-up-several-projectors.md (later). Done: scans from different cameras or sizes are refused with words or brought into one frame through the shared projector; an edge with no overlap has its blend taken off (one undo); a ramp is lifted while the neighbour's output is off; after a scan of two overlapping projectors the blend is offered without being asked for.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `use_measured_blends` in
`crates/lumap-app/src/editor/live_camera.rs` (about line 452); the button *Use measured
blends* in `panels/inspectors.rs` (about 183) and `panels/scan/done.rs` (about 275);
*Suggest blends* in `panels/inspectors.rs` (about 174) calling `suggest_blends` in
`crates/lumap-session/src/state/objects.rs` and `crates/lumap-core/src/project/mod.rs`
(about 625); `crates/lumap-vision/src/overlap.rs`; the ramp is drawn from
`crates/lumap-render/src/scene.rs`. The guide is `docs/rig/edge-blending.md`.
`scan-sets-up-several-projectors` is on the list (later) and overlaps the last "Done" item.

Done looks like, added (each through the button a person presses, in `ui_tests/`
`multicam_setup_tests.rs` or `setup_tests.rs`):
- Two scans from different cameras: *Use measured blends* either works through the shared
  projector or says why not; it never writes a wrong blend.
- An edge that no longer overlaps loses its blend when *Use measured blends* is pressed;
  Ctrl+Z once brings every blend back.
- With the neighbour's output off, a render of the one still on has no dark ramp (a
  software render compared with one without blends); with it back on, the ramp is back.
  This is rendering: change oracle and shader together and keep
  `gpu_matches_software_oracle` green.
- After scanning two projectors that overlap, the offer is seen without pressing anything.

UI/UX:
- Where: Rig, right rail with no projector selected (*Suggest blends*, *Use measured
  blends*), and the scan's last page.
- The offer after a scan: "These two projectors overlap. Blend the seam?" with *Blend it*
  and *Not now*. It is a line on the page, not a pop-up, and it is one undo.
- Refusal in words with a next step: "These scans were taken with different cameras, so
  lumap cannot compare them. Scan both projectors with the same camera, from one place."
- After pressing: say what happened, counted: "Blended 1 seam. Took the blend off 1 edge
  that no longer overlaps." with *Undo*.
- *Suggest blends* guesses from how the displays sit side by side. Say so on the button's
  hover and after pressing ("A guess of 12 %. Scan both projectors for a measured one."),
  so nobody takes it for measured.
- The lifted ramp while a neighbour is off is silent and automatic, and comes back by
  itself. In a show it eases over half a second so the wall does not jump, and never
  flashes.
- For an expert: the width in percent and pixels on each edge stays editable where it is.
- Docs: `docs/rig/edge-blending.md`, `docs/rig/several-cameras.md`; CHANGELOG.

Split when taken: 1. scans from different cameras refused or joined, and stale blends
cleared; 2. the ramp lifted while the neighbour is off (renderer and oracle, reviewed);
3. the offer after a scan and the words on *Suggest blends*.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
