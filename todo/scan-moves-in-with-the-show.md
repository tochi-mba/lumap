---
id: scan-moves-in-with-the-show
title: A room scanned before the first save keeps its scan: it moves in beside the show
status: open
priority: 1
area: app
files: [crates/lumap-session/src/scan/mod.rs, crates/lumap-session/src/state/session.rs, crates/lumap-session/src/scan/adopt.rs, crates/lumap-app/src/editor/lab/images/mod.rs, crates/lumap-app/src/editor/panels/steps/turn.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-session/src/state/objects_layout.rs, crates/lumap-session/src/scan/store.rs, crates/lumap-app/src/editor/panels/steps/camera.rs]
depends: []
added: 2026-12-15
---
Checked a second time in the code by the session that keeps this list. Every first-time user meets
this: scan, then save.

What is wrong: **The room scan of an unsaved show stays in Windows' temporary folder, and its loss
is silent.** The user scans before saving, as every first-timer does, then saves. The show file
now points at `%TEMP%/lumap-scans/unsaved-<number>/...`. The comment says the folder is "moved
beside it on the first save" (`lumap-session/src/scan/mod.rs:32-46`). No code moves it: `save_as`
(`state/session.rs:41-53`) only saves, and no other code touches that folder.
`scan/adopt.rs:38-50` stores the full path. Windows' Storage Sense clears temporary files when the
disk is low. After that, find surfaces, follow, drift and room effects stop, and the reason goes
only to the log: the store's `error()` is read only by the lab and by the "camera turned" line
(`editor/lab/images/mod.rs:82`, `panels/steps/turn.rs:62`). Go live still says "Not checked with
the camera since the scan", because it looks at the path, not the scan
(`state/readiness.rs:204-222`). The numbers are process numbers, which Windows reuses, so a later
unsaved show can write over it (suspected). This machine's temporary folder held four such
folders. **Save as** into another folder breaks scans and media the same way: their paths are
relative to the show (`objects_layout.rs:325`) and `save_as` neither copies nor rewrites them.
*Fix:* this task.

The plan: The scan moves in with the show.

What: saving a show, or saving it somewhere else, brings its scans and its media paths along. Why
the user would notice: tomorrow the room is still known. How: add `scan/home.rs:
bring_home(project, old_path, new_path) -> Result<Moves>`, called in `save_as` before
`project.save` when the path changes. For each `output.scan`, and the walk-around folder: resolve
it from the old place; rename it into `scan_root(Some(new))/<projector>` if it lies in the unsaved
folder, copy it if it belongs to another show; store the relative name. Media names that are
relative become relative to the new folder, or full if outside it. Update `ScanStore` so the
loaded scan keeps its slot. Change `scan_root(None)` to `<settings folder>/unsaved/<random
name>/`, and write that name in the draft. On open, a path in the old temporary folder that still
exists is moved in the same way. Startup removes unsaved folders older than 30 days that no draft
names. Show `ScanStore::error` in the Rig camera card and in the go-live sheet: "The room scan is
missing. Scan the room again." Files: `lumap-session/src/scan/{mod,store,home}.rs`,
`state/session.rs`, `state/readiness.rs`, `panels/steps/camera.rs`. Needs: nothing. Risk and
fallback: a copy between disks takes seconds, so do it on a thread and keep the old path until it
is done; on failure keep the old path and say so. Done when: a test scans untitled, saves, deletes
the unsaved folder, reopens and finds the scan; a second does Save as into another folder.
Visible: `<show>.scan` beside the show after the first save. Size: small. Value 5. Sure 5.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.
