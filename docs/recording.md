# Recording the show

Part of the [lumap manual](manual.md), chapter 8, The camera.

*Record the show* on the **Recording** card in Perform (or `R`, `/record/start`, the phone remote's button) films
the wall through the show's camera into a video file: H.264, 30 pictures a second, the camera's
own size up to 1920x1080, **with the show's music** (AAC) when music played. *Record shows*, there and in Settings, chooses
which shows are recorded without being asked: *Never*, *Ticked in the playlist* (the shows
with *Record this show* ticked in the **Show playlist**) or *Every live show* (from going live
until the show ends, a whole playlist as one film; the check before going live then holds the
camera open and says whether it is ready). While it records, a **REC** pill with
the running time is in the top bar and on the show-mode screen.

- **Only where the projectors show.** With a scan, the film is cut to the part of the
  camera's picture where the projectors show: around the visible surfaces as the scan places
  them in the camera's view (the projectors' light alone when no surface is mapped, which
  also takes in what spills onto the floor), with a little room round it, at the camera
  picture's own shape (a 16:9 camera gives a 16:9 film, never stretched); it follows the
  camera when the camera has moved since the scan. Without a scan, or when the projection
  fills the picture anyway, the whole picture is recorded. For a recording made before this,
  `lumap crop-recording "<video>" <show>.lumap.toml` writes `<name> - cropped.mp4` beside it,
  cut the same way, and leaves the recording as it was.
- **Where the files go.** `recordings` beside the show file, named `<show> - take 01.mp4`,
  `take 02` and so on. A show that is not saved yet records to `lumap` in your Videos folder.
  *Recordings folder* in Settings chooses another place for every show.
- **The camera is the one the show uses.** Scans, camera content and the recording share one
  picture; a recording never opens the camera a second time. The film starts with the first
  picture of the room: while a phone is still connecting the pill says *waiting for the camera*.
  If the camera drops out or a phone locks itself, the film runs on with the last picture (or
  the phone's own sign) until the camera is back, and the result says for how long there was no
  picture.
- **A camera that runs behind.** What a phone shows is what the wall showed a moment ago, so
  after you stop, the recording goes on for the lag the last scan measured and a second more
  (two and a half seconds when it was never measured, ten at most). The end of the show is in
  the film.
- **The music is added when the recording stops.** The camera films without sound. While it
  records, lumap notes when the show's music starts, stops and moves, and when the film is
  written it lays the same songs under the pictures from their own files, in the order and
  with the crossfades the show played, silent where nothing played. The pictures are not
  encoded again. Sound and picture agree: the music sits as late in the film as the camera's
  pictures are (the lag the last scan measured). The pill says *adding the music* meanwhile;
  for a long show that takes some seconds. The file gets its sound under the same name only
  once the new file is complete. If the music cannot be added (a song file that has gone, a
  full disk), the silent video is kept and the result says why. A recording made while no
  music played is left exactly as it was filmed. Only the show's own music is recorded, not
  the room.
- **It cannot hurt the show.** The film is written by a thread of its own. When the computer is
  too busy to keep up, pictures are left out of the film and the result says how much is
  missing; the show is not slowed.
- **Disks.** A recording does not start with less than 500 MB free, warns under 2 GB and stops
  itself before the disk is full. If its folder stops taking the file (disk full, drive pulled,
  a 4 GB limit), it goes on once in your Videos folder and says where.
- **Whatever happens, the file plays.** While it records the file is `... .recording.mp4`, and
  it plays as it is after a crash, a power cut or a forced quit, up to its last two seconds.
  The next recording in that folder finishes such leftovers into ordinary `.mp4` files.
  Closing lumap while it records waits for the file, for up to fifteen seconds, and for the
  music to be added, for up to two minutes; after that the video stays silent.
- A recording started by hand runs until you stop it, also after the show ends. Opening or
  starting another show ends it. Updates never install while one is being written.
- It needs ffmpeg (the Windows installer brings it; see *Where ffmpeg comes from*). lumap uses
  the first H.264 encoder that ffmpeg has and that works on this computer, and MPEG-4 when
  there is none.

## Takes and beat cut

Under the recording card, *Takes and beat cut* lists the show's takes in the recording folders,
newest first, and cuts the one you choose on the bars of the show's music.

- **What a take needs.** When a recording that heard the show's music ends, lumap keeps
  `<show> - take NN.beats.json` beside it: where the music sits in the film. A take recorded
  without music, or by an older lumap, has none and cannot be cut. The show's music must have
  been listened to (making the show to music does that), so its bars are known.
- **The plan.** The bars of the music become stretches of the film, and a picture under the
  choices shows them: bright for loud bars, dim for quiet ones, the stretches the cut keeps
  underlined and a line at each cut. *Quiet below* sets how quiet a bar must be to count as
  quiet. With one camera the cut is the take from its first bar to its last; *Leave out quiet
  bars* makes it a highlight of the loud bars only. A take filmed by several cameras
  (`<show> - take NN - <camera>.mp4`) lists each with a *Wide* tick: quiet bars hold the wide
  camera and loud bars step through the others (the cameras are taken to have started
  together; lining them up by the projector's flash is still to come).
- **Making it.** *Make the beat cut* copies each piece out of the film and joins them into
  `<show> - take NN - cut.mp4` beside the take. Nothing is encoded again: every recording has a
  keyframe on each whole second, and each cut moves to the nearest one, so a cut is within half
  a second of its bar line. A take that has its music brings it along; one whose music could not
  be added gets the songs laid under the cut. A bar shows the progress; *Cancel the cut* gives
  it up and leaves nothing behind. The cut waits while a show is live or a recording runs.
- **Deleting a take.** Right-click the chosen take's *Film* line, its *Cut* line or the last
  recording's line for *Delete this take*. A dialog names the film and its size and says it
  cannot be undone; *Keep it* is the default (Enter and Escape keep the file), *Delete for good*
  removes the take's films and their beat maps, and its beat cut only when *Delete its beat cut
  too* is ticked. A take being recorded or cut cannot be deleted until that is over.
