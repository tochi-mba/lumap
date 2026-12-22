---
id: draw-thread-stops-copying-scans-and-projects
title: Speed: the draw thread stops copying scans, the whole project and film frames every frame
status: open
priority: 2
area: perf
files: []
depends: []
added: 2026-12-22
---
Performance audit 2026-12-22, read from the code, nothing timed: every cost is an estimate. The frame loop is mostly sound (content, room effects, video, logging and the flight recorder are off the draw thread; caches are bounded). Done in part: feed_expect_from no longer copies a scan every 50 ms; it asks ScanData::share_eye (lumap-session scan/eyes.rs), which copies once while the worker holds it. Left: ShadowInput still copies the white and black pictures for each shadow projector every 150 ms and for the light floor (lumap-app editor/live_camera.rs 161-162, 243-244): use share_eye there too. in_camera walks every camera pixel on the draw thread every 150 ms per shadow projector (lumap-app editor/live_camera.rs 163, 652); camera-expectation-off-frame-loop covers the render beside both, not these. Ambient, night and the companion clone the whole Project up to three times per projector per frame (lumap-session helpers.rs 124, 133, 137); SyncStamp::of deep-copies sources, surfaces and outputs every frame (content_thread.rs 58-61). Films decode in software at up to 1080p RGBA whatever size they show at (video/mod.rs 116) and each 8.3 MB frame is uploaded on the draw thread (lumap-render gpu_draw.rs 244). Smaller: full-size box-filtered film thumbnails every 250 ms, undo holding 500 steps of two whole Projects, the consent book read every 3 s, remote state rebuilt at 4 Hz, room-effect buffer copies, per-upload mip rebuilds. No UI: nothing a person sees changes except smoothness. Done: live_camera.rs shares scans, the project is borrowed or versioned, films decode at the size shown; each change carries a before and after from the flight recorder on a three-projector show. Split when taken.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U15: camera-expectation-off-frame-loop touches the same files (the render beside the copies); take them one after the other, not at once.

Note (2026-12-22, worktree-agent-ad37c7bf2f801b2e8): Written 2026-12-22, not built or run: see docs/plans/untested/draw-thread-stops-copying-scans-and-projects.md

Note (2026-12-22, prove): The camera feed's part is proved: tests pass, reviewed. Also left: a test that the worker's run() sets Expect::only_told, and the timing of one feed before and after (what_one_feed_costs_with_a_full_hd_camera).
