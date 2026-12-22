---
id: cast-files-cleaned-at-remote-stop
title: Photos and films cast from phones are deleted when the remote stops
status: open
priority: 2
area: remote
files: [crates/lumap-session/src/state/cast.rs, crates/lumap-session/src/state/cast_qr.rs, crates/lumap-session/src/state/control.rs, crates/lumap-control/src/web/cast.rs]
depends: []
added: 2026-12-22
---
Split from surround-live-after-restart. Never written-first: it deletes a person's files, so build, test and have it reviewed. By reading, 2026-12-22: files cast from phones go to `cast_upload_dir` (lumap-control web/cast.rs) and `Editor::cast_cache_dir` (lumap-session state/cast.rs), and nothing there removes a finished upload; only a refused or broken one is removed. So the folder grows.

Delete them at remote stop. Never delete a cast the person kept (`keep_cast_file` leaves the file in the temp folder when there is no room or show file to keep it beside), one a piece in the show still points at, one an undo could bring back, or anything while a show is live. `cast_upload_dir` is also where state/cast_qr.rs writes link pictures, and it is one folder for the whole computer (`lumap-cast-uploads`), so another running lumap may be using it.

Done: a session test casts two files, keeps one, stops the remote, and only the kept one is left.

## Docs & ADRs to update

- CHANGELOG.md: one line under Fixed. No ADR expected.
