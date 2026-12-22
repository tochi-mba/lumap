---
id: glare-reads-the-sensor-not-the-normalised-white
title: Glare and clipping are judged on what the sensor saw
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/doubt.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). The glare and clipping rules read the exposure-normalised white.png as the sensor's (doubt.rs 294-299, realign/dots.rs 68-70): multiply by the saved white gain. Rig gain not measured. Also: what the pair check finds at the end reaches nobody, so a stream frozen mid-scan is saved as a success (scan/story.rs 178-195, verify.rs 572-585): write a trouble line into the scan's stats.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** two faults in how a scan judges itself.
1. The white photo is saved after its exposure was evened out. The rules that look for glare and clipped (burnt-out) places read that saved picture as if it were what the camera's sensor saw, so a place that was burnt out can pass and a merely bright one can be called glare. Multiply back by the gain the scan saved for the white photo before judging. The audit could not measure the rig's real gain: check the number on one real scan.
2. At the end of a scan the pair check can find that the camera's stream froze part way. That finding is thrown away and the scan is saved as a success. It must become a line of trouble in the scan's stats so the person is told.

**Where it lives:** the glare rule in crates/lumap-vision/src/doubt.rs and crates/lumap-vision/src/realign/dots.rs; the end-of-scan check in crates/lumap-session/src/scan/story.rs and scan/verify.rs. The line numbers above are the audit's and were not rechecked. A field named `white_gain` was not found by grep in doubt.rs or scan/data.rs: find where the scan keeps each photo's gain first (the exposure work is in crates/lumap-session/src/scan/).

**UI/UX:**
- Where the person sees it: the scan's result (crates/lumap-app/src/editor/panels/scan/done.rs), in the list of things the scan was unsure about.
- Words: "The camera's picture froze during the scan. Scan again, and keep the phone awake and on Wi-Fi." with **Scan again**. For glare: "A shiny place was too bright to read" on the place itself, as today's glare mark, with no new word.
- A frozen stream is trouble, not a refusal: the scan is kept, marked, and the person chooses.
- The mark is a word and a shape, not a colour alone. Nothing changes during a live show.

**Done looks like:** a test with a made white photo whose gain is 2: a place the sensor clipped is marked, one at 200 of 255 is not; a scan session test freezes the fake camera half way and finds the trouble line in the saved stats and in the result panel (UI test by its words). docs/rig/scan-details.md says what the two messages mean. CHANGELOG.md, under fixes.

**Split when taken:** 1. The gain. 2. The frozen stream's trouble line.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
