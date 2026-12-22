# The companion's camera view waits for a person

Written 2026-12-22, not built or run. **It guards consent: it needs a second reader and a built,
passing test run before it lands.**

The live camera's picture leaves lumap for 30 seconds after a person's words went to an outside AI,
and is withdrawn at the end of that. A program that only polls gets none. The other view modes
hold no camera picture and are as they were.

Who opens it: the owner in lumap, a voice in the room, a phone lumap remembers. Who does not: a
Full or Room link with no paired phone, a guest's phone, the Co-Pilot, words on `/api/keyboard`.
What lumap answers itself, a yes or no, and words that went to the Co-Pilot open nothing, because
they did not go to the program that would get the picture. That is a narrower reading of "after
each ask" than the to-do's; the reader should agree with it or say otherwise.

## Files changed

- `crates/lumap-session/src/state/companion_view.rs`: the rule (`companion_view_may_leave`,
  `let_camera_view_leave_for`, `CAMERA_VIEW_AFTER_ASK`) and the withdrawal at the end.
- `crates/lumap-session/src/state/companion.rs`: the field `camera_view_until`.
- `crates/lumap-session/src/state/companion_runtime.rs`: the frame's time goes to the withdrawal.
- `crates/lumap-session/src/state/companion_tell.rs`: a message that went to an outside AI opens it.
- `crates/lumap-session/src/state/companion_view_tests.rs`: tests.
- `crates/lumap-app/src/editor/panels/steps/companion_menu.rs`, `companion_vision.rs`: the words
  under the tick and on the menu item.
- `crates/lumap-app/src/editor/ui_tests/companion_studio_tests.rs`: a test of those words.
- `docs/rig/camera.md`, `docs/developers/companion.md` (run `cargo xtask docs` for the site).
- `todo/keyboard-to-the-companion-says-who-typed.md`: a hole found on the way.

## Tests written

`cargo nextest run -p lumap-session companion_view`

- `the_camera_picture_waits_for_a_persons_ask_and_goes_again_after_30_seconds` (over HTTP and MCP)
- `a_camera_picture_does_not_outlive_the_ask_when_the_view_mode_changes`
- `only_words_a_known_person_sent_to_an_outside_ai_open_the_camera_view`
- `a_view_that_is_not_the_camera_needs_nobody_to_ask`: a guard; it passes without the change too.
- `withdrawn_camera_permission_or_another_show_takes_the_companion_picture_down_at_once`: existing;
  a person now asks first, so that it still proves the permission and not the new rule.

`cargo nextest run -p lumap-app the_camera_tick_says_when_a_picture_leaves`

## To check by hand in the app

- AI Companion, Voice & Senses: tick *Allow AI to access live camera*; the sentence under it fits
  a narrow panel and reads well.
- With a program polling `/api/companion/events` and `view.png` in *Live camera* mode: 503; ask the
  companion something it does not know; a picture; 503 again after 30 s.

## To check on the real rig

- The camera is opened only once someone asks. How much of the 30 s does a slow or phone camera
  take to start? If most of it, the time should count from the first picture.

## Least sure of

- An idle lumap. The picture is withdrawn by a frame. The companion's source is live, so frames
  should keep coming while it is on, but not on the home screen (`ask_for_the_next_frame`): a
  picture taken inside the 30 s could then be served after it. The server should hold the time.
- That `/api/companion/tell` over the socket is in the queue when its 200 arrives, so that
  `poll_remote` finds it (read in `dispatch`, not run).
- A person on an unpaired one-tap link is taken for a program, as `companion_asker_for` already
  does, so their ask opens nothing.
- Speech from a loudspeaker counts as a voice in the room, as everywhere else in lumap.

## Left on the to-do

Not written, because the files are held or it is a lab, MCP or phone door:

- `crates/lumap-control/src/web/companion.rs`, `companion_view_response`: a refusal that says no
  one has asked in the last 30 s. The server does not know why the slot is empty, so
  `RemoteServer` needs to be told (for example `withdraw_companion_view(why: &'static str)`).
- `crates/lumap-control/src/mcp.rs`, the `companion_view` arm of `call_read_tool`: the same words in
  place of "companion view is not rendered yet; enable Companion Mode first".
- `crates/lumap-control/src/web/mod.rs`: an end time beside `companion_view_png`, checked by the
  route and by MCP.
- "Last sent" and the camera pill's words (`panels/camera_pill.rs` is held).
- `/lab/companion/view.png` (`editor/lab/images/mod.rs`) draws the camera with nobody asking.

## Changelog line

Security: the companion's live camera picture now leaves lumap only for 30 seconds after a person asks a connected AI something, by voice, in lumap or on a paired phone; a program that only polls gets none.
