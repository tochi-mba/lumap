# every-recording-start-says-who-asked: one function decides every start of a recording, and the recorder starts with nothing else

Written by reading. Nothing here has been compiled and no test run. This is the dangerous kind (the
camera, roles, MCP, OSC): a second agent who did not write it must read it before it lands.

`lumap_core::recording::may_start(Asker)` is the one function. It gives a `MayStart` (private field, no
`Clone`, made nowhere else) or the reason in a sentence. `Recorder::start` takes a `MayStart`, so a new
way to start a recording does not compile until it names an `Asker`. `Ask` stays *what* is asked
(start, stop, toggle); `Asker` is *who*. `allow(ask, who)` lets every stop pass. In the editor what was
allowed waits in `RecordDoor`, whose fields are private to `state/record_door.rs`.

Who may: the person at the computer, a joined phone, MIDI, a Co-Pilot step a person said yes to, the
lab, a ticked show of a setlist, and *Every live show* when a person took the show live. Who may not: a
link, OSC, a rule, a wall button, Camera learn, MCP, the companion, lumap's own start, and a caller that
does not say (`Unsaid`).

## Files changed

- `crates/lumap-core/src/recording.rs`: `Asker`, `MayStart`, `may_start`, `Allowed`, `allow`, `refused`,
  the reasons. `starts_a_recording` and `setting_starts_a_recording` are gone.
- `crates/lumap-sources/src/recorder/mod.rs`: `Recorder::start(plan, MayStart)`; `By` is now read from it.
- `crates/lumap-session/src/state/record_door.rs` (new): `ask_recording`, `take_recording_ask`,
  `recording_asked`, `live_show_asker`, `goes_on_live_from`, `dispatch`, `refused_before_it_runs`,
  `phone_sets`.
- `crates/lumap-control/src/web/roles.rs`, `routes.rs`: `refused_recording` asks the same function; a
  joined phone's start travels as `RemoteCommand::Asked` so that the editor knows the phone.
- `crates/lumap-app/src/editor/panels/steps/watch.rs`: the sentence on a tie's row; the list *What it
  does* offers *Stop recording* instead of *Record on or off*.
- `crates/lumap-session/src/plain_words.rs`, `settings.rs`: words.
- `docs/perform/recording.md`, `docs/perform/control.md`, `docs/developers/mcp.md`,
  `docs/developers/lab.md`, `CHANGELOG.md`.

Every call site changed, and who it says asks:

| Where | Asker |
|---|---|
| `record/app.rs` `record_key` (R) | `Hand` |
| `panels/show_mode.rs`, `panels/steps/record.rs` (buttons), `live_gamepad.rs` (a stop) | `Hand` |
| `state/command_bus.rs` `dispatch_as`, `execute_command` | from the `Actor`, or as told |
| `state/control_midi.rs` (unchanged, by its `Actor`) | `Midi` |
| The Co-Pilot's tools (unchanged, by their `Actor`) | `CoPilotApproved` |
| `state/companion_rights.rs` `run_asked_command` | `JoinedPhone` |
| `state/control.rs` `run_remote_command`, `web/roles.rs` | `Link` |
| `state/osc_queue.rs` `run_osc` | `Osc` |
| Rules (by their `Actor`), `rule_asks_for_one` | `Rule` |
| `state/control_room_ext.rs` `execute_wall_rule_action` | `WallButton` |
| `live_camera.rs` `send_camera_patches`, `state/camera_zones.rs` `test_fire_zone` | `CameraLearn` |
| MCP, the companion (by their `Actor`) | `Mcp`, `Companion` |
| `lab/act.rs` `recording`; the lab's `param` (by its `Actor`) | `Lab` |
| `playlist.rs` (a ticked show) | `Setlist` |
| `record/show.rs` `follow_show` | `LiveShow { by_a_person }` |
| `state/control.rs` `handle_control` (everything else) | `Unsaid` |

