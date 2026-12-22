# film-kit-picker-through-chooser: every file box waits on a thread of its own, one at a time

The brief called this `file-boxes-off-the-draw-thread`; no to-do has that name. Most of what it asks was there already: `LumapApp::choose` opens a box on a thread, a frame takes the answer, a second request says "Choose a file in the box", and none opens in a live show. Two things were not: the film kit opened boxes of its own, and on macOS every box held the frame.

## Files changed
- `crates/lumap-app/src/editor/panels/dialogs_io.rs`: `NativeDialogs` always works on a thread. On macOS that thread has the next frame open the box with rfd's async call, and waits for the answer itself.
- `crates/lumap-app/src/editor/chooser.rs`: a frame runs what the box's thread asks of it, unless a show is live.
- `crates/lumap-app/src/editor/panels/steps/{film_kit,game_kit}.rs`, `panels/mod.rs`, `frame_actions.rs`, `live_camera.rs`: the film kit asks through `Actions` and `choose`; its own thread is gone.
- `CHANGELOG.md`.

## Tests written (name, and the exact command that runs them)
`cargo nextest run -p lumap-app --all-features -E 'test(/film_kit|a_box_only_the_frame|frames_go_on_while|picker_continuation|songs_picked_after|game_card_toggles/)'`
- `the_film_kit_s_boxes_are_the_app_s_own_and_their_answers_are_used`: before, the scripted answers were never asked for.
- `the_film_kit_opens_no_second_box_and_its_frames_go_on`: before, `choosing` stayed empty.
- `a_box_only_the_frame_may_open_is_opened_there_waited_for_elsewhere_and_never_live`: the macOS road with a fake box; before, there was none.

## To check by hand in the app
- Windows: Open, Save as, Add media, the film kit's three boxes. The projector's picture keeps moving while each is open. Close lumap with one open: it goes at once.
- macOS: the same, and start lumap with the Open box asked for (`--open-show`).

## To check on the real rig
- Open a box, then go live from the phone: where is the box? See below.

## Least sure of
- macOS, all of it: read in rfd 0.16.1 (`backend/macos/modal_future.rs`), never run. rfd panics when an async box is asked for off the main thread with no event loop running, and a panic ends a release build. So it is asked for on the main thread only, where rfd falls back to a box that waits.
- macOS shows the box as a sheet on the app's main window, or its first window when it has none. No parent is given, so a projector window clicked last could get it, outside a live show.
- Windows and Linux: no parent window is given (as before), so the system places the box. The code cannot say it is never over a projector's window. In a live show no box is opened; one that was open when the show went live stays until the person closes it, and its answer is dropped.
- Closing with a box open: nothing joins the box's thread, read and not tested.
- On macOS a box opens one frame after the press. If nothing asked for that frame, it would open at the next movement of the mouse.
- `impl Future` from rfd is taken to be `Send`: its backends return `Pin<Box<dyn Future + Send>>`.

## Left on the to-do
- Nothing of its own. A box open when a show goes live is not closed: rfd has no call for it.
- `one_lumap.rs` shows message boxes before the window exists; no frame waits for those.
