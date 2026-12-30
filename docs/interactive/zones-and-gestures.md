---
updated: 2026-12-22
related: [hands.md, ../perform/control.md]
---
# Zones and gestures

Start something when a person moves or makes a sign with a hand.

**Zones and gestures** (Perform, *Control* tab, *Camera* card). Drag across the camera picture to draw a zone;
its meter shows motion or presence. Under *Do something when somebody moves here* pick *What it
does* (or type an address such as `/cue/go` under *Details: any camera address*), press *Learn as button* (or fader, or switch), move in the zone or make a
gesture (pinch, open hand, fist, swipe left or right, thumbs up, point) three times, and say yes when
lumap asks whether that was it. Forget a mapping from the list. The card's picture and meters run the camera only while they are in view: scrolled
away, or on another step, they cost nothing. A zone or gesture that is mapped to something is
watched all the time, in show mode too.

## In detail

### Zones and gestures

**Where.** Perform, the **Control** tab, the *Camera* card. *Add a zone*, or drag across the camera picture.
Each zone has a meter and a *Sensitivity* value; *Delete zone* removes it. While a hand is seen,
*Gestures* lists what it is doing: Pinch, Open hand, Fist, Swipe left, Swipe right, Thumbs up,
Point. On the card's picture each hand has its points, its number and the sign it makes, with a line
that fills while you hold it. *Try your hands* lets you practise the signs without starting
anything, and says [what to do](hands.md#try-your-hands) when a hand is not seen.

**Holding a sign.** Hold your hand up, open it to the camera for a moment, make the sign and hold it
still. A hand that hangs, swings past, carries something, rests in a lap or at a head starts nothing. Once a sign counts, your
hand may move. It ends about 0.15 seconds after you let go, so one picture that misses your hand ends
nothing.

| Sign | When it counts |
|---|---|
| Fist, thumbs up, point | Held for a quarter of a second, after an open hand |
| Pinch | The same. [Paint](hands.md#hands) starts the moment your fingers meet |
| Open hand | Raise your hand closed, open it, and hold it for half a second. A hand that was open all along is no sign, because hands are open most of the time |
| Swipe | The moment your hand stops. Rest your open hand first, move it sideways quickly, about the length of your hand or more, and stop. For 0.8 seconds after it no other swipe counts, so you can take your hand back |

**Whose left.** *Swipe left* is your own left. The camera that looks at the wall is behind you, and
its left is yours. One that faces you sees it the other way round, and lumap turns the swipes for
it: set *Looks at* to *People in the room* for that camera, in Rig.

**Tie one to something.** Under *Do something when somebody moves here*, pick *What it does*, or type
an address such as `/cue/go` under *Details: any camera address*. Press *Learn as fader*, *Learn as button* or *Learn as switch*, and:

1. Say what you will do: *A hand sign* or *Moving in a zone*. A show with no zones skips this. While
   you teach a sign, nothing that moves in a zone is taken for it.
2. Get ready. Nothing counts for three seconds, so you can let go of the mouse and step in front of
   the camera.
3. Do it three times. Let go of the sign in between; walk out of a zone before you walk in again.
4. lumap says what it saw: *I saw Open hand 3 times. Is that it?* Press the button that says yes, or
   the one that names another sign it saw, or *Do it again*. Nothing is tied to anything before you
   say so, and Undo takes it back.

Nothing in the show answers a zone or a sign meanwhile, except that letting go of a sign or zone
that is holding Blackout still lifts it. *Cancel camera learn* ends it, and so does
going live. It also waits for your hands while *Try your hands* is open. The camera cannot be taught
to start a recording: use R or the Recording card. Existing saved hand-sign recording ties stay
blocked. Blackout cannot be taught as a fader (older fader ties are read as switches, on at 0.5 and
off below 0.35). Hand signs cannot black the wall out unless *A hand sign may black the wall out* is
ticked (older shows that already had one open with it ticked). A Blackout pressed by a person is
never ended by a hand sign, a zone or a stopped camera. Any parameter's right-click menu has *Camera
Learn (zone / gesture)* for the same thing; you teach it on the *Camera* card. Each mapping is listed with *Forget*.

**What can go wrong.** Zones need only the camera; gestures need the hand models above. A zone
that fires too easily wants a lower *Sensitivity*, one that never fires a higher one. A zone or
gesture that is mapped, or that an [automation](../ambient/automations.md) waits for, keeps the
camera running, in show mode too.

**When the camera stops.** When it stops, freezes or falls silent for about a second and a half more
than its usual delay, whatever a hand or a zone held is let go: a held blackout ends, a fader goes to
its low end, a brush lifts and a grabbed corner is dropped.
