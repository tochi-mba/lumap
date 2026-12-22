# a-long-film-is-not-a-dead-disk

Written 2026-12-22, not built or run. **The dangerous kind**: it decides when a disk is given up,
and what is done with a person's film then. It stands on `recorder-leftovers-are-its-own`, which is
not proved either. It needs a reader who did not write it before it lands.

What was decided:

- **Signs of life, not a longer wait.** The thread that writes gives a sign each time a step that
  touches the disk comes back, and while ffmpeg copies the film a small thread looks at the copy
  five times a second and gives a sign when its size or its time of writing has changed. The
  recorder gives a writer up after 15 s with no sign. A copy that goes on may take as long as it
  needs.
- **Why that ends.** The copy cannot grow past its film, there are only so many steps, and the
  quiet allowed on top is fixed. If the disk hangs whoever looks at the copy, there is no sign
  either.
- **One stretch gets more quiet than 15 s, and it is a timeout.** When nine tenths of the copy are
  there, ffmpeg goes through it once more to put its index at the front. It does not grow then, and
  Windows may not say that it is written to. That stretch gets 15 s and a second for every 2 MB of
  film, the pace ffmpeg's own limit allows. It is reached only by a copy that was seen to grow.
- **Two steps have a time of their own**, since they end by themselves: starting an encoder (100 s
  more) and ending one (10 s more).
- **A disk that never answers ends the take now.** Before this the recorder waited for the stuck
  thread for ever and said nothing at all. Now it says "its disk stopped answering before the film
  was finished", names the film as it is on the disk (`... .recording.mp4`, which plays), says the
  music could not be added, and lets the thread go.
- **A writer that was given up takes no further step.** Giving up and going on are decided under
  one lock (`Alive::step`). If the disk comes back, the thread removes, renames and writes nothing,
  and leaves the mark, so a later recording in that folder finishes the film.
- **"Its encoder was ended by force" is said only when one was**, and only after that encoder had
  15 s. A recording stopped while an earlier film was being finished used to be ended at once.

No words in lumap-app changed: the card says "Finishing the recording" and the pill "REC finishing"
for as long as the recorder is at it.

## Files changed

- `crates/lumap-sources/src/recorder/alive.rs` (new): `Alive`, the writer's signs; `Vital`, the
  recorder's look at them.
- `crates/lumap-sources/src/recorder/mod.rs`: `poll_with` and `line_up`.
- `crates/lumap-sources/src/recorder/writer.rs`: the steps; what a film is called until it is
  finished (`Report::so_far`, `Report::unfinished`); when the encoder was started.
- `crates/lumap-sources/src/recorder/files.rs`: `finish`, `leftovers`, `settle_marked` and `tidied`
  take the signs. Its own tests changed only in the argument they pass.
- `crates/lumap-sources/src/recorder/angles.rs`: another camera's writer is looked at the same way.
- `crates/lumap-sources/src/recorder/finish.rs`: `name` is seen by its neighbours.
- `crates/lumap-sources/src/recorder/alive_tests.rs` (new).
- `todo/`: one new to-do (`a-given-up-copy-is-stopped`), a note on this one and on
  `a-finished-film-is-on-the-disk`.

## Tests written

`cargo nextest run -p lumap-sources recorder::`

In `recorder::alive_tests`:

- `a_film_that_takes_a_minute_to_finish_gets_its_music_and_no_disk_is_blamed`
- `a_disk_that_never_answers_again_is_said_once_and_nothing_is_touched_afterwards`: compares the
  whole folder before the verdict, after it, and after the disk has come back, with a copy that
  then fails and one that then is whole.
- `another_cameras_film_that_a_dead_disk_kept_from_being_finished_is_named`
- `an_encoder_started_long_after_the_stop_gets_its_time_and_one_not_freed_is_given_up`
- `a_copy_that_is_all_there_gets_the_time_to_be_put_in_order_and_no_more`
- `a_writer_that_was_given_up_finishes_no_earlier_film_either`

The first three go through `Recorder` with its real thread and a clock of the test's own. The copy
is held up by a stand-in in that file around `FakeEncoders`, so `record/fake.rs` is unchanged. The
hung-disk tests in `finish_tests.rs` and `tests.rs` are unchanged and by reading still hold.

