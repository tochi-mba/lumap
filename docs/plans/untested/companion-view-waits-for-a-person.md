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

## Second reading

Read 2026-12-22, not built or run. Checked: every changed line against the source it names, each
caller of `tell_companion` and `tell_companion_as`, each way the picture is read, and the numbers
in the tests by hand. rustfmt is clean; `companion.rs` is 992 lines. No code was changed.

Safe on its own: yes. `companion_view_may_leave` is `companion_view_allowed` and one more
condition, and `withdraw_companion_view_unless_allowed` withdraws in every case it did before and
at the end of the 30 s as well. Nothing leaves that did not leave before.

Who can open the 30 s:

- Typed in lumap (`send_companion_draft`, asker `Owner`): a person, except for a program that types
  for them: `POST /lab/ui` on this computer, or `/api/keyboard` to the active window from a Full or
  Room token once the owner has turned on *Allow remote keyboard* and lumap has the focus.
- Speech (`drain_mic_events`, asker `Voice`): no route sends speech. But a program may say something
  with the mood `alert` (`CompanionCommand::Say` calls `ask_you`), and that opens the 6 s follow-up
  in which any speech counts without the wake word (`sync_question_and_face`, `decide_utterance`).
  Words not meant for the companion can then open the camera view. The rule is still narrower than
  what was there; the lead should say whether such words count.
- A paired phone on `/api/companion/tell`: needs that phone's own token. A Full or Room session
  token alone does not name a phone. An open Room invitation or a PIN does, for whoever redeems it.
- Everything else opens nothing: an unpaired link and MCP (`OutsideAi`), a guest, a bare
  `CompanionTell` (`GuestPhone`), `/api/keyboard` and `/api/clipboard` to the companion (no `who`),
  and the Co-Pilot.

The picture goes to whoever polls in those 30 s. It is not tied to the program that was asked.

Corrections to the notes above:

- "The other view modes hold no camera picture" is true only while *Let assistants see photos and
  media* is off. With it on, `hide_personal_media` returns early, and a camera shown on the wall is
  in every view mode, for any poller, as before this change. The words under the tick do not say so.
- `/lab/companion/view.png` does draw the camera with nobody asking, but the lab also serves
  `/lab/camera.png`, so the rule there would hold nothing back. Its code is in lumap-app, not in
  lumap-control.
- An MCP call wakes a frame, but only after it has copied the picture, and `GET view.png` wakes
  none. So with no frames being drawn (the home screen, a stopped frame loop) the last picture can
  be served after the 30 s. No new one is made. This was so before for a withdrawn permission.

The changed `withdrawn_camera_permission_...` test is not weaker: without the ask its second 503
would come from the new rule, and the added frame with a 200 shows that the window is open first.

Who is kept out though a person asked: someone on an unpaired link; a paired phone's keyboard;
someone who asks in the AI's own chat window, which lumap never sees; and anyone whose AI has not
read the events in the last 30 s. All follow from D12 or fail closed. The narrower reading (words
lumap answers itself open nothing) is right: those words went to no program.

The hole in `todo/keyboard-to-the-companion-says-who-typed.md` is real, and `/api/clipboard` has it
too. It was there before this change and does not open the camera view.

Watch when it compiles and runs:

- `the_camera_picture_waits_...` uses real sockets and the MCP route; its times are offsets from a
  real `Instant`, so a slow machine does not break it.
- `camera_use.rs` still names the companion as a user of the camera while nobody has asked; it
  could use `companion_view_may_leave`.
- `site/docs` is stale until `cargo xtask docs` is run.

Verdict: ready for the lane, with doubts (built and tested before it lands; speech after a program's own question; the picture can outlive the 30 s when no frame is drawn)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