Who took the show live is given to `enter_show_mode_by`: `panels/golive.rs`, `shortcuts.rs` (F10) and
`party.rs` say `Hand`; `editor/mod.rs` (`--show`), `state/keep.rs` (`start_up`) and `resume.rs` say
`StartUp`; `Command::GoLive` says who dispatched it. `enter_show_mode()` stays for callers with nobody to
name and counts as nobody. A setlist's next show keeps it (`goes_on_live_from`).

To make again, not done: `cargo xtask docs` (`site/docs`). Until then the stale-page check fails.

## Tests written (name, and the exact command that runs them)

`cargo test -p lumap-core recording::` (new; none of the types exist without the change):
`only_a_person_or_what_a_person_set_going_may_start_a_recording`, `everybody_may_stop_a_recording`
(a stop, for every variant), `a_program_whose_toggle_is_refused_is_told_how_to_stop_one`,
`an_actor_is_a_person_here_only_when_it_is_one`,
`only_a_start_a_toggle_and_active_on_could_start_a_recording` (the old table, asked of `refused`).

`cargo test -p lumap-session recording_doors_tests`: `a_zones_test_starts_no_recording_and_says_so_and_may_stop_one`
(before, `test_fire_zone` asked for the start), `a_live_show_knows_whether_a_person_took_it_live` (before,
nothing kept who did). The older tests there, in `osc_queue_tests.rs` and in `control_tests.rs` read
`recording_asked()` where they read the field; `control_tests.rs` asks as `Midi`.

`cargo test -p lumap-app recording_askers_tests`: the app's real `Recorder` with `FakeEncoders`. The
tests marked * fail without the change by what they see. The others hold doors that were right already:
they fail when that asker's arm in `may_start` is turned round, not on the old behaviour.

- `the_key_starts_and_stops_a_recording`, `a_midi_button_starts_and_stops_a_recording`,
  `an_approved_step_of_the_co_pilot_starts_and_stops_a_recording`,
  `the_labs_recording_action_starts_and_stops_a_recording`,
  `a_phone_that_joined_starts_and_stops_a_recording` (fails also when `RemoteRole::asked` does not name
  the phone), `a_ticked_show_of_a_setlist_a_person_plays_is_filmed`,
  `every_live_show_films_one_a_person_took_live` (F10 twice; fails when F10 does not say `Hand`).
- `a_links_token_starts_no_recording_and_stops_one`, `an_outside_ai_starts_no_recording_and_stops_one`,
  `a_button_on_the_wall_starts_no_recording_and_stops_one`, `osc_starts_no_recording_and_stops_one`,
  `a_rule_starts_no_recording_and_stops_one`, `the_companion_starts_no_recording`.
- * `camera_learn_starts_no_recording_and_stops_one`,
  * `a_way_in_that_does_not_say_who_asks_starts_no_recording_and_stops_one`,
  * `every_live_show_does_not_film_one_that_nobody_took_live_and_says_so_once` (the lab, the start of the
  computer, a crash), * `a_show_started_live_from_the_command_line_was_taken_live_by_nobody`,
  * `a_tie_that_asks_for_a_recording_says_on_its_row_that_it_will_not_start_one`.

Changed: the *Every live show* tests in `record_tests.rs` and `record_show_tests.rs` take the show live as
`Hand`. The recorder's own tests start it with `by_hand()` or `with_the_show()`.

## To check by hand in the app

- *Record by itself* on *Every live show*: **Go live** films. Start lumap with `--show`: it is live, no
  REC pill, and the status line says that the show is not being filmed. `R` films it.
- Perform, Control, Camera: a tie to `/record/toggle` from an older show has the amber sentence on its
  row; the list offers *Stop recording*.
- Run a rule that starts a recording: its trace gives the reason.

## To check on the real rig

- A MIDI pad mapped to `/record/toggle` starts and stops a film.
- A hand sign tied to `/record/toggle` starts none and does not stop one; tied to `/record/stop`, it stops one.
- A joined phone's Record button works both ways; a phone with only the link is refused.
- Restart the computer with lumap starting by itself and *Every live show* on: nothing is filmed.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

Compiling:

