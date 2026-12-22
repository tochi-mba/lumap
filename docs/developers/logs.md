---
updated: 2026-12-22
related: [lab.md, ../reference/troubleshooting.md, ../reference/cli.md]
---
# The logs

Read what a run of lumap left behind: how it ended, what was slow and what used the processor.

Every run of lumap writes two files to its log folder: one for people to read and one for
programs. Nothing in them leaves the computer. This page says what is in them, how to ask lumap
what they show, and how to add to them when you change lumap.

## Ask lumap what happened

```sh
lumap logs why
```

reads the last run of the app and prints a verdict: how the run ended, the first error with the
five lines before it, what was slow, what the processor and the memory were doing in the last ten
seconds, and the last minute of lines. It ends with what the file cannot tell, so nobody guesses.

| Command | What you get |
|---|---|
| `lumap logs why` | The verdict on the last run of the app |
| `lumap logs why --run 20261220-032000-4711` | The verdict on one run (the end of its id is enough) |
| `lumap logs why --json` | The same verdict as JSON, for a script |
| `lumap logs list` | Every run that is kept, with how each ended |
| `lumap logs report --out <folder>` | A folder with both files of a run, the verdict and the settings |

While lumap runs with `--lab`, `GET /lab/why` gives the same verdict for the run before this one, and
`GET /lab/why?run=<id>` for another ([The lab](lab.md)). It is read on a thread of its own, never
on the frame loop, so asking during a show does not stall the projectors.

The verdict names one of these endings:

| Ending | What it means |
|---|---|
| ended cleanly | lumap was closed the usual way |
| ended with an error | A command stopped and said why |
| crashed (a panic) | lumap's own code gave up; the verdict has the message and the place |
| restarted itself | The guard for a stuck live show, or a restart you asked for, started lumap again: `run.restarting` is the run's last line. When the new lumap could not be started, the run went on and is judged by how it ended later |
| hung, then was killed | The window stood still and never came back; the verdict names the part of the frame and what each thread was doing |
| was killed or lost power | The file stops without a word: Task Manager, a power cut, or Windows ending it |
| is still running | Another lumap holds this run's marker |

After lumap starts itself again, the new run says at its start that the run before it did not end
the way it should (`run.previous_ended_unclean`): a restart leaves the marker behind. Its verdict
still says "restarted itself". `lumap logs list` points at a run by its verdict, never by a
`.died` file alone.

A report is a folder, not a zip file, so you can read it before you send it. Your user name, the
names of media files, tokens and keys (also as JSON fields such as `"token":"..."`) are taken out
of it, and every path is cut to its file name: a show at `D:\Clients\<client>\friday.lumap.toml`
is `friday.lumap.toml` in the report. Of the settings only the plain choices are kept. Song titles that are not file names can still be in
the text of a line: read the folder before you share it. In the app, **Menu > Help >
Save a report** writes the same folder beside the log folder, on a thread of its own, and opens it;
a message says so when it is done.

## Where the files are

| System | Folder |
|---|---|
| Windows | `%LOCALAPPDATA%\lumap\logs` |
| macOS | `~/Library/Application Support/lumap/logs` |
| Linux | `~/.local/share/lumap/logs` |

Set `LUMAP_LOG_DIR` to put them somewhere else. A run has an id made of the date, the time (UTC)
and the process number, for example `20261220-032000-4711`, and these files:

| File | What it is |
|---|---|
| `lumap-<id>.log` | The lines as text, as before |
| `lumap-<id>.jsonl` | The same lines as JSON, one object a line, plus the heartbeat |
| `lumap-<id>.running` | A marker held while the run lives; removed when it ends cleanly |
| `lumap-<id>.died` | Left in place of the marker when the next run finds that this one died; a run that ends cleanly removes its own |
| `lumap-<id>.part-0001.jsonl`, `.part-0001.log` | The newest lines of a long run, once the first file is full (see below) |

`LUMAP_LOG` sets how much is written, in the usual `env_logger` form (`warn`,
`info,lumap::editor::scan=trace`). Whatever it says, the events a verdict is read from reach the
JSON file: `run.started`, `run.machine`, `run.gpu`, `run.previous_ended_unclean`, `run.panic`,
`run.hang`, `run.hang_ended`, `run.restarting`, `run.ended`, `show.opened`, `show.started` and
`show.ended`. The filter still decides what reaches the text file and the terminal. The heartbeat
is a debug line, so a quiet filter leaves the verdict without the load and frame times, and it says
so.

The newest 20 runs are kept. A run that died is kept apart from that count, up to ten of them, so
the evidence of a crash is not pushed out by the runs after it. `lumap logs` commands write no
files of their own.

### A run that lasts for days

A room that plays by itself for a week would write about 45 MB of heartbeats a day. So a run's
files stop at a size, and keep its start and its end:

| File | Its share | What it holds |
|---|---|---|
| `lumap-<id>.jsonl` | 4 MB | How the run started: the version, the computer, the graphics card, the show, then the first hours |
| `lumap-<id>.part-<n>.jsonl` | Two of 10 MB | The newest lines. When one is full, the one before it is deleted and the next is started |
| `lumap-<id>.log` and its parts | 2 MB and two of 3 MB | The same for the text |

A run's files never hold more than 32 MB together. What lies between the first file and the
oldest part kept is dropped, and the first file says so at its end: a `log.middle_dropped` line
with the times on either side of the gap (`from`, `to`) and how much went (`dropped_lines`,
`dropped_bytes`). Each part starts with a `log.part` line that counts the lines before it.

`lumap logs why`, `GET /lab/why` and a report read the first file and the parts as one. The verdict
names when the run started and when it ended, says that the middle is missing and between which
times, and adds it to what the file cannot tell: the errors and slow frames it counts are those of
the start and the end. A report has the first file and the parts joined into one file each.

Nothing is ever rewritten: the files are only added to, and moving on to the next part is one
delete and one new file, on the thread that writes the log. lumap can stop at any moment and leave
files that read: the first file and one or two parts, never three, and a part cut off in the
middle of a line reads like any other file cut off by a crash. What is dropped is read from the
parts on disk, not from the first file's last words about it.

On top of the 20 runs, when lumap starts it deletes the oldest runs while all of them together
hold more than 224 MB, so that with the run that starts the folder stays under 256 MB. It never
deletes a run that is going on, nor the ten newest runs that died: nothing marks a crash as read
yet, so those stay whatever their size.

## What a line holds

Every JSON line has the same first nine fields, in this order:

| Field | What it is |
|---|---|
| `t` | The time, UTC, to the millisecond |
| `run` | The run's id |
| `ms` | Milliseconds since the run began, on a clock that never goes back |
| `frame` | The number of the frame under way (0 before the first) |
| `level` | `ERROR`, `WARN`, `INFO`, `DEBUG` or `TRACE` |
| `part` | The part of lumap that wrote the line (a module, or a part of the frame) |
| `thread` | The thread's name |
| `event` | The event's name from the list below; `log` for a line of free text |
| `msg` | The line as a person reads it |

After them come the event's own values. Read with any JSON tool, for example
`jq 'select(.event == "frame.slow")' lumap-<id>.jsonl`.

## The events

The names are in one list, `EVENTS` in `crates/lumap-core/src/flight.rs`. Add a name there before
you use it.