## To check by hand in the app

- Record 20 minutes or more with music onto a slow USB stick and stop. "Finishing the recording"
  stays until the film is there, then the result says the music is in it.
- Do the same and pull the stick while it finishes. Either ffmpeg fails and that is said, or after
  15 s without a sign (longer near the end, see above) the disk is said to have stopped answering.
  The show runs on without a stutter meanwhile.

## To check on the real rig

- The first check on Windows with the real ffmpeg: this shows whether the copy is seen to grow
  there, and whether the stretch near the end fits in its time.
- A network drive whose server is switched off while the film finishes: said once, and a recording
  into another folder starts afterwards.

## Least sure of

Where a timeout decides:

- `alive.rs`, `Alive::give_up`: 15 s with no sign, and the step's own time. A stick that stalls for
  more than 15 s in the middle of a copy and then goes on is still called dead.
- `alive.rs`, `Vital::look`: nothing is judged until 15 s after the stop; an encoder is ended 15 s
  after the stop or after it was started, whichever is later. A computer that sleeps while a film is
  finished may count the sleep as quiet and call the disk dead when it wakes.
- `alive.rs`, `room_for`: nine tenths, and 2 MB a second. On Windows, where the time of writing may
  stay old while a file is open, this is all that covers the second pass.
- `writer.rs`, `START` (100 s) and `FINISH` (10 s).
- Not changed: ffmpeg's own limit for the copy (30 s and a second for every 2 MB). Its two passes
  are both inside it, so a stick slower than about 4 MB a second can reach it. The film is then
  kept as it was written, and still gets its music.

Where a thread waits:

- `alive.rs`, `follow`: sleeps 200 ms between looks. It may be stuck in the disk for good, and
  nobody waits for it.
- `mod.rs`, `poll_with`, and `angles.rs`, `collect`: join a writer's thread only when it was not
  given up. A thread that was given up is left, holding the lock on its film's mark: until it ends
  or lumap is closed, no recording finishes that film.
- `mod.rs`, `finished_take`: still waits without limit for the thread that adds the music. A disk
  that dies then is not said until ffmpeg's own limit ends it, or never. Not part of this to-do.

Where a file is written, renamed or removed: no new line does it. The old ones (`finish`, `tidied`,
`renamed`, `settle_marked`, `open_in`, `FileMark::settle`) now come after a step that was allowed.

- A step that was allowed and then hangs cannot be called back. If removing the part file hangs for
  15 s after the film was finished, the result names the part file, and the finished one is there.
- When a claim hangs and the writer is given up in it, an empty `.recording.mp4` may be left.
- ffmpeg itself is not stopped when the writer is given up: if the disk comes back within ffmpeg's
  own limit it goes on with its copy, and `Ffmpeg::tidy` removes that copy if it fails. It is
  outside `recorder/`: see `a-given-up-copy-is-stopped`.
- After an encoder was ended by force, the writer still makes the ordinary film on that same disk,
  as before; the hung-disk tests ask for that. If it hangs there too it is now given up.

Also:

- What was wrong with the picture is not said of a film whose writer was given up.
- `poll_with` is close to clippy's limit of 100 lines.
- `writer.rs`, `publish`: now copies the list of files and notes on every round.
- `mod.rs`, `line_up`: the match on `(theirs.files.last(), theirs.problem)` borrows one field and
  moves another.
- A disk that dies while no one has asked the recording to stop is judged only after the stop, as
  before.

## Claims in the to-do that did not hold

- "Set killed only when something was killed" is not enough. A copy that never came back was never
  said to be anything: the recorder waited for ever. Without the giving up, that would stay.
- "A disk that really stopped answering is still said" was true only when the encoder was the one
  that was stuck and ending it freed the thread.
- "Is not written to again" is true of the music and the small files only, see above.

The rest held: the 15 s whatever there was to end, the encoder let go of before the copy, and the
copy's 30 s and a second for every 2 MB (in `Ffmpeg::tidy`, which `files::finish` calls).

## Left on the to-do

