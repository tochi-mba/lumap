---
updated: 2026-12-22
related: [beat-cut.md, ../rig/camera.md]
---
# Record the show

Film the wall through the camera, with the music, and cut the film to the beat.

*Record now* on the **Recording** card in Perform (or `R`, a MIDI button, the phone remote's button) films
the wall through the show's camera into a video file that every phone and computer plays: 30
pictures a second, at 1280x720 or, from a camera that suits, 1920x1080, **with the show's music** when music
played. *Record by itself*, there and in Settings, chooses
which shows are recorded without being asked: *Never*, *Ticked in the setlist* (the shows
with *Record this show* ticked in the **Setlist**) or *Every live show* (from the moment you take a show live
until it ends, a whole playlist as one film; the check before going live then holds the
camera open and says whether it is ready, or that its picture is stuck, burnt out or not of the wall). While it records, a **REC** pill with
the running time is in the top bar and on the show-mode screen.

- **Only a person starts a recording.** The camera films the people in the room, so a program cannot
  switch it on. *Record now*, `R`, a MIDI button and a phone that joined by an invitation or a PIN
  start one, and so does a ticked show of a setlist you play. An OSC message, an automation, an outside AI (MCP),
  the companion, a hand sign or a zone tied to it with Camera learn, a button on the wall and a phone that only holds a
  link do not: lumap says why. A step Claude proposes waits for your yes on its card. The lab, which runs only when you
  start lumap with it, may start one; the **REC** pill shows as always. To stop a recording, a program sends
  `/record/stop`: that is refused to nobody but the companion. `/record/toggle` from a program does nothing, even while one runs.
- **Two things to know.** lumap takes MIDI for a hand on a controller, so a program that sends MIDI to a port lumap
  listens to can start a recording. A setlist you started films its later ticked shows too, with nobody there: the **REC** pill
  shows it, and the status line says for each that it waits for the camera, or why it is not filmed.
- **Every live show means one that you took live**, with **Go live**, `F10` or **Party now**. When lumap goes live by
  itself (it started with the computer or with `--show`, or came back after a crash) or the lab takes it live, the show
  runs and nothing is filmed. A note at the bottom says so and stays until you close it; press `R` to film the show. While the
  last recording is still being finished `R` starts nothing, and the note says to wait for that. A recording that already runs, or
  waits for its camera, goes on, and there is no note.
- **Only where the projectors show.** With a scan, the film is cut to the part of the
  camera's picture where the projectors show: around the visible surfaces as the scan places
  them in the camera's view (the projectors' light alone when no surface is mapped, which
  also takes in what spills onto the floor), with a little room round it, at the camera
  picture's own shape (a 16:9 camera gives a 16:9 film, never stretched); it follows the
  camera when the camera has moved since the scan. Only a scan made through the camera that films counts: for
  another camera, and without a scan, or when the projection
  fills the picture anyway, the whole picture is recorded. For a recording made before this,
  `lumap crop-recording "<video>" <show>.lumap.toml` writes `<name> - cropped.mp4` beside it,
  cut the same way, and leaves the recording as it was.
- **Colours, not white blobs.** A camera in a dark room takes in so much light that the projection
  comes out white. Before the show, put its brightest part on the wall and press **Test shot** on the
  Recording card. It shows what the film would show and says how much of the lit wall is pure white.
  From 15 % on that is *burnt out*, and *Set the camera for the film* appears: lumap turns the
  camera's gain down and shortens its exposure, a step at a time, until the colours are back. It
  remembers that on this computer and holds the camera there whenever it films. The camera gets its
  own settings back after each film. *Leave the camera as it is* ends that.
- **A camera that lumap cannot set.** The card says so and shows what else helps. On a phone, press
  and hold on the wall in the camera app until its light locks, then slide your finger down until the
  colours come back. *Open the camera's settings* opens the window of a webcam's own driver, where
  there is one. *Turn Master down to 80 %* makes the wall itself less bright; Undo puts it back.
- **A sharper film, where the camera can.** The first Test shot also tries a USB camera's 1920x1080
  picture. Films are made from it when it comes nearly as often as the usual 1280x720 and shows the same part of
  the room. The camera starts again for that, which takes a second or two, so a show that is live
  and watches hands or people through the same camera keeps the usual picture. Scans, and everything
  else that looks through the camera, go on getting 1280x720, so a scan you made before still fits.
  If the film gets jerky or pieces of it are missing, lumap goes back to the usual size by itself.
- **Where the files go.** `recordings` beside the show file, named `<show> - take 01.mp4`,
  `take 02` and so on. A show that is not saved yet records to `lumap` in your Videos folder.
  *Recordings folder* in Settings chooses another place for every show.
