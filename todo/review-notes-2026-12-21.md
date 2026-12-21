---
id: review-notes-2026-12-21
title: Four small things the second independent review noted
status: open
priority: 3
area: app
files: [crates/lumap-session/src/update/flow.rs]
depends: []
added: 2026-12-21
---
Independent review of 2026-12-21, notes not fixed in PR 65:

1. Updater: flow.rs hides a ready update whenever installing is refused, so an always-on room with its projector open never sees that one is ready. A line that cannot be clicked ('lumap X is ready: close the projector to install') would say so.
2. MCP bridge: the 1 MiB answer cap in lumap-control http_client.rs applies to companion_view, which returns a base64 PNG of the projector view (mcp.rs about 504-516). Check the size of that picture; if a full view is over the cap, the tool fails.
3. Soundboard: cached_soundboard_loop_clip is keyed by path, so a sound file replaced at the same path keeps playing the old clip until the cache turns over. Key it by path and modified time.
4. keep.rs about line 115: 'keep' loads the file (which repairs and renames) and saves, so repaired ids reach the disk during a live show without the person saving. Harmless, but the comment 'opening a show never changes its file' is no longer strictly true. Also all repair sentences go into one long status line.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice.