- Build it, run the tests, and have it read by someone who did not write it.
- `docs/perform/recording.md`, "Disks", in place of the sentence that begins "If the disk stops
  answering altogether": "A long film on a slow disk can take minutes to finish: lumap waits as long
  as it goes on. If the disk stops answering altogether, lumap gives up once nothing has moved for
  fifteen seconds (longer near the end of a big film) and adds nothing more to the take: it has no
  music and nothing to cut it to the beat by, and the result says so and names the file." Then
  `cargo xtask docs`.
- `CHANGELOG.md`, under fixes: "A long recording that takes a while to finish keeps its music and is
  no longer reported as a disk that stopped answering; a disk that really did is now always said."
- Closing lumap still waits 15 s for a film to be finished (`CLOSE_WAIT` in lumap-app), so closing
  under a long one leaves it for the next recording to finish, without its music.

## Second reading

Read 2026-12-22 by someone who did not write it. Nothing was built or run. What is said above under
"Least sure of" about a computer that sleeps, and about removing the part file, is changed by this.

Changed (small, but in the logic that decides, so somebody else should read these lines):

- `files.rs`: a disk could hang in a look (a size, "is it there") and the writer, given up in it,
  then removed or renamed all the same. The permit is now asked again right before each: `finish`
  (an empty part file, the part file of a finished film), `renamed`, `give_back`, and in
  `settle_marked` the part file, the half film with sound and the mark. `leftovers` asks for each
  name, which is also a sign of life in a big folder.
- `writer.rs`, `fill`: a writer that was given up in a write sends no further picture.
- `writer.rs`, `close`: the sign is given before the encoder is let go of. The other way round, a
  frame between the two found no encoder to end and a long quiet, and gave up a disk that had just
  answered.
- `alive.rs`, `Vital`: quiet is counted only since the stop and only while somebody looks, at most a
  second a look (`GLANCE`). A sleep no longer makes a dead disk. While a recording is finished the
  app looks ten times a second or more, minimised too, so 15 s stay 15 s.
- `alive_tests.rs`: the tests look once a second instead of jumping; the minute-long film has a sign
  only every ten of those looks; the growing copy is written to until it is seen (whoever looks
  could begin after the one byte). New:
  `a_computer_that_slept_while_a_film_was_finished_blames_no_disk`.

Each step that touches the disk, and its permit:

- Behind one of their own: the copy, removing the part file, renaming it, the empty file under the
  finished name and taking it away, removing a leftover, starting and ending an encoder.
- Several things under one permit, so the later ones still happen if the first hangs and comes back:
  making the folder, the empty part file and its mark (`open_in`; better so, since an empty part
  file without a mark would stay for ever); removing the part file and its mark after an encoder
  that would not start; `FileMark::settle`, which looks whether the film is gone and then removes
  the mark.
- Not behind it: what ffmpeg does by itself, and `Ffmpeg::tidy` removing its copy when it failed.
- Not in it at all: laying the music and the small files (`finish.rs`, `sound.rs`). They begin only
  when no writer was given up and no encoder was ended.

What the result can say that is not so, when one allowed step hangs and then comes back:

- Hung in removing the part file: it names `... .recording.mp4`, and the film is under its finished
  name only.
- Hung in renaming it, after a copy that failed: the same.
- Hung in the copy: the named file is there and plays, and there may be a whole second film, a half
  one that ffmpeg removes, or an empty one under the finished name. The next recording in the folder
  then finishes the named one as `(recovered)`.

The frame loop: `poll_with` takes only locks that are held for work in memory, and joins only threads
that have ended or have already said how it went. The one wait that can be long is `Killer::kill`,
which is older; this change calls it at most once for each writer, as before.

The thread that looks at the copy holds no lock while it looks and only the signs otherwise. Nobody
joins it. It ends within a fifth of a second of its copy ending or its writer being given up, or when
the disk lets go of it. There is one for a copy, so at most one stuck for each recording given up.

`room_for`: at 16 Mbit/s, the most a 1080p film gets, 10 minutes are 1.2 GB and 600 s, and 3 hours
are 21.6 GB and 10,800 s. No overflow. So a disk that dies in the last tenth of a three-hour film
is said only three hours later: see `a-dead-disk-late-in-a-long-film-is-said-sooner`.

Ending an encoder: one that is stuck while pictures are written is still ended 15 s after the stop.
Not ended by force are one that hangs while it starts (given up after 115 s) and the second one of a
recording that moved on after its first was ended (given up; it ends when its writer comes back).

