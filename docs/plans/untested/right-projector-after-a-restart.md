# right-projector-after-a-restart: during a show, no other display is taken without a press

Both to-dos (`projector-opens-on-the-right-display` and this one) were already built, and their
files removed by `51103db4`. The base has the projector's own mark, the order of trust, the rule
that nothing opens on the editor's display, the questions with their buttons, and the tests. This
change adds only what was missing for a live show.

Order of trust in the base: the monitor's own mark (a digest of its device path); the same model on
another connection; another monitor of its size in its place; else wait. New: while live, only the
first is taken by itself, or the display the picture is already on. The others stay dark and the
live bar asks. While a display that came during the show is still being read (two or three
seconds), nothing opens on it.

What Windows gives (read in winit 0.30.13, `platform_impl/windows/monitor.rs`): the name is
`szDevice` of `GetMonitorInfoW` (`\\.\DISPLAY2`), not the model; the position and size are
`rcMonitor`, in pixels of the desktop. The model comes only from `display_id.rs`. macOS and Linux
have no mark, so there the name, place and size decide, live too.

D6: the wall stays dark after a lost projector, and another display needs a press. The projector's
own display still gets its picture back by itself: `live_safety_tests.rs` pins that, and
`show-stop-save-and-crash`, item 4, promises it. Asking "Carry on from here?" is item 3 there.

## Files changed

- `crates/lumap-core/src/project/display_mark.rs`: `Standing::Unsure`, never written to a file.
- `crates/lumap-session/src/displays.rs`, `displays/book.rs`, `displays/settle.rs`,
  `displays/settle_tests.rs`
- `crates/lumap-app/src/editor/display_ask_tests.rs`
- `docs/rig/projectors.md`, `docs/perform/when-something-fails.md`, `CHANGELOG.md`,
  `tryout/projector-keeps-its-own-display.md`. The pages in `site/docs` need `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-session --all-features -E 'test(/displays::settle/)'`

- `during_a_show_no_other_display_is_taken_without_a_person`: three cases. Without the change the
  picture opens on the new display at once.
- `during_a_show_the_projectors_own_display_is_used_once_it_is_known`: without the change it opens
  before the display is known.
- `during_a_show_a_picture_stays_on_the_display_it_is_on`: a guard on this change. It passes on the
  base; it fails if the memory of where a picture is (`last_on`) is taken out.

`cargo nextest run -p lumap-app --all-features -E 'test(/display_ask/)'`

- `during_a_show_another_monitor_waits_for_a_press_on_the_live_bar`: the words and the button,
  written by reading. Without the change the window opens before the press.

## To check by hand in the app

- Live, with a projector lost: the question and its button are on the live bar and can be read.

## To check on the real rig

- `tryout/projector-keeps-its-own-display.md`, steps 1 to 7.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- Whether the device path really stays the same over a restart, a dock or an adapter. If it
  changes, a live replug now stays dark until a press, where it used to come back.
- The projector's own display now comes back two or three seconds later in a show: it waits for the
  PowerShell answer. With no answer after 12 seconds, names and places decide, as before, so another
  monitor in the same place could then be taken without a press.
- A show that is live from its first frame, with another monitor in the projector's place: the
  window opens by place, then goes dark when the answer comes, and asks. The base opened it there
  too.
- "Leave it" during a show, then the show ends: outside a show the base takes the display by itself
  and asks after.
- Outside a show another monitor in its place is still used first and asked about after: the to-do
  asked for that and tests pin it. With no other display to offer there is no question, only the
  "unplugged" words.
- `open_ones(&spoken_for)` and the or-pattern in `find_all` were not compiled.

## Left on the to-do

Nothing here: neither to-do has a file on this base, so there was none to note this on.
