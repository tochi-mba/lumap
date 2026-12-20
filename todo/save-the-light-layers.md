---
id: save-the-light-layers
title: A scan saves its direct light and its bounced light, so 'not reached' means not reached after a reload
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-20
---
Left from direct-light-decides. The decoder works out direct light, the bounced rest and the glow mask (Scan::direct, indirect, glow in lumap-vision graycode_direct.rs) but they are never written to disk. So ScanData::build (lumap-session scan/data.rs, about line 359) still decides 'reached' by brightness with unreached::compute, and the close-up chooser gets glow: None (lumap-app editor/scan/closer/mod.rs, about line 327). Save direct.png and glow.png beside sharp.png, load them, carry them through derive, save_derived and rederive_after_transform the way sharp is carried, add the names to SCAN_FILES in mappings.rs, use unreached::compute_with_direct, and pass the saved glow to the chooser. Optional files: no version bump, and a scan without them keeps today's rule. Done when a test saves and loads a scan whose shadow glows from a bright wall and the area behind the thing shows as not reached; the rig check is tryout/bounced-light-is-not-a-surface.md.

## Docs & ADRs to update

- docs/plans/one-scan.md, docs/rig/scan.md or scan-details.md where a person would notice; CHANGELOG.md.