- `state/command_bus.rs` is at exactly 1000 lines: a reformat that adds one fails `file-lengths`.
- `state/record_door.rs` holds `Editor::dispatch`, which passes `env` by value to `dispatch_as`.
- `web/roles.rs` `asked`: a match guard that borrows `command` while it is matched by value.
- The closures passed as `&dyn Fn(&mut Ui, &str)` in `recording_askers_tests.rs`.

Working:

- `follow_show` adds its sentence to the status line. Something later in the same frame may write over it.
- The app tests press `R` in show mode and wait on real threads.
- An OSC blackout runs before other messages, so the OSC test's *it was read* mark can come a little early.

Ways I can still think of that a program alone gets the camera filming:

- The lab: its `recording` action (accepted), its `param` with `/record/start` (the same asker), and its
  click on **Record now** or **Go live**, which the app cannot tell from a hand.
- Any program that moves the mouse or types on this computer, and the phone remote's trackpad and
  keyboard: `R`, **Record now**, F10 (`remote-keyboard-cannot-press-yes-in-lumap`).
- A program that holds a joined phone's key, or a Full link that lets its own phone in
  (`a-link-cannot-let-its-own-phone-in`).
- A program that sends to a virtual MIDI port: MIDI counts as a hand.
- A setlist a person set going films its later ticked shows with nobody there.
- The lab leaving and going live again within one frame while a person's *Every live show* film runs:
  `follow_show` sees no change and the film goes on.

The other way round, not filmed though a person was there: a show the companion or the Co-Pilot takes
live after a person's yes, and a shortcut icon with `--show`.

The companion's own rights refuse it everything under `/record`, a stop too. That was so before.

## Left on the to-do

- Build it, run the tests, a second reading, `cargo xtask docs`.
- `a-wall-button-can-start-a-recording` stays open: no press starts one and the reason is on this
  computer's status line, but a phone and a shortcut's address that press the button are still answered as
  if it ran, so *it says why where it was pressed* does not hold.

## Second reading 2026-12-22

By an agent who did not write it. Nothing compiled, no Rust test run; `node --test tests/remote/*.mjs`
passes (229), rustfmt, `todo.py check` and `check_site.py` are clean.

**The one door holds.** `MayStart` has a private field, no `Clone`, `Copy`, `Default`, serde or test
helper, and `may_start` is its only maker. `Recorder::start` (one caller: `record_ask`) takes it by value
and keeps it in the job. One may wait in `RecordDoor.asked` (one frame) or `live.record_next` (a film
being finished, or no camera); it is taken out once. A waiting one could be spent on a program's show when
the show ended and went live again within one frame: closed below.

| Asker | Start and toggle | Stop | Where it begins, and whether it is true there |
|---|---|---|---|
| `Hand` | yes | yes | `record_key` (R, `handle_shortcuts`); **Record now**, **Record show**; the actors `Person`, `Palette`, `Shortcut`. True, but for a program that moves the mouse or types |
| `JoinedPhone` | yes | yes | `run_asked_command` with `who`: set by the server only from the phone's own key (`caller_phone`). True |
| `Midi` | yes | yes | `handle_midi_event`: the port, and the MIDI menu's own try. A program on a virtual port is taken for a hand |
| `CoPilotApproved` | yes | yes | `service_tools`, after the card's yes; `param.set` is not read-only, so it always asks. True |
| `Lab` | yes | yes | `recording`, and `param` with `/record/start`. True |
| `Setlist` | yes | yes | `play_next_show`: a setlist begins only from the panels, never from OSC, a phone, MCP or a rule. True |
| `LiveShow` by a person | yes | yes | `follow_show`; F10, **Go live now**, **Go live anyway**, the party's sheet. True |
| `LiveShow` by nobody, `StartUp` | no | yes | |
| `Link`, `Osc`, `Rule`, `WallButton`, `CameraLearn`, `Mcp`, `Unsaid` | no | yes | the wall button's other actions run as `Person`, but none of them is `/record` or Go live |
| `Companion` | no | **no** | its rights refuse all of `/record`; older than this change |

A joined phone of any role that may set `/record/` (Full, Show) is `JoinedPhone`; the bare Full token is
`Link`, in the server and again in the editor.

