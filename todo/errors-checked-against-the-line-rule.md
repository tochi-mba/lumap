---
id: errors-checked-against-the-line-rule
title: A scan notices when its errors are too small, and doubles them
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/reading_error.rs, crates/lumap-vision/src/lens.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/light.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: [lens-and-relief-weigh-by-each-readings-error]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

An error shared by a whole patch (the picture slid, light bounced) shows in no single pixel's fit. The two-view rule (`TwoViewRule`, ADR 0010) tests it from outside: a reading must lie on its line.

What: when over 2 % of the readings called good miss their line by over 3 of their own sigmas, double every sigma of the scan, once, and keep that it was done. No rule (a flat wall, one that did not fit) means no check.

Done looks like: a drawn room whose photos slide by half a camera pixel gets its errors doubled and one without a slide does not, both through the session's build; the doubled errors are what is saved; loading does not double again. UI/UX: one line in the scan's details, "This scan was less exact than it looked, so lumap trusts it less." No "sigma" on screen.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md` (that line and what to do about it), `docs/reference/troubleshooting.md`.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
