---
updated: 2026-12-22
related: [beat-cut.md, setlists.md, ../rig/camera.md, ../rig/several-cameras.md]
---
# Record the show

Film the wall through the camera, with the music, and cut the film to the beat.

## Before you start

- A [camera](../rig/camera.md) that sees the wall.
- ffmpeg, which the Windows installer brings. See
  [Where ffmpeg comes from](../get-started/files.md#where-ffmpeg-comes-from).
- **Perform** open, with **Cue list** chosen at the top left. The **Recording** card is there.

## Try a picture first

A camera in a dark room takes in so much light that a bright wall comes out white. Check it once:

1. Before you go live, put the brightest part of your show on the wall.
2. Press **Test shot** on the **Recording** card. It shows what the film would look like.
3. If it says that the wall is burnt out, press **Set the camera for the film**. lumap turns the camera down until the
   colours are back, and holds it there whenever it films.

**Leave the camera as it is** ends that. If lumap cannot set your camera, the card says what else helps:

- On a phone, press and hold on the wall in the camera app until its light locks. Then slide your finger down.
- **Open the camera's settings** opens the window of a webcam's own driver.
- **Turn Master down to 80 %** makes the wall itself less bright.

## Record now

1. Press **Record now**, or `R`.
2. Press **Stop recording** when you are done. With the key in a live show, press `R` twice.

You should see a **REC** pill with the time while it films. The film goes into a folder named `recordings` beside
the show, as `<show> - take 01.mp4`. **Open recordings folder** shows it.

The film has the songs from your show in it, but not the sound of the room. They are added when you stop, which can take
a moment. With a scan, the film shows only the part of the picture where the projectors are.

A recording you start by hand goes on after the show ends, until you stop it. Opening another show ends it.

Only a person at this computer (the **Recording** card, `R`, the command palette, or a plugged-in
MIDI or game controller), the owner's **Full** phone link, or OSC sent from this same computer may
start or stop a recording. During a live show, stopping from `R` or a controller needs a second
press within 2 seconds so one stray press never ends the film. Network OSC, camera movement, hand
signs, automation rules, the Assistant, MCP, the AI Companion, the Lab, and scoped phone links
(Show, Room, Guest, Game) are refused. A legacy show that still ties camera movement to recording
still opens; the tie does nothing and shows a one-time notice: *"Movement no longer starts a
recording. Use R or the Recording card."* See [OSC addresses](../reference/osc.md).

## Record every show by itself

Choose under "Record every show by itself" on the card:

| Choice | What is filmed |
|---|---|
| *Never* | Nothing, unless you press **Record now** |
| *Ticked in the setlist* | The shows with **Record this show** ticked in the [Setlist](setlists.md) |
| *Every live show* | Every show, from going live until it ends |

If there is no camera when the show starts, the pill says *REC waiting: no camera*. The film starts when one comes.
**Stop waiting** gives it up.

## Film with several cameras

1. Add the cameras in **Rig**. See [Several cameras](../rig/several-cameras.md).
2. On the **Recording** card, tick them under "Other cameras that film each take:".
3. Tick **Flash the projectors to line the cameras up**.
4. Press **Record now**.

Each camera makes a film of its own. The **sync flash** is half a second of light from the projectors at the start of the
take. lumap finds it in every film and lines them up by it. It never flashes while a show runs, or while **Blackout**
is on.

An action camera with a card in it has a button of its own, "Pull 1080p SD card clip from" and its name. It copies the
newest film off the card.

**Warning:** that ends the camera's live picture until you take its battery out and put it back. Do it when you are done
filming.

## When the pill turns amber

Something is wrong, and you can still fix it. Point at the pill to see what helps. The film runs on meanwhile.

| It says | What it means |
|---|---|
| *no picture* | The camera is off, black, or the phone locked itself |
| *picture stuck* | The camera sends the same picture again and again |
| *picture jerky* | Few pictures come: fewer than eight a second |
| *not the wall* | The camera does not see what the projectors light |
| *burnt out* | Much of the wall is pure white. Press **Set the camera for the film** |
| *disk filling up* | Less than 2 GB is left |

When the film is done, the card says what was wrong and where in the film to look.

## If it goes wrong

- **It will not start.** The disk needs 500 MB free, and lumap needs ffmpeg and a camera.
- **The disk is full or was pulled out.** lumap goes on once in the next folder it may use, such as your Videos folder, and says
  where.
- **The film is silent.** No song played, or the music could not be added. The card says why.
- **Pieces are missing.** The computer was too busy. lumap leaves pictures out of the film and never slows the show.
- **lumap or the computer stopped.** The file still plays, up to its last seconds. The next recording in that folder
  tidies it up.

## How it works

- A film has 30 pictures a second, at 1280x720. A webcam that sends 1920x1080 nearly as fast is filmed at that size. The
  first test shot tries it, never with a phone's camera app or an action camera over Wi-Fi.
- A camera shows the wall a moment late. So the film goes on for that long after you stop, ten seconds at most, and
  the music is laid as late as the pictures.
- A show that was never saved records into a folder named `lumap` in your Videos folder. **Recordings folder** in Settings
  chooses another place for every show.
- Closing lumap waits for the film, up to 15 seconds, and for its music, up to two minutes.
- `lumap crop-recording "<video>" <show>.lumap.toml` cuts an older film to the part where the projectors show, into a new
  file.