Fixed:

- A person's *Every live show* film went on when a program ended the show and took the next one live
  within one frame. It ends now, and one that still waited is let go. Test:
  `the_film_of_a_persons_show_ends_when_a_program_takes_the_next_live_in_the_same_frame`.
- *This show is not being filmed* is also in the notice that stays until it is closed
  (`Editor::problem`), beside what a start already said there. It goes when the show is filmed or over.
  It says "nobody pressed Go live": "nobody at the computer started it" was untrue after a yes on a
  Co-Pilot card.
- `play_next_show` wrote *Playlist: playing* over the line about the film. The line now says for each show
  that it is recorded, that there is no camera, or that the recording goes on.
- A shortcut's address that presses a wall button was counted as run, and *Shortcut: Film* was written
  over the reason. It is `TargetFailed` now. Test:
  `a_shortcut_to_a_wall_button_starts_no_recording_and_is_not_said_to_have_run`.
- The guide says that MIDI is taken for a hand, that later ticked shows film with nobody there, and that
  the companion is the exception to *anybody may stop*.

Not right in the text above: the phone *page* is told why a wall button did nothing (its press carries an
action id, and the refusal comes back in the `done` event). A request without one, and a shortcut's
address, still get 200 before the editor has run anything.

Not fixed: `the-companion-may-stop-a-recording` (new, priority 2), the HTTP answers
(`a-wall-button-can-start-a-recording`), and any program that uses the mouse or the keyboard.

`command_bus.rs` is at 1000 lines; the check refuses more than 1000, so it passes.

For the lane, first:

    cargo test -p lumap-core recording::
    cargo test -p lumap-session recording_doors_tests
    cargo test -p lumap-app recording_askers_tests
    cargo test -p lumap-app record_
    cargo test -p lumap-app playlist

Most likely not to compile: `take_back_not_filmed` in `record/show.rs` (`take_if` over an array of two
`&mut Option<String>`), the match guard in `RemoteRole::asked`, and the `&dyn Fn(&mut Ui, &str)` closures
in `recording_askers_tests.rs`. Then `cargo xtask docs`.

## Last reading 2026-12-22

By an agent who wrote none of it. Nothing compiled, no Rust test run; `node --test tests/remote/*.mjs`
passes (229). No code changed.

**STOP, for one false notice.** `follow_show` (`record/show.rs`, the first `match`, `Err(why) =>
self.say_not_filmed(why)`) does not look at the recorder. With *Every live show* on and a film already
running that somebody started (`R`, **Record now**, a joined phone, MIDI, the lab's `recording`, a ticked
show), a program that takes the show live puts up "This show is not being filmed ... Press R to film it"
while the **REC** pill is on. The lab's `recording` and then `go_live` is enough. Nothing starts after it, so
nothing takes it back: it stays until **Dismiss** or the end of the show. It tells people who are being
filmed that they are not, and somebody who presses `R` as it says, and again as the status line then says,
ends the film. The first commit said it on the status line; the second made it last. Cure: say it only when
`!self.record.active() || self.record.phase() == Phase::Finishing`, with a test (film by `R`, `GoLive` by
the lab, no notice, the film goes on). Not made here: it is behaviour.

What the new code ends or drops, all of it:

- It ends a film only when all four hold: the show is live, the film is *Every live show*'s own
  (`By::Show`), it is not finishing yet, and the show is no longer one a person took live. While a show stays
  live, `live_by` changes only by leaving and going live again, so that is a leave and a go-live inside one
  frame. The end is `Recorder::stop` with the usual tail: the file is finished and kept. The status line
  and the notice say so.
- It drops a film that waits only when that film is *Every live show*'s own, in the same case. The status
  line says that it was not recorded, but gives the camera or the film before it as the reason, and the
  notice is not put up. Can wait.
- A film or a waiting start by `R`, a button, a phone, MIDI, the lab or a setlist is `By::Hand` and is not
  touched by either. A setlist's own film ends with its show, as before.
- Older than this change: a program that leaves the show ends the *Every live show* film of a person's show
  (the film belongs to the show; the status line says "Finishing the recording"). And a **Record now** pressed
  while such a film is being finished is dropped when that show is left; the status line says so.