Tests, by reading: the minute-long film, the dead disk, the other camera and the sleep go through the
real `Recorder`; the other three drive `Vital`, `Alive` and `files` directly and could not be compiled
against the old code. The minute-long film, the dead disk and the other camera would fail on the old
code (blamed after 15 s, or never over). The sleep would fail on the writer's commit: one jump of eight
hours was all quiet. The two hung-disk tests are unchanged and hold: they never look on for 15 s, so
the writer is ended by force and not given up. No test reaches the new permits in `files.rs` or the
check in `fill`: that needs a disk that can hang in a look. The minute-long film takes about a second
and a half of real time, for the looks at its copy.

`recorder-leftovers-are-its-own` is not weakened: the mark is put, locked and compared as before, it
stays when a writer was given up, and it is held until that writer's thread ends.

As a compiler: `poll_with` is 94 lines by clippy's count. The closure `others` and the match in
`line_up` (one field borrowed, another moved, `Outcome` has no `Drop`) are allowed. Most likely to be
rejected: nothing I could name.

New to-dos: `a-sleep-ends-no-encoder`, `a-stuck-recording-lets-the-camera-go`,
`a-dead-disk-late-in-a-long-film-is-said-sooner`.

Verdict: needs one more reading, of the second commit only; then ready for the proving lane.

## Last reading

Read 2026-12-22 by someone who wrote neither commit. Read only: nothing was built or run. No code
was changed.

- **A permit is no guard.** `Alive::step` returns a `bool` and lets go of its lock before the step
  begins, so no lock on the signs is held over the disk. The recorder's poll waits only for locks
  held for work in memory. `Vital::look` holds the lock on the encoder's handle while it ends the
  encoder; only the writer waits for that one.
- **A refused permit leads to nothing more.** `finish` returns `None`, or the part file's own name
  when it was refused in `renamed`; `close` asks once more after it and returns before the mark, the
  report or another file is touched. `settle_marked` returns `Left` or skips its removal, `leftovers`
  stops at the next name, `open_in` returns an error and `open`, `broke` and `end` each see that the
  writer was given up. Nobody tries again. What is left is the film with its mark, which the next
  recording in the folder finishes.
- **When the permit is refused after a whole copy**, both films stay, and the next recording makes a
  second whole one, `(recovered)`. When it is refused in `renamed` or `give_back`, an empty `.mp4`
  stays under the finished name for good. Neither loses a film.
- **`fill`**: nothing feeds it through a queue; it takes the camera's newest picture. A slot is
  counted only after its write came back.
- **`close`**: the handle is gone before the encoder is told to finish, so a forced ending never
  meets one that has finished. A frame between the sign and that line can still end the encoder of a
  writer that came back at that instant, 15 s or more after the stop: the same as a frame a moment
  earlier. For the same reason `Killer::kill` cannot meet `Run::end_unless` on this encoder, so the
  wait that `a-given-up-copy-is-stopped` fears on the frame loop does not arise from here.
- **Whoever looks seldom gives up late.** A look adds a second at most, so a dead disk takes at least
  fifteen looks after the first, however long lies between them (and one more for each second of a
  step's own time). Someone who looks once a minute needs a quarter of an hour, and someone who stops
  looking never gives up. Today only the app holds a `Recorder`, and it asks for frames for as long as
  a recording is active, so 15 s hold there. Anything else that uses one has to look every second.
- **The two hung-disk tests** hold, by reading: `killer` is set and its encoder was started before the
  stop, so at 15 s the plain clock ends it. Every later poll is at that same moment and adds no quiet.
- **`alive_tests.rs`**: no assert is weaker. Quiet comes from the tests' own clock; real sleeps only
  wait for something to happen, for ten seconds at most. The minute-long film takes about a second and
  a half, the others well under one.
- **What no test reaches**, more exactly than above: `finish` after a copy and the loop in `leftovers`
  are reached with a refused permit, but the code before the second reading would pass those too. The
  refusals in `renamed` and `give_back`, for an empty part file, and all in `settle_marked`, and the
  check in `fill`, are reached by none.

Verdict: ready for the proving lane. Nothing here is proved until it is built and its tests are run.