- **The camera is the one the show uses.** Scans, camera content and the recording share one
  picture; a recording never opens the camera a second time. The film starts with the first
  picture of the room: while a phone is still connecting the pill says *waiting for the camera*.
  If the camera drops out or a phone locks itself, the film runs on with the last picture (or
  the phone's own sign) until the camera is back, and the result says for how long there was no
  picture.
- **It says when something is wrong, while you can still fix it.** The **REC** pill turns amber and
  says what: *picture stuck* (the camera sends the same picture, or none, for three seconds),
  *no picture* (it is down, black, or a phone locked itself), *picture jerky* (fewer than eight
  pictures a second), *not the wall* (the camera was checked and does not see what the projectors
  light), *burnt out* (much of the wall has been pure white for three seconds) or *disk filling up*. Point at the pill, or open the Recording card, for what helps. When the film is burnt out,
  *Set the camera for the film* stands beside the pill, in a live show too.
  The film runs on meanwhile. When it is finished the result says what was wrong, for how long and
  where in the film to look: "The picture was stuck for 0:40 in all, 2 times, first at 12:04 in the
  film". A result that says nothing of the kind means that none of these happened.
- **A show that is to be recorded waits for its camera.** With *Every live show*, or a show ticked in
  the setlist, and no camera when the show starts, the pill says *REC waiting: no camera*. lumap
  looks for one every few seconds and films from the moment it is there; the result says how much of
  the show is not in the film. **Stop waiting** gives it up. If no camera comes before the show ends,
  the status line says that it was not recorded.
- **A camera that runs behind.** What a phone shows is what the wall showed a moment ago, so
  after you stop, the recording goes on for that camera's delay and a second more
  (two and a half seconds when it was never measured, ten at most). The end of the show is in
  the film.
- **The music is added when the recording stops.** The camera films without sound. While it
  records, lumap notes when the show's music starts, stops and moves, and when the film is
  written it lays the same songs under the pictures from their own files, in the order and
  with the crossfades the show played, silent where nothing played. The pictures are not
  encoded again. Sound and picture agree: the music sits as late in the film as the camera's
  pictures are. Each camera's delay is kept on this computer, from its last scan or the last sync
  flash it filmed, and each camera's film uses its own. The pill says *adding the music* meanwhile;
  for a long show that takes some seconds. The file gets its sound under the same name only
  once the new file is complete. If the music cannot be added (a song file that has gone, a
  full disk), the silent video is kept and the result says why. A recording made while no
  music played is left exactly as it was filmed. Only the show's own music is recorded, not
  the room.
- **Films from several cameras can be lined up.** The **sync flash** is half a second of light from
  the projectors at the start of each take. lumap looks for it in every film and lines them up by
  it. Once the show has more than one camera, tick *Flash the projectors to line the cameras up* on
  the Recording card. It never flashes while a show runs or while Blackout is on (the status line says so); Blackout pressed during the flash cuts it short, and that take's films are lined up as if there had been none. Choose the cameras under *Other cameras that
  film each take:* before you start; while a recording runs the choice is fixed.
- **It cannot hurt the show.** The film is written by a thread of its own. When the computer is
  too busy to keep up, pictures are left out of the film and the result says how much is
  missing; the show is not slowed.
- **Disks.** A recording does not start with less than 500 MB free, warns under 2 GB and stops
  itself before the disk is full. If its folder stops taking the file (disk full, drive pulled,
  a 4 GB limit), it goes on once in your Videos folder and says where. If the disk stops
  answering altogether, the film is ended fifteen seconds after the stop and lumap writes
  nothing more to that disk: the take has no music and nothing to cut it to the beat by, and
  the result says so.
- **Whatever happens, the file plays.** While it records the file is `... .recording.mp4`, and
  it plays as it is after a crash, a power cut or a forced quit, up to its last two seconds.
  The next recording in that folder finishes such leftovers into ordinary `.mp4` files.
  Closing lumap while it records waits for the file, for up to fifteen seconds, and for the
  music to be added, for up to two minutes; after that the video stays silent.
- A recording started by hand runs until you stop it, also after the show ends. Opening or
  starting another show ends it. Updates never install while one is being written.
- It needs ffmpeg (the Windows installer brings it; see *Where ffmpeg comes from*). lumap uses
  the fastest way of writing the film that works on this computer. Each way is tried on two
  frames before the first recording; one whose try takes longer than 20 seconds is stopped and
  the next is tried, down to MPEG-4, which every ffmpeg can write. The log says why each way
  was passed over.
