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

## Checked against the bar (2026-12-22)

Four unrelated small things. Each is its own small change; taken together they touch the
updater, the MCP bridge, the soundboard and file keeping, which is too wide for one review.

Where each lives (seen by grep, 2026-12-22):
1. `crates/lumap-session/src/update/flow.rs` (`install_refusal` at 169). UI/UX: where the
   update banner would be, a line that is plain text, not a button: "lumap <version> is ready.
   Close the projector window to install it." It never shows during a show or on the
   projector, never steals focus, and has an accessible name. A UI test in
   `ui_tests/update_tests.rs` opens a projector window with a ready update and finds the line
   and no install button.
2. `crates/lumap-control/src/mcp.rs` (`companion_view`, 108) and `http_client.rs`. No UI. Done:
   a test builds a full-size view and the tool answers; if it is over the cap, send a smaller
   picture and say its size in the answer, do not fail.
3. `cached_soundboard_loop_clip` was not found by grep; the loops are in
   `crates/lumap-session/src/state/soundboard.rs` (`built_in_loop_clip` 261). What a person
   meets: they replace `clap.wav` with a new file of the same name and still hear the old one.
   Done: a test replaces a file at the same path and hears the new clip.
4. The comment is in `crates/lumap-session/src/state/mod.rs` (713: "Opening a show never
   changes its file"); `keep.rs` was not looked for. UI/UX: the repair sentences are one long
   status line today; show the first and "and 3 more" with the rest on hover or in the log.
   Decide with the owner whether "keep" may write repaired ids during a live show; if yes,
   correct the comment.

Split when taken: one change per number; 1 and 4 are the ones a person sees.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice.
