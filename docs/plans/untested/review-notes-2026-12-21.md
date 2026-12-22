# review-notes-2026-12-21: a waiting update is said while a projector is open, and a large companion view reaches an outside AI

Notes 1 and 2 of the four. This touches the updater's words and the MCP bridge: read it as one of
the dangerous kinds. Nothing about when an update installs was changed.

## Files changed

- Note 1: crates/lumap-session/src/update/flow.rs, crates/lumap-app/src/editor/panels/status_bar.rs,
  crates/lumap-app/src/editor/ui_tests/update_tests.rs, docs/reference/troubleshooting.md
- Note 2: crates/lumap-control/src/http_client.rs, crates/lumap-control/src/mcp.rs (one line)
- CHANGELOG.md
- `cargo xtask docs` must be run: the page made from troubleshooting.md is stale.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-session --all-features -E 'test(/update::flow/)'`:
  `installing_is_refused_during_a_show_or_with_a_projector_open_even_in_an_idle_room` now expects
  the line where it expected nothing. That silence is the fault the to-do names. It also checks
  that a show, an idle show and "Later" stay silent.
- `cargo nextest run -p lumap-app --all-features -E 'test(/update_tests/)'`:
  `a_ready_update_says_to_close_the_projector_window_while_one_is_open` (the line, no button; then
  the button once the window is closed). Without the change there is no such line.
- `cargo nextest run -p lumap-control --all-features -E 'test(/http_client/)'`:
  `the_mcp_bridge_hands_over_the_largest_view_whole`. Without the change the bridge answers
  "the answer is larger than 1048576 bytes". The refusals of huge answers are now tried at the
  larger limit too.

## To check by hand in the app

- With an update ready, open a projector window: the status bar has the line and no button. Narrow
  the window: the rest of the status bar is still usable beside a line this long.

## To check on the real rig

- Set the companion's view to 1920 x 1080 with a photo on the wall and ask an outside AI for
  `companion_view`: it gets the picture.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- A room that starts by itself is in show mode, so it still hears nothing: the to-do says the line
  never shows during a show. Only a room with a projector window open outside show mode gains it.
- The line has no "Later" or "Skip". "Later" pressed before the projector was opened is kept.
- The limit is 12 MiB for every answer the bridge reads. The largest view is 1920 x 1080 x 4 bytes,
  and the PNG writer stores a picture as it is when it cannot be made smaller (read in the `png`
  crate), so 11.1 MB in base64. The address is the one the person gave the bridge, and one answer
  is read at a time, so a server that lies can cost 12 MiB, not more. `webhook.rs` keeps 1 MiB.
- An AI's own program may refuse a picture this large; the to-do's other cure (a smaller picture)
  would need an image crate in `lumap-control`, which has none.
- The new bridge test turns 8 MB into base64 in a debug build inside the bridge's 10 seconds.
- `let read_response = |r| super::read_response(r, MAX_BODY_BYTES);` in the first test: one type
  of reader for all its calls.

## Left on the to-do

- 3 (a replaced sound keeps playing the old one): true, in a file the sound crew holds.
- 4 (repairs written during a live show; one long status line): needs a decision, and a place for
  the sentences that do not fit. The to-do says what was found.