The notice otherwise: closed by **Dismiss**, taken back by every start (`record_ask` is the only one) and by
the end of the show. It is drawn in the editor's own window (`live_error`), at the bottom in the middle;
Blackout is in the bar at the top. Nothing of it is on the wall. Its pill says *Error*, which it is not.
It takes the place of an older notice that is still up, as every notice does.

Setlist: the words come from the recorder's state at that moment (`active`, `phase`, `record_next`), not
from a kept flag. One is early: "is being recorded through the camera" is also said while the recorder is in
`Phase::Waiting`, before the first picture (a phone that sleeps), and it replaces "Waiting for the camera -
wake the phone". The pill has it right. Can wait.

Shortcut: only a wall button's own arm changed; every other target answers as before. A wall button whose
action was refused for another reason (a cue held by the GO guard, a call nobody allowed) is now
`TargetFailed` too, which is true. The phone's `done` event for a shortcut carries the word `TargetFailed`
and not the reason; the reason is on this computer's status line. The recording's reason names no path and
no token. For a press of the button on the page the reason itself is sent; for a webhook nobody allowed,
that has the address called in it, older than this change.

The one door holds: private field, no `Clone`, `Default`, serde or public maker; the makers in
`recorder/tests.rs` are tests; `Recorder::start` takes it by value and has one caller. Product code asks
`may_start` in `allow`, `follow_show` (`LiveShow`) and `play_next_show` (`Setlist`). `Hand` is given by
`record_key`, **Record now**, **Record show**, F10, **Go live now**, **Go live anyway**, the party's start and
the actors `Person` and `Palette`; the stop when the camera is marked busy is a stop. Untrue only when a
program works the mouse or the keys: the lab's pointer and keys, a phone's trackpad and keyboard, or another
program on this computer.

`file-lengths` refuses more than 1000 lines (`lines > MAX_FILE_LINES`), so 1000 passes. Over 950:
`command_bus.rs` 1000, `settings.rs` 977, `web/routes.rs` 968, `editor/mod.rs` 967, `state/mod.rs` 958.

As the compiler I found nothing wrong in `take_back_not_filmed`, the guard in `RemoteRole::asked` or the
`&dyn Fn` closures. Each test the second reading added fails without its change.

Decided by the lead:

- A virtual MIDI port that starts a film is accepted; the guide says so.
- A guest may stop the owner's film through the companion: noted on `the-companion-may-stop-a-recording`.

### For the to-do remote-hands-open-no-other-door (on the approvals branch)

That to-do is not on this branch, so this note must be added where it is:

- Remote hands (the lab's pointer and keys, a phone's trackpad and keyboard) cannot press **Record now**
  (panels/steps/record.rs), **Record show** (panels/show_mode.rs), the key `R` (`record_key`,
  editor/record/app.rs) or the Co-Pilot card's **Approve** (panels/assistant.rs). The lab records with its own
  `recording` action. **Go live** (panels/shell.rs), **Go live now** and **Go live anyway**
  (panels/golive.rs) and F10 (editor/shortcuts.rs) stay pressable, but a go-live by remote hands does not
  count as a person's for *Every live show*: it must not say `Asker::Hand`. **Play** of a setlist and the
  party's buttons are not greyed.

## The mend after the last reading 2026-12-22

The fault was there as described. Written by reading: not compiled, no Rust test run.

What changed:

- `record/show.rs:47`: a show that a program takes live gets no notice, and no word on the status line, when
  `films_or_will()` (`:81`) holds: `(record.active() && record.phase() != Phase::Finishing) ||
  live.record_next.is_some()`. `active()` is true from the asking until the file is finished, so a film that
  waits for its first picture counts. The second half is a film that waits for its turn or for a camera.
- `record/show.rs:88` `say_not_filmed`: while a film is being finished it says
  `SHOW_NOT_FILMED_WHILE_FINISHING` (`recording.rs:122`), "When the last recording is finished, press R to film
  it." In that phase `R` in a live show starts nothing and queues nothing: the first press says "press R again
  to stop recording", the second asks for a stop that is already under way.
