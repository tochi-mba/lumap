---
updated: 2026-12-30
related: [go-live.md, when-something-fails.md, ../reference/troubleshooting.md]
---
# The go-live check

Every line you can see before you go live, what it means, and what its button does.

**Go live** or `F10` opens the check. Lines that are not ticked come first, but for the one about a computer
screen, which is at the end. They are advice: you can always
press **Go live anyway**. In the lines below, P1 stands for the name of your projector.

## Projectors, content and the file

| The line says | What it means | The button |
|---|---|---|
| *No projectors yet* | The show has no projector. | **Open Rig** |
| *Every projector is off in show mode* | All of them are switched off, so nothing would light. | **Open Rig** |
| *P1 has no display yet* | lumap does not know which display P1 is. | **Place on free displays**, or **Open Rig** when too few are free |
| *No surfaces yet* | There is nothing to show content on. | **Open Design** |
| *1 surface still shows a test pattern* | A surface has no content of its own yet. | **Choose content** |
| *Missing on the disk: ...* | A picture or film was moved, renamed or deleted. | **Choose content** |
| *Cannot be shown: ...* | The file is there, but lumap cannot read it. | **Choose content** |
| *Video needs ffmpeg, and lumap cannot find it* | Films cannot play. | **Open Settings** |
| *Not saved yet: lumap keeps a draft until you save* | The show has no file. | **Save the show** |
| *Unsaved changes* | The file is older than what you see. | **Save the show** |
| *No cues: GO has nothing to fade to* | GO will do nothing. | **Store the first cue** |
| *This show waits for your say on ...* | Some things in the show need your yes on this computer. They stay off until you answer. | **Answer now** |

## The room and the camera

| The line says | What it means | The button |
|---|---|---|
| *The room scan of P1 is missing. Scan the room again.* | The scan's files are gone. | **Scan again** |
| "... so the scan does not fit" | The camera's picture has another shape, size or direction than when it scanned. | **Cut the bars again** or **Scan again** |
| *Not checked with the camera since the scan* | Nobody has looked whether the projectors moved. | **Check with the camera** |
| *Moved since the scan: P1 (12 px)* | P1 was bumped. | **Re-align** |
| *The camera moved since the scan* | The camera was bumped, not the projector. | **Scan again** |
| *Projector position not checked since opening* | The quick check has not run yet. | **Check position** |
| "P1 has moved since its scan ..." | The quick check found that P1 was bumped. | **Re-align** |
| "On the wall, P1: ..." | Something looks wrong on this wall: light past an edge, glare, or thin lines out of focus. | **Open Design** |
| *Camera trouble: ...* | One of the show's cameras sends no usable picture. | **Open Rig** |
| *The camera is turned off, so camera zones and hands will stay still until you turn it on again.* | You turned the camera off (or its saved setting could not be read and stayed off to be safe). | **Turn the camera on** |

The first time you open the sheet of a scanned show, lumap makes the quick check: a short white and black
flash that the camera looks at. It needs an open projector window. In daylight, or with somebody in the light, it says that it cannot tell. That line
is ticked and holds nothing up.

## Sound, controllers and the computer

| The line says | What it means | The button |
|---|---|---|
| *The music has lost a file: ...* | A song was moved, renamed or deleted. | **Open the music** |
| *The music needs ffplay beside ffmpeg, and lumap cannot find it* | The songs cannot play. | **Open Settings** |
| *An ambient sound has lost its file: ...* | A sound of the ambient scene is gone. | **Open Ambient** |
| *The ambient sound needs ffplay beside ffmpeg, and lumap cannot find it* | The ambient sounds cannot play. | **Open Settings** |
| *OSC is not listening: ...* | Other programs cannot reach lumap. The line says why. | **Open Control** |
| *The MIDI port did not open: ...* | Another program may be using the controller. | **Open Control** |
| *3 controls mapped, but no MIDI port is open* | The show uses a MIDI controller that is not connected in lumap. | **Open Control** |
| *The MIDI controller ... is no longer connected* | Its cable came out. | **Open Control** |
| *Blackout is on: the wall stays dark until it is lifted* | | **Lift the blackout** |
| *The master is at 0: nothing will be seen* | | **Master to full** |
| *The laptop is on battery at 40 %: plug it in before the show* | | **Open Settings** |
| *Eco is on (...)* | Power saving dims the ambient picture and slows the previews. | **Open Settings** |
| *The computer is busy ...* | The picture will stutter. The line names what is heaviest. | none: close other programs |
| *lumap is drawing without a graphics card ...* | The wall may stutter. | none: update the graphics driver, then start lumap again |
| "... uncovered, guests will see it" | A computer screen is on the wall for all to read. | **Cover** |

## When every live show is recorded

| The line says | What it means | The button |
|---|---|---|
| *The show will not be recorded: lumap cannot find ffmpeg* | lumap writes films with ffmpeg. | **Open Settings** |
| *There is no camera: the show is recorded from when one is connected* | Plug one in at any time. | **Open Rig** |
| *The camera sends no picture, so the show cannot be recorded* | | **Open Rig** |
| *The camera's picture is stuck, so a film of the show would stand still* | | **Open Rig** |
| *The camera does not see the wall, so a film would not show the show* | Turn it to the wall. | **Open Rig** |
| *The wall is burnt out in the camera's picture: press Test shot* | The film would be white blobs. See [Record the show](recording.md). | **Open Rig** |
| *The camera sends few pictures a second, so a film would look jerky* | | **Open Rig** |
| "Waiting for the camera - wake the phone and open its camera app ..." | The phone sleeps. The film starts with its first picture. | none: wake the phone |

## If it goes wrong

Most lines that are not ticked have a **?** too, which opens help for them. Longer answers are in
[Troubleshooting](../reference/troubleshooting.md#the-go-live-check).
