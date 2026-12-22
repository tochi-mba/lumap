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

## Second reading 2026-12-22

Read only: not built, not run. This replaces what is said above of "no answer after 12 seconds" and
of a show live from its first frame.

**Found and fixed: three ways another display was still lit by itself, live.**

1. No answer from the helper. Another monitor of the projector's size in its place was held already,
   but one of another size under its name (`AsPlaced`), and any when no display was known
   (`by_name`), were lit. Now a display that is not the projector's own by its mark is held when the
   show has a mark, or when the display came during the show. A late answer still lights the own one.
2. Live from the first frame (a start-up show, or lumap started again after a crash). While the
   displays were read, the place decided. Now a projector stays dark unless its picture was already
   on a display that is still there.
3. A party with a free display. `follow_a_late_projector` leaves show mode for a moment to place a
   projector, and settled the displays then: a lost projector took another monitor. Each caller now
   settles before that.

A press is remembered as "the picture is on this display", so it holds with no answer from the
system. The memory by name alone is dropped when a display of that name comes afresh.

**Still by itself, live, and not decided here**

- A show with no mark (never opened while Windows answered) that is live from its first frame goes
  by name and place once reading is over. Nothing else is known of its projector.
- A party puts a projector that never had a display on the first free one. That is its feature.
- A swap within the two seconds between two looks at the displays, to a monitor with the same name,
  place, size and scale, is not noticed.
- The mark is the model and the connection, with no serial number. Another projector of the same
  model on the same connection is the same one to lumap. Two of one model on two connections are told
  apart by the connection: if their cables change places at the computer, the pictures do too.
- A playlist's next show keeps a picture on the display the last show had it on, when both name the
  projector alike.

**The delay.** After a replug the wall shows the Windows desktop: up to 2 s until the displays are
looked at, then 2 to 3 s of reading (at most 12). lumap has no window on a display it does not know,
so this is not black, as D6 asks. After a crash in a show the same wait now comes before the picture.

**The editor's display.** Alone and live, with the projector's name and place too: dark. No question,
as there is no other display to offer; the strip says the projector is unplugged.

**The helper** runs on a thread, in a show too, and is ended after 20 s. The frame only looks in a
channel. With no PowerShell the thread answers "nothing" at once. It is in `live_input`, one of the
three platform places.

**Outside a show** the base's behaviour is harmless: a person is setting up, and is asked after.
When a show ends with a projector held dark, its picture goes on that other display at once.

`live_safety_tests.rs` never has the displays read, so names decide there as before: it holds as
written. `during_a_show_a_picture_stays_on_the_display_it_is_on` passes on the base: a fair guard.

**Tests added**

- `during_a_show_with_no_answer_the_wall_stays_dark_and_a_person_is_asked`: fails before this at the
  2560x1440 case.
- `a_show_live_from_its_first_frame_is_dark_until_the_displays_are_known`: fails before this at "it
  is not known yet".
- `a_party_takes_no_other_display_for_a_projector_that_is_lost`: fails when `place_the_party`
  settles.

**For the lane, first**

- `cargo nextest run -p lumap-session --all-features -E 'test(/displays::/)'`
- `WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features -E 'test(/display_ask|party_tests|live_safety/)'`

Most likely not to compile: the closure given to `position` in `last_display`; the or-pattern in
`find_all`; `open_ones(&spoken_for)`. The pages in `site/docs` need `cargo xtask docs`.

## Last reading 2026-12-22

**STOP.** Read only: not built, not run. No code changed. In three rows of the table a show with a
mark lights a display that does not carry it, live and without a press on the live bar.

### The table, from the code

"Own" is a display with the show's mark (model and connection). "On" is the display the book last
recorded for the projector (`last_on`). Rows are tried from the top.

