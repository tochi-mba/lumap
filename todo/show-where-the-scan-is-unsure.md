---
id: show-where-the-scan-is-unsure
title: The scan's result shows where it is unsure, and why
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/relief_view.rs, crates/lumap-session/src/scan/light.rs, crates/lumap-vision/src/reading_error.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

Nothing on screen shows a reading's error to a person; the file is the only way to see it.

What: beside `Sharpen the unsure spots` in the scan's result, a view "Show where the scan is unsure": the room's photo with the unsure places hatched (a pattern, not a colour alone) and a line of words, "Unsure: 6 % of the picture, mostly shiny and dark things." Pointing at a place says why in plain words: "Too dark to read", "Shiny: the light bounced", "The stripes were too fine here"; never "sigma" or "band". An expert gets the number too: "about 1.5 projector pixels". A scan without the picture offers nothing new. Never on the projector; nothing changes in a live show.

Done looks like: a UI test opens a made scan's result, switches the view on by its name, reads the line of words and reaches it with Tab; a clean stripe edge is not hatched and a dark patch is; the picture was looked at on a real scan with something glossy in it.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, `docs/reference/troubleshooting.md`.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: none expected.
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Pictures: `docs/images/` if the guide shows the view.
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