| Event | When | Its values |
|---|---|---|
| `log` | A line of free text | none |
| `log.dropped` | The writer could not keep up and lines were dropped | `dropped` |
| `log.part` | The first line of each part of a long run's file | `number`, `before_bytes`, `before_lines` |
| `log.middle_dropped` | The middle of a long run's file was dropped to keep it small | `from`, `to`, `dropped_bytes`, `dropped_lines` |
| `run.started` | The run began | `version`, `kind` (`editor` or the command), `os`, `arch`, `cpus`, `pid`, `debug_build` |
| `run.machine` | The app knows the computer it is on | `os_version`, `cpus`, `memory_mb` |
| `run.gpu` | The window has its graphics card | `adapter`, `backend`, `device_type`, `driver`, `driver_info` |
| `run.ended` | The run ended the way it should | `ok`, `lasted_ms` |
| `run.previous_ended_unclean` | An earlier run left its marker: it died | `previous_run`, `text_file`, `json_file` |
| `run.panic` | A thread panicked; on disk before the process ends | `panicked_thread`, `place`, `threads` |
| `run.hang` | A frame has stood still for 2 seconds; on disk at once | `part`, `for_ms`, `threads` |
| `run.hang_ended` | That frame came back | `part`, `lasted_ms` |
| `log` *lumap has stopped answering* | A frame has stood still for 5 seconds: the part it is in, then the four parts it came through. Once the companion was told something, its answer has parts of its own: *the Co-Pilot's steps*, *the companion's answer and its voice*, *saving what the Co-Pilot spent today* (which only hands the spend to the thread `lumap-spend-keep` that writes it, so the frame never waits for the disk there) | none |
| `run.restarting` | lumap starts itself again | `why`, `stuck_in` |
| `heartbeat` | Once a second (JSON file only) | see below |
| `frame.slow` | A frame took more than two refreshes of the display; at most one line a second | `part`, `part_ms`, `took_ms`, `budget_ms`, `work_ms`, the parts in ms, `gpu_ms` and `gpu_by` (the last picture the graphics card is known to have finished, often the one before the slow frame's), `source1` to `source3` with `_ms`, `passed_over`, `on_air` |
| `show.opened` | A show file is open | `show` (the file's name), `projectors`, `surfaces`, `sources`, `cues` |
| `show.started` / `show.ended` | Show mode began or ended | `projectors` at the start; `missed`, `longest_gap_ms` at the end |
| `cue.go` | A cue started | `cue` (its number), `of` |
| `camera.lost` / `camera.found` | The camera stopped or sends pictures again | `why` |
| `source.failed` | A source could not be opened, or stopped working | `source` (its id) |
| `gpu.device_lost` | The graphics card stopped answering | `reason`, `said` |
| `autosave.saved` / `autosave.failed` | The show was saved by itself, or could not be | `draft`, `why` |
| `update.decided` | What the updater checked and what was asked of it | `what`, `asked`, `offered` |
| `report.saved` | A report folder was written | `reported_run` |

### The heartbeat

Once a second, a thread of its own writes where the time went. It keeps writing while the window
stands still, which is how a hang shows.

| Value | What it is |
|---|---|
| `frames` | Frames in that second |
| `frame_ms`, `slowest_ms` | The median frame and the slowest, in milliseconds |
| `part`, `part_ms` | The part of the frame that cost the most, and how much a frame |
| `gpu_ms`, `gpu_slowest_ms` | How long the graphics card took to put a projector's picture together: the average and the slowest, in milliseconds. `null` when nothing was measured, never zero |
| `gpu_by` | How that is known: `card`, `wait` or `none` (see below) |
| `on_air` | True in show mode |
| `slow_frames` | Frames over their budget |
| `missed`, `missed_by` | Pictures the projectors did not get, in all and by projector |
| `cpu`, `machine_cpu`, `others_cpu` | Processor use in percent of the whole computer: lumap, everything, everything else |
| `mem_mb`, `free_mb` | lumap's memory and the computer's free memory |
| `q_content` | Pictures the content thread still owes |
| `log_dropped` | Log lines dropped so far |
| `stuck_part`, `stuck_ms` | The part of the frame under way when no frame ended, and for how long |

With nothing on a wall and no show running, only every tenth heartbeat is written.

### The graphics card's time

`gpu_by` says which clock `gpu_ms` was taken by:

- `card`: the graphics card's own clock, around the pass that lays the surfaces together. This
  needs a device made with wgpu's `TIMESTAMP_QUERY`. The app does not ask for that yet, so its log
  does not say `card` today.
- `wait`: the computer's clock, from handing the picture to the card until lumap found it done.
  The card took no longer than this, but may have taken much less: lumap looks when it next hands
  the card work, which is up to a frame later, and longer when lumap itself is held up. It is
  written only during a show, because an editor at rest looks too seldom.
- `none`: nothing was measured: no new projector picture was drawn, or no show is on.

Previews, the edge blend and colour pass, and the editor's own panels are not in it. With `wait`, a
number well over a frame while `part_ms` is small points at the card; a small number clears it.

### Missed pictures

A projector asks for a picture at each refresh of its display. When one comes late, the wall
shows the last picture again. lumap counts those: the time between two pictures, divided by the
display's refresh time, minus one. Gaps of 16, 17, 50 and 16 ms on a 60 Hz projector are 2
missed pictures. The show screen says *Smooth*, or how many were missed in the last minute and
what is heavy; hover it for the numbers. `/lab/state` has them under `missed`.

## What the logs do not have

- The stack of a thread that hangs. lumap has no unsafe code and does not ask the system for
  another thread's stack. `threads` says what each thread last said it was doing, which names the
  wait in most cases.
- All the time spent on the graphics card. The parts are lumap's own time on the processor, and
  `gpu_ms` is only the pass that lays a projector's surfaces together.
- Anything after a power cut or a kill. The heartbeat is on disk within a second, so the last
  line is at most a second older than the end.

## Add to the logs

Use the `log` macros. A line becomes a named event when it carries `event`:

```rust
log::warn!(
    event = lumap_core::flight::SOURCE_FAILED,
    source = id.as_str();
    "source {id}: {why}"
);
```

- Add the name to `EVENTS` and to the table on this page (a test fails when the page lacks one).
- Never write a full path, a song title, a camera's name or a token. Write a file's name, a number
  or an id.
- Nothing may write to a file on the frame thread. A line goes into a queue of 4096 and a thread
  writes it; when the queue is full the line is dropped and counted. Only `run.panic`, `run.hang`,
  `run.hang_ended`, `run.restarting` and `run.ended` are written by the thread that says them.
- Do not print. `cargo xtask check-prints` (part of `cargo xtask ci`) refuses `println!` and
  `eprintln!` outside the command line. The terminal gets its copy of the text lines last, from a
  thread of its own: a terminal nobody reads, or a closed one, loses its copy and never holds up
  the files.
- A thread that can wait on something outside lumap says what it is doing:
  `let doing = lumap_core::flight::thread("camera reader", "starting");` and then
  `doing.now("waiting for a picture");`. A hang's `threads` value is made from these.

## Related

- [The lab](lab.md)
- [Troubleshooting](../reference/troubleshooting.md)
- [The command line](../reference/cli.md)
