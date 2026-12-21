---
updated: 2026-12-15
related: [camera.md, scan.md]
---
# A phone as the camera

Use your phone as the camera, and what to do when it runs late, stops or locks.

**A phone as the camera.** A phone streamed as a webcam (over USB or Wi-Fi) works, and lumap
allows for what it does differently. Its picture arrives late, and over Wi-Fi not equally late
each time; on a busy computer it can freeze for seconds and then run several seconds behind.
The scan watches the projector's light in the camera's picture, pixel by pixel, and photographs
each pattern once it sees the camera show it, however late that is. Only stripes finer than the
camera can resolve are timed instead, by the delay it has measured. The scan sheet says when
the camera runs behind; a scan through a slow phone takes longer, not worse.
A hot phone on a computer that is busy with other work can run twenty seconds behind and more.
So the scan starts each projector black, then white, and takes its white photo only once the
camera shows the light coming on (it waits up to 30 s, and the scan sheet says it is waiting).
A camera that froze through that black never sees the white arrive: the scan then holds black
until the camera shows the light go out, and starts again from there, so only a camera that
shows neither is told it cannot see the projector.
Black is then given twice the delay white needed, and never less than ten seconds. A scan
through a camera that far behind is as true as any other, but each of its 46 patterns waits out
the delay: allow ten minutes and more, or close what keeps the computer busy and let the phone
cool down.
A phone also keeps adjusting its exposure for a few seconds after the white pattern, which is
not taken for black arriving: black is photographed once the projector's light has gone out.
A stripe photo taken before a late frame arrived shows up as a pair with no contrast, and that
pair is photographed again. When the phone's camera stops or the link drops it sends a paused
screen: the scan waits for the room to come back (half a minute at most) and carries on by
itself. A phone that has locked itself sends a padlock instead of the room, and a scan started
then waits the same way before it lights anything: unlock the phone and the scan begins. Keep
the phone unlocked with its camera open, and set its screen to stay on for as long as you scan
or run a show with its picture: most phones lock themselves after a minute or two.
A phone whose camera has stopped (too hot, taken by another app, put away) goes on sending
something that is not the room: plain black, or a crossed-out phone on black, for as long as
lumap keeps the stream open. Outside a scan lumap notices after eight seconds of that, says so
on the camera card, and opens the camera afresh, which often brings the room back by itself.
A sign (a spinner, a padlock, a crossed-out phone) is left up for half a minute first: a
spinner means the phone is still connecting, and opening it afresh would only make it start
again. If the room does not come back, the phone needs you: unlock it, let it cool, open its
camera again. lumap goes on trying after 16, 32 and then every 60 seconds, and the card says
the camera is sending no picture until one arrives.
If the phone locks or drops off the network outside a scan, the camera card says why it will not
start and lumap keeps trying in the background, every few seconds, without slowing the editor
or the projectors: unlock it and the picture is back within about eight seconds. A phone on
poor Wi-Fi that opens and then drops straight away is opened again at once the first time, then
after 2, 4 and at most every 8 seconds while it keeps dropping, so it is never hammered; once it
has sent pictures for thirty seconds, the next drop is opened again at once.
Anything else in the camera's view (a television, a window, someone walking past) is ignored
once the projection is found: only the part of the picture the projector lights is watched.
