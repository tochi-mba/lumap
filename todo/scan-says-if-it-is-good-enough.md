---
id: scan-says-if-it-is-good-enough
title: Scan: it gives a verdict, the numbers, and says when the camera moved during it
status: open
priority: 1
area: scan
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The only floor is 2 % decoded (scan/workers.rs 232); '6% seen' looks the same as 95 % (panels/scan/done.rs 771), while the assistant has a 15 % limit the person does not (assistant_tools.rs 66). The closing check and suspect pairs for a camera that moved during the scan are logged and stored but nothing in the app reads them (scan/verify.rs 408-415, 489; scan/story.rs 178, 193). The lens residual rms_after, share decoded, contrast and the error map never reach the screen; the plus-minus px line goes when the scan ends (scan/data.rs 171, panels/scan/studio.rs 362, meters.rs 63). A low-resolution or soft camera, the known cause of bad phone and action-camera scans, is said only in a hover and as 'refocus' (meters.rs 147, spots.rs 70); the promised scan time is about half the measured one (how_long.rs). Done: Good / Usable / Scan again with the one thing to change, in words; 'the camera moved, scan again' when the closing check fails; a Details fold with the numbers and the error map; a camera with too few pixels on the wall is told before the scan; the time promise is the measured one.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22; `files:` is empty, fill it when taken)

- Results on screen: `crates/lumap-app/src/editor/panels/scan/done.rs`, `studio.rs`, `meters.rs`, `spots.rs`, `relief_view.rs`. "% seen" as a label is in `panels/scan/walkaround_ui.rs`.
- Numbers: `crates/lumap-session/src/scan/workers.rs` (the 2 % floor), `verify.rs` and `story.rs` (closing check, suspect pairs), `data.rs`, `how_long.rs` (the time promise). The assistant's own limit: `crates/lumap-session/src/assistant_tools.rs`.
- The bench of 2026-12-22 (see the notes in scan-bench) found the cause of bad phone and action-camera scans: few camera pixels on the wall plus a soft lens.

## UI/UX

- Where: the scan's results card (Rig), at the top, before anything else. One of three verdicts as a word and a shape, not colour alone: **Good**, **Usable**, **Scan again**. One sentence under it with the one thing to change, for example:
  - "Good. lumap read 96 % of the lit wall."
  - "Usable. The left third is weak: the camera sees it at a slant. Surfaces there may sit a little off."
  - "Scan again. The camera moved during the scan. Stand it on something firm."
  - "Scan again. The camera is too far or too soft to see the fine stripes. Move it closer, or use it sideways so the wall fills the picture."
  - "Scan again. Only 6 % of the wall was read. Darken the room or turn the projector up."
- Buttons follow the verdict: Good: *See them in Design* is the bright one. Usable: *See them in Design* and *Scan again*. Scan again: *Scan again* is the bright one and *Use it anyway* is the quiet one.
- **Details** (a fold, closed for a first-timer, remembered open for an expert): share decoded, lens residual `rms_after` in px, contrast, the plus-minus px line that today goes when the scan ends, the suspect pairs, and the error map as a picture with a legend in words. Every number has its unit and a hover saying what is good.
- Before the scan: when the camera has too few pixels on the lit wall, say so on the preflight and offer the fix, not a hover: "This camera sees the wall very small. The scan will be coarse. Move it closer or turn the phone sideways." *Scan anyway* / *I moved it, look again*.
- The time promise is the measured one: "About 2 minutes" from this camera's real lag, and "longer than usual: this camera is slow" when it is.
- The same limits for person and assistant: one set of thresholds, in one place, with a comment saying where each came from (CONTRIBUTING.md, "Why goes in the repository").
- Accessible names for the verdict (a label a screen reader reads first), the fold and each button; keyboard reach. The results never go on the projector. Phone remote: nothing.
- Guide: `docs/rig/scan.md` (what the three words mean), `docs/rig/scan-details.md` (the numbers), `docs/reference/troubleshooting.md`. `docs/terms.json` for the three words. CHANGELOG under Added.

## Done looks like

UI tests (egui_kittest) that run a fake scan to each verdict and read the word, the sentence and the bright button; one where the fake camera is nudged mid-scan and the closing check's sentence shows; one for the too-small camera on the preflight; a session test that the promised time is within a stated share of the measured one.

## Split when taken

1. The verdict and its sentence from numbers that exist (share decoded, closing check, suspect pairs). 2. The Details fold and the error map. 3. The warning before the scan and the honest time.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