| Live | Mark | Helper | Displays | Outcome |
| --- | --- | --- | --- | --- |
| yes | yes | any | own is there and known | lights its own, but see C |
| yes | any | reading | "on" is still there | lights "on"; see A and B |
| yes | any | reading, first frame too | "on" is gone, or nothing recorded | dark, no question until the reading ends |
| yes | any | answered or none | "on" is the display found by model, place or name | stays there; see A and B |
| yes | yes | answered | same model on another connection, or another one with its size in its place | dark, asks (or stays "on" another display) |
| yes | yes | none, or silent on that display | one has its name, or its place and size | dark, asks |
| yes | yes | any, reading over | nothing fits, another display is free | dark, asks with the free one |
| yes | yes | any, reading over | nothing fits, none free, or only the editor's | dark, says unplugged |
| yes | no | answered or none | name, place or size fits, and it came during the show | dark, asks |
| yes | no | answered or none | the same, and it was there before | lights it (accepted) |
| yes | never placed | any | party, reading over, one is free | lights the first free one (accepted) |
| yes | never placed | any | no party | on no display: a small window, as before |
| yes | any | never asked (macOS, Linux) | name, or place and size | lights it: names decide there |
| no | any | reading | place, with name or size, fits | lights it |
| no | any | over | own, then model, then place and size, then name | lights it, asks after |

### Rows that break the rule

**A. Go live pressed while a new display is being read.** Outside a show another monitor comes with
the projector's old name in another place, so it is dark. `settle.rs` 474-476 clears `came`, as no
show runs. Go live within the reading: `last_display` (`settle.rs` 205) finds the old name, not in
`came`, and `unless_live` (232-234) lights it. An answer darkens it after 2 to 3 s. With no answer it
stays lit (242). Smallest change: do not clear `came` while `looking`.

**B. Placed is taken for lit.** Outside a show `settle.rs` 505-511 records every projector that has a
place, with its window open or not. Tonight another monitor of the projector's size is in its place;
no projector window was opened, so nothing asked (`asks` looks at open ones only). Go live opens the
windows (`windows_at_go_live`), 242 says "already on it", and the picture is on that monitor. The
question comes after. The same when Go live is pressed during the reading. This is the likeliest of
the three. Smallest change: outside a show, record only projectors in `open_outputs`. If the lead
holds that pressing Go live is the person's choice, B is accepted and must be written down.

**C. The own display is found, and another one is lit.** `settle_on` (`settle.rs` 300-307) writes the
new place only when the name changed. `placed_on_index` (`displays.rs` 107, 117) then chooses again
with `best_fit`: name alone ranks 4, place and size rank 3. So when the projector comes back with its
name, in another place and another size, and another display has its old place and size, the picture
goes there. Two projectors side by side can do it: one comes back at 1280x720 on the far side, and
both pictures land on the other. The base has this too. Smallest change: `settle_on` always writes
the place the display has now.

Each needs a test that fails first. None is there.

### The accepted cases

All five of the second reading's list are as the code has them. They are noted on
`show-stop-save-and-crash` with their places. The desktop after a replug is a new to-do,
`a-display-that-appears-live-is-covered-at-once`.

### When a show ends

The held projector's window opens on the other display by itself, also after "Leave it": full screen,
always on top. In it: the show's picture, with whatever the show has on the wall (a screen it shares,
a notice), and, as *Edit on the wall* is on by default, the outlines and handles. Never the editor's
window. One case covers the editor's own screen: a show with a mark, no answer at all, and the
editor's display with the projector's name and place (`by_name` takes it before it asks whether a
projector belongs there). Outside a show, so it can wait.

### The helper, and state over time

- On a thread; the frame only looks in a channel; the child is ended after 20 s
  (`device_status::output`). No `cfg` for a platform in `settle.rs`, `book.rs` or `displays.rs`.
- No answer never names a display. It is taken as "nothing known", and a marked show is held then,
  except through A and B.
- A press wins over a late answer: `place_output_even_live` drops the old mark and records the
  display, and the answer only marks the one chosen.
- Two reads: `changed` drops the first receiver, so its answer goes nowhere. A display unplugged
  during its read: the same, and it is asked again. A list with no display at all is ignored.
- An answer that leaves out a display that came during the show darkens its picture and asks.

### As compiler, and the tests

Nothing found that would not compile; `rustfmt --check` is clean on every file. The three added tests
can each fail without their fix: at the 2560x1440 case, at "it is not known yet", and, for the party,
when `place_the_party` settles outside the show. `live_safety_tests.rs` never has the displays read
(`in_use` is false), so `settle_displays` returns at once: it holds as written, by reading.
