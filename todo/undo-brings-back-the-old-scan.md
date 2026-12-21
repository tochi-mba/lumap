---
id: undo-brings-back-the-old-scan
title: Undo after taking a scan in brings back the old scan, and spots are copied whole
status: open
priority: 2
area: app
files: [crates/lumap-session/src/scan/adopt.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. Undo after taking a new scan in (scan/adopt.rs put_in_place, folders::swap_in) points the projector back at the same <root>/<id>, which now holds the new scan, and the store keeps the new scan. Keep the replaced folder (<id>.was-<n>) instead of removing .going, have undo and redo of the adopt step swap it back, prune on save. mappings::apply_to_project for a saved show copies SCAN_FILES file by file over <base>/<slug>.scan: a second apply mixes in stale files and cannot be undone; copy whole through home::copy_folder. SCAN_FILES leaves out cam2proj-error.png and views/, so saved spots lose the error map and extra cameras' views. The copy for an unsaved show runs on the frame thread (15 to 40 MB a projector, estimated): move it to a worker (state/session.rs apply_mapping_file). A scan running while a spot is applied to an unsaved show is refused with the another-show sentence, which does not fit.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