- `record/show.rs:105` `take_back_not_filmed` takes out either sentence. `Recorder::start` has one caller,
  `record_ask`, which calls it on every start, so the lab's, a phone's, MIDI's and a setlist's are covered.
- `record/show.rs:67-76`: a waiting *Every live show* film dropped because a program put its own show in the
  place of the person's now says both things: that show was not recorded (no camera, or the last film), which
  is true of the show before, and this one is not being filmed. The notice goes up too.
- `playlist.rs:464`: the setlist repeats what the start said. A film that has just started always waits for its
  first picture, so that is "Waiting for the camera - wake the phone and open its camera app".
- The pill still says *Error*: the lasting notice has one kind. Noted on the to-do, with `R`'s wrong words while
  a film is being finished.
- `docs/perform/recording.md`, `docs/developers/lab.md`, `CHANGELOG.md`.

Tests, in `ui_tests/recording_askers_tests.rs`, and what each does on ff1375cc's code:

- (a) `a_show_a_program_takes_live_while_a_film_runs_is_not_said_to_be_unfilmed`: fails, as `follow_show` never
  looked at the recorder and put the notice up.
- (b) `a_show_a_program_takes_live_while_a_film_waits_for_its_camera_is_not_said_to_be_unfilmed`: fails for the
  same reason.
- (c) no film, the notice comes and goes with `R`: that is the older
  `every_live_show_does_not_film_one_that_nobody_took_live_and_says_so_once`. New beside it:
  `the_notice_goes_when_the_lab_or_a_setlist_starts_a_film`. **Both pass on ff1375cc**: they hold what was right.
  They fail when `take_back_not_filmed` is taken out of `record_ask`.
- (d) `a_show_a_program_takes_live_while_a_film_is_finished_says_when_r_films_it`: does not compile there (the
  new sentence); by behaviour it fails, as the notice said "Press R to film it" and `R` starts nothing.
- `a_waiting_film_dropped_for_a_programs_show_says_that_this_show_is_not_filmed`: fails, as only the show before
  was spoken of and no notice went up.
- Changed: `a_ticked_show_of_a_setlist_a_person_plays_is_filmed` expected "being recorded through the camera"
  before the first picture, which is the fault; it expects "Waiting for the camera" now. The helper
  `notice_says_not_filmed` takes either sentence.

For the lane:

    cargo test -p lumap-core recording::
    cargo test -p lumap-app recording_askers_tests
    cargo test -p lumap-app record_
    cargo test -p lumap-app playlist
    cargo xtask docs

Least sure of:

- Test (d) holds the film in *Finishing* with `FakeEncoders::stall`; past 15 s (`HANG`) the encoder is ended by
  force and the test fails on a very slow machine.
- Test (b) steps a camera that has sent nothing, and trusts the hub to keep such a stream open.
- A notice that is already up stays while a later film only waits (a setlist's with no camera, or one asked for
  while another is finished), and goes when that film starts. Until then the show really is not filmed.
- When somebody stops the film that was running, or gives up the one that waited, no notice comes: that person
  knows.
- The setlist's line is not written again when the first picture comes; the **REC** pill shows it.

For the last reader: `follow_show` (`record/show.rs:40-77`), `films_or_will` (`:81`), `say_not_filmed` (`:88`),
`take_back_not_filmed` (`:105`), `play_next_show` (`playlist.rs:461-467`), `SHOW_NOT_FILMED_WHILE_FINISHING`
(`lumap-core/src/recording.rs:120-124`), and the tests from `says_not_filmed` (`recording_askers_tests.rs:524`) to
`a_waiting_film_dropped_...` (`:669`).

## Last reading of the mend 2026-12-22

By an agent who wrote none of it, of 90415344. Nothing compiled, no Rust test run. rustfmt and `todo.py check`
are clean. No code changed; one to-do note corrected and one added. **READY for the lane.**

**1. The condition** (`record/show.rs:47`, `films_or_will` `:81`), when a program takes a show live:

| Recorder | Nothing queued | A film queued behind the last one | A film waiting for a camera |
|---|---|---|---|
| Off | notice, "Press R to film it": true, `R` starts one | not met: `start_next_recording` starts or refuses it in the tick that ends the last (`app.rs`, `tick_record`) | no notice; the pill says "REC waiting: no camera". True |
| Waiting | no notice; the pill says it waits. True | cannot be: a film is queued only while *Finishing* | cannot be |
| Recording | no notice. True | cannot be | cannot be |
| Finishing | "When the last recording is finished, press R": true | no notice; it starts by itself. **One hole, below** | the same: the camera's absence is found when its turn comes |

- The hole: a film queued with Start by a person or the lab, whose camera or ffmpeg is gone when its turn comes, is
  refused (`show.rs:165`, `app.rs` `record_blocked`). Only the status line says "Cannot record: ...", with no lasting
  notice, and the show runs unfilmed. Not silent, and rare. Can wait; on the to-do. A setlist's or a live show's film
  waits on for a camera instead, and the pill says so.
- A film that ends by itself (a full disk) in the very frame of the go-live is still seen as running, as `follow_show`
  runs before `poll_with`. The status line says how it ended. Can wait.
- No notice tells anybody to press a key that ends or drops a film. `record_ask` takes the notice back at every start,
  so "Press R" is never up over a running film.
- A film of a live show left behind cannot keep the notice back: leaving puts it in *Finishing*, or drops it.

**2. Nothing new is ended or dropped.** The one drop (`show.rs:68`) has the condition it had on ff1375cc (`a_persons` is
`leave.is_ok()`); what is new comes after it and only speaks. `films_or_will`, `say_not_filmed`,
`take_back_not_filmed` and the change in `playlist.rs` stop nothing.

**3. Repeats.** The notice goes up once per go-live that frames see. A program that leaves and goes live over and over
puts it up again each time, also after **Dismiss**: a new show each time, one notice that replaces itself and never
grows, as before this commit. The mend makes that rarer. The new notice after a drop needs a film that a person's show
left waiting, so it comes once for each of those. It is drawn only in the editor's window (`live_error`), at the bottom
in the middle; Blackout is in the top bar, and the key `B` works in show mode.

**4. The words.** `R` in a live show while a film is being finished: the first press says "press R again to stop
recording" (`record_key`), the second asks for a stop already under way and changes nothing. The section above and the
to-do left out one case: **with a film queued behind it, the second press drops the queued one**
(`record_ask`, Stop while *Finishing*). No notice sends anybody there, a person has to press twice, and it is older than
this commit. The to-do says it now. No em dash was added: "Waiting for the camera - wake the phone" (`WAKE_PHONE`,
`lab/warm.rs:21`) has a plain hyphen, which CONTRIBUTING.md asks for.

**5. The tests.** Without the mend these fail: the film that runs, the film that waits for its camera, the film being
finished, the waiting film dropped, and the changed setlist test. `the_notice_goes_when_the_lab_or_a_setlist_starts_a_film`
only guards, as its writer says. For the lane to watch:

- `..._while_a_film_is_finished_says_when_r_films_it`: from `R` to `stall(false)` must take under 16 s (the 1 s tail and
  `HANG`), about seven frames.
- `..._while_a_film_waits_for_its_camera_...`: the hub starts a stream with no picture again after 8 s (`Dark`, `FIRST`).
  The film still waits then, so a slow machine should not fail it, but the 10 s limits of `wait` and `until` hold.
- `the_notice_goes_...` with a setlist: the next show may wait up to 5 s for its sources (`NEXT_SHOW_WAIT`) of a 10 s limit.

**6. As the compiler** nothing wrong found: `leave` is borrowed by `is_ok()` and moved after; `live_show_asker` gives a
`Copy` value, so the guard's `&self` is free; every name and import exists; `no_camera` is visible to its sibling. Files
are far under 1000 lines and `follow_show` under 100. Most likely to complain: clippy on `take_back_not_filmed`.

**7. The change log and the guides** say what the code does. `cargo xtask docs` is still to run.
