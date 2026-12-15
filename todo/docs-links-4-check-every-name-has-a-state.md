---
id: docs-links-4-check-every-name-has-a-state
title: Keyword links 4 of 7: the docs check fails for any name that is neither a term nor marked ordinary
status: open
priority: 1
area: docs
files: [xtask/src/site_docs/mod.rs, xtask/src/docs_labels.rs, xtask/src/docs.rs, xtask/src/docs_labels_tests.rs, CONTRIBUTING.md]
depends: [docs-links-3-links-made-by-the-generator]
added: 2026-12-15
---
The owner's wish (2026-12-15): as on Wikipedia, a reader who does not know a word, for example
"Light Bridge", clicks it and comes to the place that explains it; "literally all keywords; the
docs must be perfect". Found by reading every page of `docs/nav.json`, What's new and the landing
page, and every name on the app's screens.
"Every" has to be shown, not claimed, and stay true for the next name somebody adds.

What to do: `cargo xtask check-site-docs` fails, with the name, the file and line and what to do,
when:
1. a term's page or heading does not exist (11 today: the new headings of docs-links-1);
2. a term has no sentence (78 today);
3. one spelling belongs to two terms, or differs from another only by capitals or a plural
   (allowed only for an N term beside an H term: PIN and pin);
4. a term is used in a section and not linked although the rules of docs-links-3 say so (767 places
   today), or a writer's link with a term as its whole text goes to another page than the
   term's;
5. a bold or italic name on a page in `docs/nav.json` is no term, holds no term, and is not marked
   ordinary;
6. a name in the app is in the same case. Read the string literals as `docs_labels.rs` does, from
   `crates/lumap-app/src/editor` (not `lab/`, not tests) and the names of looks, widgets, effects,
   games, roles and rules in `lumap-core`, at most seven words, a capital first, no `{`;
7. a term that is on no page at all outside the glossary and `goes_to` (209 app names are on no
   page today: docs-names-missing-from-the-docs-1 and -2);
8. an ordinary mark whose name is gone from both the docs and the app (so the list does not rot).

Where the ordinary names live: `docs/ordinary-names.txt`, one name to a line, under headings that
give the reason: "says what it does where it stands" (a button or a field), "a value", "another
product". Classes decided by their shape need no line: text in backticks (a command, file, setting
or address), a key, a message of more than seven words, a lead-in that ends in a full stop, question mark or
colon. Adding a name is either a term (with a
sentence) or one line here: the failure's text says both.

Edge cases: compare without a leading "+", a trailing "..." or ":", and without capitals. A menu
path ("Menu > Settings...") is checked part by part as `check-docs` does. A name with a value in it
("Rotate (id) left") matches the literal with `{}`. Put `lumap-session` state names (Ready, Busy)
under "a value".

Done when: a test for each of the eight points with a made-up page and app string; the check passes
on the real tree; CONTRIBUTING.md, "The docs", says in three lines what to do when it fails. It must
add no noticeable time: the literals are already read once.

The first content of the file, judged by reading each one in the audit of 2026-12-15 (check it
against the tree of the day; names may have moved).

On the docs pages (1166):
#000000 | (none) | (not connected) | + | + Add | + Add a projector | + Add camera | + Add surface
here | + Blank rule | + group | --lab | /companion/* | /cue/go | /game/lightbar | /game/rumble |
/lab | /lab/companion/* | /lightbar/* | /lumap/hand/0 | /lumap/point/0 | /lumap/zone/<id> |
/notify/<topic> | /show/blackout | /show/master | /surface/<id>/opacity | 2 x 3 tiles | 24 hours |
3 x 2 tiles | 3D Shape | A colour for each app | A place | Abyssal | Accent | Accent colour |
Accept | Accept messages from other devices on this network | Action | Add <name> | Add a
projector first | Add a surface first | Add a zone | Add as separate surfaces | Add frame
folder... | Add media... | Add projector | Add songs | Add surface | Add to ambient | Add your
first surface | Add your media... | adding the music | Additional | Additional & role cameras |
Advanced | After | After sunset | Afternoon | AI | Align | Alignment | All | All day | All
Projectors | All Projectors (Main Camera) | All the docs | Allow | Allow AI | Allow AI to access
live camera | Allow internet fetch (opt-in) | Allow photos & approve | Also locate controller
light | Anchor X | Anchor Y | AND | AND IF | Android | Animated | Animated face | Apache-2 | Apply
| Apply and check until aligned | Apply corrections | Apply to all on this projector | Apply to
selected surfaces | Apply to: S1 | Approve | As | As long as the music | As the camera has it |
Ask | Ask first | Assets/StreamingAssets | Assigned projector display is unplugged. Reconnect or
pick another monitor. | Atelier | attention | Audience | Audience: | Auto | Auto (...) | Auto-sync
| Automatic | Back | Back to four corners | Backing plate behind the words | Balance | Banner
entrance | Banner style | Barber | Battery low | Bauhaus | Beat | Before | Before going live |
Before you go live | Bend | Bend into a curve | Best | Best for clock/text: <surface> | Between
hours | Bioluminescent | Blend | Blend check (white) | Block | Block surface | Bluetooth | Blur
and shadows | Bouncing | Box | Box Hole | Break | Break minutes | Breaker | Breath | Breathe |
Bridge | Bring | Bring forward | Browse | Buzz | Buzz when an arc strikes it | By hand. | By shape
| Calm | Camera busy | Camera could not start | Camera feed is frozen | Camera is busy in another
app | Camera name | camera ready | Camera room scan | Camera trouble: | Camera: frozen | Camera:
no picture | Cancel | Cancel camera | Cancel camera learn | Cancel locate | Cancel the cut |
Candle | Cannot | cannot hold the displays on here: turn off screen blanking and the lock screen
for the length of the show | Cannot tell | Card | careful | careful, for daylight | Cartographer |
Cascade | Catch | Cathedral | Centre | Centre its sticks | Chase | Check | Check & fine-tune |
Check again | Check for updates | Check in today | Check the alignment | Check unsure places close
up after a scan | Check with the camera | Checking | Choose | Choose a folder and export the kit |
Choose content | Chrome | CI | Classic | Clear | Clear Camera | Clear Camera binding | Clear card
| Clear the paint | Clear wall only | CLI | Click | Click any tile to apply | Clock | Clock colour
| Clock glow | Clock with digits | Clock with hands | Clockmaker | Clocks | Close | Close
projectors | CODE | CODE hints | Coherent | Colour | Combine | Combine all into one | Combine into
one surface | Comes | Comes back after | Command | Connect | Connect AI | Connect automatically |
Connect your own game | Content library | Content: <id> | Control | Controller glow | Controller
off | Controllers and roles | Cool Daylight | Copy | Copy /cue/go | Copy Cursor | Copy Cursor
set-up | Copy plain link | Copy remote URL | Copy surface | Copy trace line | Cove | CPU | Create
1 projector | Create outputs & scan | Cross | CRT | Ctrl-drag | Curious | curl is not installed |
Cursor | Curve | Custom | Customize | Cut | Cut it out of | Dark | Dark after quiet | Dawn | Day |
DayCycle | Daylight | DD | Default | Delete and More | Delete for good | Delete this projector |
Delete this rule | Delete this shape | Delete this take | Delete zone | Deny | Depth | Design and
Clear | Design from prompt | Design guide | Design the View | Design's | Desk | Details | Device |
Devices | Devices and controller | Digits | Dim | Discard | DISCONNECTED | Dismiss | DO | Dock |
Done | Done placing | door | Download automatically | Draw | Draw at this computer | Drawing |
Drawing webcam | Duplicate | Duplicate piece | Duplicate rule | Duplicate shape | Dusk | Dusk and
Night | Edge | Edges | Edit | Edit in Design | Edit piece... | Editor | Editorial | Engine | ES |
Evening | Every | Every live show | Everything | Exit | Exit to wall | Explorer | Export & Import
| Export mapping... | Extinguish | Facade | Face animation | Fade master back | Fade master to
black | Fader | Fader from | Fader to | Feature | Feedback host:port | Feel | Fetch | Fetching |
Film | Fireside | Fist | Fit | Fit the view | Fit view | Fixed | Fixed hours | Flash surface |
Flat | Flat sharp bands for text | Flatten the curve | Floating | Focus | Focus blur | Follow |
Follow after | For | For game developers | Forget | Forget it | FPS | Frame colour | Frame
notification pictures | From | From the command line | from the next song | From the top | Front |
Front and Back | Frost | frozen | Full Screen Pass | FX | Game | Game sound volume | Game surface
| GB | GIF | GIFs | Git | GitHub | GitHub Releases | Give its seat away | Glow | Glow with the
room's colour | Go live anyway | Go live now | Go to Quick | GOes | Going | Golden | Greet |
Greeting | Greeting pulse | Grey | Grey steps | Habit | Hand | Hands | Hands cannot be followed
here | Heartbeat | Heaviest sources | Hide | Hide ambient | Hold | Hold on wall | Hold wall
snapshot | Home | Home Assistant | How | I watch from here | idle | IF | Import mapping... | In |
In a row | In a stack | In this show | Ink | Inspect | Inspect settings... | Install | Install and
restart | Intensity | Interactive and Perform | Interactive mode | Intro | Is | IT | It was moved
since it was located | Its own brightness. | Join | Join (network) | joined | JPEG | Jump | Jump
to pin | Keep | Keep all ... separate | Keep game window focused | Keep it | Keep my surface
content | Keep the song's beat | Keeping | Keeping room | Keyboard | Keyboard shortcuts | Kinetic
| Kintsugi | Kit | Kyoto | L8 | LAN | Lantern | lasting | Launch | Lay | Lay over the room | Layer
order | Layered | Layered parts | LCD | Leap | Learn | Learn address | Learn as button | Learn as
fader | Learn as switch | Learn button | Learn fader | Learn switch | Learn target | Leave | Leave
out blurry/shadowed/unmapped zones | Leave out quiet bars | LED | Let the AI | Level | Level and
Visible | LGPL | Lift | Light | Lights | Lilac | Link | Linux | Lissajous | List | List hits too |
Listen | Listen again | Listen through the microphone | Live | Live camera reaction | Local |
Local (optional net) | Local folder / file | Locate | Locate again | Located | Lock | Lock or
unlock (L) | Locked | Locked while the show is live | Look closer with the camera | Look through
(id) | Look through it | Look: <name> | Looking | Looking for cameras | Low | Low laptop battery
threshold | lumap | lumap cannot be reached | lumap cannot reach a light on it | lumap render |
lumap.companion.v1 | Main | Make | Make a surface | Make it curved | Make one projector per
display | Make unique | Manual | Manual 4-corner pin | Map | Map with the wall | Map's | Marble |
March | Master and Music | Master to 0% | Master to 0% (black) | Master to full | Match | Match
source aspect | Maximum blur threshold | MB | Menu | Menu > Room mappings | Metal | Microphone |
Midday | Min | Min light | Minutes | Mirror | Mirror (id) | Missing | Mix | MM | Mode | Monolith |
Mood | Moon | More | Morning | Move | Move the looks with music from other apps | Move to clearest
spot | MPEG | Music | Music & Soundtrack | Music glow | Music level | Mute | Mute microphone |
Mute SFX | n/a | NaN | Nature | needs restarting | Neon Cyan | Never | New | New and Save | New
show | New show, keep the projectors | NEXT | Next show | NEXT UP | Next: 3 - Finale | nicknames |
Night | NINE | No | No camera detected | no new frames | no place called <place> | No projector is
on | No projectors yet | No room scan yet | no show running | No sunrise today | No surfaces yet |
No weather: <reason> | NOAA | Node | Normal | Not | Not checked with the camera since the scan |
Not here now | Not listening | Not located yet | Not yet | Nothing | Nothing is running | Nothing
to do | Nothing to undo yet. | Notice | Notify | Notify only | Now | Now and Off | OBS | Off | Off
(full performance) | Off (manual only) | off in show | Offline | OK | on | On P1, top first | on
the real wall | On the wall | On the welcome screen | One | One projector only | One undo step
each | Open | Open a show | Open all placed windows | Open containing folder | Open Control | Open
Design | Open room | Open Settings | Open Stage | Open the music | Open-Meteo | OpenClaw | Options
| Orb | Orbit | Orbital | OS | Oscilloscope | Out | Out of date | out of reach | Output & Wall
Routing | Overlap 384x1080 px | Override | Override ends after empty | P1 | Paced | Paced breath |
Packs | Pad | Pad low | Paint | Panic | Participating | Participating cameras | Participating
cameras: | Party | PAST | Paste | Paste surface here | PATH | Patrol | Patrol speed | Patterns &
Solids | Pause | Pause game | Pause show | Pause the lab | Pause timer | PC | Peak | Peak and Calm
| Perching | Perform > Control | Perform's | Perform's Control | Perform's Layers | Perform's Room
| Permission | Phone | Phone or Wi-Fi camera looks offline | Photo | Photographed | Picture |
Picture brightness | Picture size | Piece blend | Piece sound | Piece style | Piece visible |
Pieces sit on mapped surfaces. | Pin this corner | Place | Place it by hand | Place on free
displays | Placement | planned | Play | Play clip | Play music | Play with it | Play without Pad 2
| Player | Playful | Playing | Playlist | PlayStation | PlayStation controllers | PNG | PNG and
JPEG | Pop out | portal | Pose | POST /api/notify | POSTs | Power | PowerShell | Precise | Precise
and Colour | Presence & Boundaries | Presence fade | Presence: Active | Presence: Dark | Presence:
Greeting | Presence: Manual only | Presence: Resting | Press Escape | Pressed | Preview | Preview
piece now | Preview what your AI sees | Privacy | Private | problem | Project Media | Project
Media and Patterns | Projected | Projector position not checked since opening | Projector
unplugged | Pulse | Purpose | Purpose to Audience | Push | Put | Put light here | Put on a display
| Python | Python and Node | Quiet below | Quit without saving | Quote | Radial | Radius | Rainy |
Ramp | Raw | Re-align | Reading this computer... | ready | Ready to go live | Rebuild show | REC |
Recall a spot | Recent | Recent shows | Reconnecting | Record | Record the show | Record this show
| Recordings folder | Recover | Redo | Refresh | Relink | Relink file... | Remote | Remote network
| Remove | Remove from ambient | Remove from show | Remove this camera | Remove this pin | Rename
| Rename pin | Rename this camera | Report & Contribute | Rescan | Rescan displays | Rescan
networks | Reset | Reset path | Reset this corner | Reset timer | Reset to default | Residents |
Respect | Rest | Rest after quiet | Restart | Restart game | Resting | Resting brightness | Resume
| Resume game | Resume show | retro | Retry | Retry camera | Return | Return home | Review |
Review them in Design | REX | REX-themed | RGBA | Right-click on the canvas | Roam | Role | Role
for | Role of <surface> | Romance | Room | Room ambient | Room and presence | Room content | Room
empty | Room empty 60 min | Room photos are withheld until you grant consent below | room_edges |
room_view | Rotate | Rotate (id) left | Rotate (id) right | Rotate left | Rotate right | Rotate to
match the projector | Routing | Run | Run during show | Running | Running order | Runs 640 ms
behind the projectors | S1 | Safari | Save | Save as... | Save camera | Save show | Save spot |
Save the show | Saved | Saver | saying | Scale | Scan a projector first | scan again | Scan and
Check | Scan anyway | Scan from this spot | Scan it with the camera | Scan my room | Scene |
Scenes | Screen | SD | Seasonal | Second | Seconds | Seconds per photo | See | See them in Design
| Seen | Select | Select a surface | Select a surface first | Select surface S1 | Selected |
Selected: Surface S1 | Send | Send back | Send changes back | Send test notification | Sensitivity
| Set | Set a date as YYYY-MM-DD | Set up my room | Settings | Settings > Video | Setup | Several
| SFX | SHA | Shadow | Sharpen | Shelf | Show | Show 2 starts in 5 s | Show album art | Show and
Control | Show every look | Show is running | Show it on the wall | Show notification pictures |
Show on | Show on wall | Show or hide | Show position | Show seconds | Show starting | Show status
labels | Show the laptop battery | Show the network name | Show the phone battery | Show the Wi-Fi
| Show track progress | Show visualizer | Show volume bar | Show-night reliability | Sim | Simple
| Simulate | Simulated | Simulated Wall | Simulated Wall's | Sit | Skip | Skip to content | Sky |
Sleep | Sleepy | Snap | Snap to the room edge | Snow | Solar | Solid | Sound | Sound Control |
Sound. | Sound: no player | Spin | Spin speed | Spin the view | Spinning | Split | Sprite | Sprite
sheet | Square | Stage | Stage Layout | stage_template.png | Stands outside every projector's
light | Start | Start from a saved spot | Start from the demo | Start listening | Start remote |
Start timer | Start with Windows | Starter and Studio | Starting | Starting the camera | Status |
Status brightness | Status colour | Status colour of its own | Status layout | Status style | Stay
| Stay threshold | Steady | Steer | Steer with the camera | Step | Stepping | Stick | Still face |
Stop | Stop all | Stop fade | Stop game mode | Stop listening | Store | Store this look |
Strictness | Suggest | Suggest blends | Sun | Sun is up | Sunlit | supported | Surfaces & layers |
Sweep | Swipe | Swiss | Switch Starter | Switch Starter / Studio mode | Sync | Sync with scene |
Take photo from here | Talk | Talk now | Tap | Tap again to unlock editor | Tap once to keep the
screen on | Target | Target date | Task Manager | Teams | Tell | Tell the companion | TEN | Tesla
| Tesseract | Test | Test this spot | Text | The | The camera did not start. | the camera is
sending no picture. If it is a phone, its camera has paused: check it is unlocked, not too hot,
and that no other app took it | The camera moved since the scan | The camera when it answers. |
The clock. | The computer is busy | The laptop is on battery: plug it in before the show | The
master is at 0: nothing will be seen | The page. | the weather service could not be reached | The
window | THEN | THEN DO | Then go on by itself | This | This file is missing | This system gives
no readings yet | Through the projector | Thumbs | Ticked | Ticked in the playlist | Time and sun
| Timer | Timing | Timing, style & daylight | Title | to | To-do | Toggle | Toggle navigation |
too many pairing attempts; wait 30 seconds | Tools | Tools > Mappings | Top | Top left | Top right
| Topo | TouchDesigner | Touchpad. | Trace | Transform | transport | Troubles | Try | Try a look |
Try again carefully (slower, for daylight) | Try it | Try this rule now | Turn | Turn piece off |
Turn rule off | turned 90 degrees, black bars cut | Type the place the weather is for | UI |
Ukiyo-e | Unclear is never guessed | Undo | Undo and Redo | Undo today's check-in | Unlock |
Unlock editor | Unpin | unplugged | Unsaved changes | UP | Up and down | Update | Updates | URL |
USB | USD | Use | Use <projector> - <band> | Use as a lamp | Use current window position | Use it
as | Use it for | Use measured blends | Use only this | Use what is on the wall | Use whole
scanned wall | UTC | V1 | Video | Videos | View | View from seat | Vinyl | Voice | Voice & Senses
| Voice and text | Waiting | waiting for the camera | Waiting for the camera - wake the phone and
open its camera app | Waiting: not triggered yet | Wake | Wake after motion for | Wake on camera
motion | Wake threshold | waking | waking camera | Walk | Wall | Wall held | Warm 2700K | Warning:
| Waterfall | Weather | Weather place | What | What it avoids | What it is. | What your AI sees |
What's new in v0.14.0 | WHEN | When -> Then | Where | Where it goes | Where. | While live. | Who |
Who is this link for? | Whole | Whole picture | Whole surface | Whole-room camera mapping | Wi-Fi
| Wide | Wide digits | window open | Windows and Linux | Windows Camera | Windows' | Wipe | with
the show's music | Word | Words | Words and Sun | Words follow the frame colour | X and Y | x0.5 |
x2 | Xbox | Xbox controllers | Yes | Yes, join (network) | YYYY | YYYY-MM-DD | Zoom | Zoom to this
surface | x

Only in the app (934):
+ Battery -> Status | + Doorbell | + Evening Lamp | + Flash LED | + Fri 9pm -> Mix | + If after
sunset | + If ambient | + If between hours | + If show running | + Lamp mode | + Messages ->
Hallway | + Set param | + Show piece | + Show surface | + Someone comes in | + Sunset -> Evening |
+ Urgent Alert | + Wi-Fi lost -> Notice | 3. Effect | 33 1/3 RPM | 3x2 | A film from its start | A
film plays or is held | A film starts again at its end | A line under the flower | A line under
the timer | A look moves with the music | A look over it | A plain four-corner surface again | A
projector's brightness | A quarter turn | A short tap on both motors | A surface shown or hidden |
Active | Active sender (leave empty) | Add a projector to use this display | Add a show first |
Add a surface to this projector | Add point | Add to canvas | Add to group | Adds this recipe,
fitted to this show | AI View Mode | AIM THE CAMERA | Alert | Already looking | Alt+[ / Alt+] |
Alt+click | Always on | Analogous | Animation speed | Any change | Any notification | Any track |
App update | Appearance | Apply patches | Apply to: No projector yet | Arrange the projectors
across the displays (T) | Arrows / Tab | Asset browser | Assistant name | Aurora | Autumn lanterns
| Avatar style | Away | Back to 1 | Back to the drawn face | Band aspect | BARE WALL | Battery |
Battery flat | Battery low -> Status panel | Battery threshold | Beat and energy | BEGIN |
BEGIN:VCALENDAR | BEGIN:VEVENT | Bend the surface onto a curved object | Black | Blends need two
projectors that overlap | Blink | Blink every (s) | Blocks | Blurred | Blurred area (box shown) |
Blurry | Bottom | Bottom left | Bottom right | Bouncing light | Breathe in | Breathe out | Breathe
with the light | Brick | Bricks | Bright | Brightness | Brightness of the whole show | Bring group
to front | Bring in front of all layers (Ctrl+Shift+]) | Bring in front of every other surface |
Bring layer to front | Bring piece forward | Bring surface forward | Bring surface to front |
Bring to front | Browse recordings folder | Brush | Built-in game mode | Busy | By hand | BYDAY |
BYMONTH | BYMONTHDAY | Camera awareness | Camera delay | Camera device | Camera picture | Camera
picture with zones | Camera scan | Camera zone | Camera: idle | Camera: needs restarting | Camera:
on | Camera: starting | Cancel learn | Cancel placing | CandleGlow | Changes | Check its position
| Check where it lands | Checker | Checkerboard | Checking alignment | Checking close up | Choose
param | Choose piece | Choose pose | Choose surface | Circle / B | Clean projector | Clear canvas
selection | Clear face | Clear search | Clear speech | Clear the face | Click to assign | Click to
open Perform Control settings | Click to save now (Ctrl+S) | Clip | Clip name | Clip preset |
Close every projector window | Close its window | Close Mini-Window | Close output menu | Close
settings | Close the kit dialog | Close window | Collapse recording details | Colour bars | Colour
cycle | Comes on between shows by itself | Complementary | Controller battery critical |
Controller battery low | Controller beacon | Controller button | Controller connected | Controller
heard | Controllers may vibrate | Convert to Quad | Copied the rule's trace line | Copy recordings
folder | Copy this take's path | Corners | Couldn't check | COUNT | Create without saving | Cross
/ A | Crosshair | Ctrl+[ / Ctrl+] | Ctrl+K - Esc | Ctrl+N / Ctrl+O | Ctrl+S / Ctrl+Shift+S |
Ctrl+Y / Ctrl+Shift+Z | Ctrl+Y or Ctrl+Shift+Z | Curve grid | Curve patches across | Curve patches
down | Cyan | Cycle through stacked surfaces under the pointer | DAILY | DAY STREAK | DAYS | DAYS
IN A ROW | Delete / Backspace | Delete camera zone | Delete projector | Delete selected | Delete
surface | Delete this surface | Delete this zone | Desk shelf | Detach into native OS window |
Devices bar | Digits clock | Dimmed & hatched | Dinner at eight. Back soon! | DISK | Displays (add
a projector first) | Dock as floating editor PiP | Done in the open show | Doorbell -> Double Tap
& Gold | Doorbell / Double | Download | Download update | Drag handle / body | Drag to reorder
song | Draw it over the layer above | Draw it over the piece above it | Draw it under the layer
below | Drizzle | Drop group to send to back | Drop here to send to back | Drop to add to the show
| DTEND | DTSTART | Duplicate (Ctrl+D) | Duplicate all | Duplicate the selected surface(s) |
Duration | Earlier today | Edges from | Effect | Empty | Empty = notification title/body | Empty
minutes | END | End hour | Error | Escape twice | Escape twice unlocks the editor | Every day |
Every projector black | Every projector black (B) | Every projector is where it was scanned |
Every surface has content | Everywhere | EXDATE | Expand | Expand recording details | Expanded
automatically in Studio mode | Extra cameras: | Eyes open layer | Eyes shut layer | Face and mood
| Fade out | Fades in over | Fallback | Feedback off | Fill about this much | Fill the projector
again | Films the wall through the camera (R) | Finding the projector's light | Finished |
Finishes the video file (R) | Finishing the recording | Fire | Fire custom | Fire full-power 500ms
dual-motor vibration test | First quarter | Fit the projector | Fix the camera first | Fixed on
surface | Flash | Flash duration | Flash names | Flash OFF | Flash ON | Flash slow | Flash steady
| Flip | Flip horizontal | Flip vertical | Flips the camera's picture left to right | Flips this
camera's picture left to right | Floating window | FOCUS 25:00 | Focus hum | Focus: projector
pixels of blur | Fog | Forget centre | Forget this control | FR | Frames per second | Freezing
rain | FREQ | Friday | Friday 9 pm -> Start mix | Friday night | Full moon | FULL WALL |
Fullscreen | G / S | Game paused | Getting the camera ready | Glass Rooms | Glow brightness | Glow
colour | Go here next | Gold | Grey ramp | Grid | Grid pulse | Hands clock | Happy | HAS | Head
bob | Hearth | Hearts | Heaviest sources: | Heavy (L) | Heavy rain | Height | Height of that part
| Held off | HID | Hide all | Hide controller diagram | Hide group | Hold / release projector wall
snapshot | Hold it off | Hold the ball and the paddle still | HOLDING WALL | Hour | How bright a
surface is | How bright the resting room is | How loud its sounds are | How loud the songs are |
How much blue it shows | How much green it shows | How much red it shows | How solid a surface is
| How solid one piece is | How strongly they vibrate | HRS | Hz | IDLE - NO AUDIO | In shadow /
blocked | In use | Include AI's own face/bubble | Install without saving | Inter | Inter SemiBold
| Interactive room mascot with poses and moods | INTERVAL | Its brightness | Its lamp | Its own
file | Its role | Its sharpening | Its sounds heard | Kaleidoscope | Keep my connection | Keep-out
zone | Keeping lumap current | L1 / LB | Laptop battery low | Last photo | Last quarter | Lat |
Later | Latest releases | Launch ball / fire | Lay over every scanned projector | Leave out blurry
zones | Leave out shadowed zones | Leave the Pick tool (Esc) | Leave the Pin tool (Esc) | Leaving
| LED Off | Left / Right or A / D | Less | Let a paused show run on | Let it fill its whole
surface again | Letters rise | Letters text | LibraryState | Light (R) | Light rain | Light snow |
Light speed | Light stays off this object | Lighting the wall to find the projection | Line colour
| Lissajous laser | Listen to the songs again | Listen to this song again | Listening | LIVE AUDIO
- PLAYING | Live camera video feed | LIVE Fullscreen | Live input | Live wall preview resumed |
LIVE, not full screen | Living room | LOCALAPPDATA | LocalState | Locating | Locating controller |
Lock (L) | Lock all | Lock group | Lock or unlock the selected surface | Lon | Look closer | Look
for takes again | Look through the camera | Loop | Loud Buzz (12 Hz) | LYRICS | Made | Main camera
| Make a show by itself | Manual / AI only | Manual lamp | Mapped controls | Marble run | Mark
safe spots | Match the content's shape | Media Player | MEM | Message to the companion | Messages
-> Flash hallway | Minute | Mirror the picture | MO | Monday | MONTHLY | More surface actions |
Mostly clear | Mouth open layer | Mouth shut layer | Move down | Move earlier | MOVE EVERY DAY |
Move group backward | Move group forward | Move later | Move layer down | Move layer up | Move one
layer behind (Ctrl+[) | Move one layer forward (Ctrl+]) | Move paddle / ship | Move song down |
Move song up | Move this show earlier | Move this show later | Move this song down | Move this
song up | Move up | Move with the music | Movement or presence in a camera zone | Music changes |
Music state | Mute beam | Mute every projector to black immediately (B) | Muted | MY DAY | Name |
Neutral | New / open show | New Empty Room | New group name | New moon | New pin name | New
projector name | New Year's Eve show | New zone name | Night garden | Night sky | No controller
detected | No frames from the game yet | No handles, no accidental drags (L) | No matches | No
matching commands | No message yet | No pins yet | No projector yet | No room game is running | No
sound attached | No surface to put pieces on | No Track Playing | Noise | None | Normal power |
Not checked in today | NOT FULL SCREEN | Not heard yet | Not made yet | Not now | Not seen by the
camera | Not shown: the gauges read this computer | Not used | NOTE BOARD | Nothing is using the
camera now | Nothing more today | Nothing placed yet | Nothing yet | Nova | Nowhere yet | Nudge |
Number | Off the displays (floating) | On or off | On the picture | One piece shown or hidden |
One projector demo | One slider from relaxed to strict | Open hand | Open its window | Open Lab
activity popover | Open recordings folder | Open the cut's folder | Open window | Open without
saving | Options / Start | Or drag across the camera picture | Outline | Outline mapped surfaces |
Outline: the projector's light, all in view | Output: Off | Outside mapped surfaces | Overcast |
Pace | Packages | Palette | Panel | PanelState | Param kind | Param on | Param text | Param value
| Part of the day | Partly cloudy | Passes | Path to folder or file | Pattern | PAUSED | Photo
spot | Pick no piece | Pick tool | Piece all day | Pin tool | Place a lamp | Placement reminder
(optional) | Plain white light | Play from here | Play from start | Play from this song | Playing
on this device | Point | Position | Power & battery | Power saving off | Power settings | Power:
battery low | Presence state | Preset or l,r,ms,hz (e.g. 1.0,1.0,900,12) | Press it once | PREVIEW
WINDOW | Private area | Projector light | Projector moved | Projector position matches its scan |
Pulse speed | Pure black | Push canvas edits to held wall | Pushed changes to wall | R1 / RB |
Rain | Rain on the window | Rainbow | Ramp up | Raw Projector Output | Re-aligning | Read-only
(show live) | README.md | Reads the recording folders again | Reads the scan's | Receive rate
(Mbps) | Recent notifications | Record on and off (twice to stop) | Record on or off | Record
shows through the camera | Record the show through the camera | Recording through the camera
already | Red | Refresh the camera list | Release | Release notes | Remote port | Remote: off |
Remote: on | Remove entry from playlist | Remove from group | Remove from the show | Remove saved
clip | Remove song | Remove this action | Remove this condition | Rename group | Rename it |
Rename this surface | Rename this zone | Reset colour | Reset its range to 0 to 1 | Reset its
sensitivity | Reset shape | Reset surface filters | Reset the score and start again (R) | Reset
zone sensitivity | Reset zoom | Resize Simulated Wall | Resolution | Restore projector output (B)
| Resume the playlist starting from this show | REX TECHNOLOGIES | RIFF | Right bookshelf, aimed
at hallway door | RoamingState | Room light | Room map: drag to turn it | Rotate 90 deg | RRULE |
Rule name | SA | Saturday | Save / save as | Save and create | Save and install | Save and open |
Save and quit | Save name | Save room spot | Save your current show before opening another? |
Saved spot | Saved, and autosaved while you work | Scan dark | Scan details | Scan ready | Scan
reveal | Scan the room (every projector) | Scan this projector | Scanned carefully for daylight |
Scanning the room | Schedule | Screen size | Scroll / Space+drag / middle-drag | Scroll speed |
Search commands | Search library | SEC | Seconds without anybody before the room rests | See the
projector picture | See the stage | See the whole room | Select a projector | Send behind all
layers (Ctrl+Shift+[) | Send behind every other surface | Send group to back | Send layer to back
| Send piece back | Send speech bubble | Send surface backward | Send surface to back | Send to
back | Set blend widths where placed projectors overlap | Shade | Shade everything standing off
the main wall | Shadow fill | Shadow monsters | Shadows | Shape | Share / Back | Share the live
camera | Sharpen the unsure spots | Sheet columns | Sheet rows | Shift+click / Ctrl+click |
Shortcut: 0 (zero) | Shortcuts | Show / hide coach tips bar | Show / hide projector preview
windows | Show all | Show ambient | Show and edit this projector's picture | Show fewer looks |
Show fewer recent shows | Show fewer spots | Show found surfaces | Show grid | Show group | Show
length | Show remote | Show shadows | Show the file in the file manager | Show the focus blur |
Show this page when lumap opens | Show this take in its folder | Show's camera (default) | Shown
whatever the hour | Shows | Side A | Signal | Silent | Simple thresholds | Simulate room washout |
Simulate shadows | Simulated Real Wall | Simulated wall (blur + shadows) | Simulated Wall
Mini-Window (Ctrl+Shift+M) | Simulated Wall view | Skip controller | Skip next | Slowly, for
daylight | Smooth | Snap corners | Snap edges | Snow on wall | Soft | Someone comes in -> Welcome
| Song | Sound: ready | Sparkle | Speaking | Spec | Speed | Split (Clean | Simulated) | Split Wipe
Compare | Spot | Spot name | Square / X | SSID | Stage/Wall | STANDARD | Standing by | Stars |
Start hour | Start music on this device | Start or stop recording | StartMenu |
StartMenuCompanion.json | Starts | State | Stay on mapped surfaces | Steps | Still to do | Stop
clip | Stop game | Stop looking through it | Stop music | Stop playlist | Stop recording | Stop
remote | Stop scanning | Stop the playlist first | Stop the room game | Stop the show | STOPPED |
Stops | Straight | Strength | String | Studio thresholds | SU | Suggest blends for every projector
| Suggest blends from overlaps | SUMMARY | Sun event | Sun is up (off: after sunset) | Sunday |
Sunrise | Sunset | Sunset -> Evening scene | Surface access: | Surface to block | Sweep left to
right | Swipe left | Swipe right | Switch camera | Switch it on | Switch to Projector view |
SYSTEM | System Audio | Take a lamp off the wall | Take the pattern down | Take this layer off |
Take this song off | Talk frames/s | Target projector | Tell it | TEMP | TempState | Test fire
this zone | Test notification | Text colour | TH | That lamp glows with the room's colour | That
lamp's brightness, of the room's | The camera missed this side | The controller | The copied
surface, centred on this spot | The phone game pad's launch button | The phone game pad's restart
button | The phone game pad's stick | The projector moved | The room notices whether somebody is
there | The room through this extra camera | The same corner, down the picture | The show's name |
The songs' player is there | The surface it should stand on | Thinking | This list | This piece's
style, backdrop dimming and sound | Thumbs up | Thunder | Thunderstorm | Thursday | Time of day |
Tint | TO DO | Toast duration | TODAY | Toggle ambient on wall | Toggle corner snapping (S) |
Toggle focus blur map | Toggle recording details | Toggle Simulated Wall Mini-Window
(Ctrl+Shift+M) | Too blurry for text | Too bright to read (box shown) | Tools: Pick | Tools: Pin |
Top edge of that part | Topographic contours | Town or city | Trace the room | Track | Tracking |
Transparent cutout (PNG alpha) | Triangle / Y | Try again | Try bounce | Try it: send | Try on
your wall now: | Try snow | Try trace | TU | Tuesday | Tuned | Turn piece on | Turn rule on | Turn
the picture left | Turn the picture right | Turns the camera's picture a quarter | Turns the
camera's picture a quarter clockwise | Turns this camera's picture a quarter clockwise | Twenty
minutes of movement | Two projector demo | TZID | TZOFFSETTO | Undo brings it back | Undo edit |
Unlock (L) | Unlock all | Unlock group | UNTIL | Untitled show | Urgent Alert -> Loud Buzz |
Usage: | Verify & refine | VEVENT | Vibrate the player's controller | View: Auto | Violet |
Visible | VOLUME | VTIMEZONE | Waiting for a control | Waiting for a picture | Wall checks |
Waning crescent | Waning gibbous | Warm | Washed | Washed-out | Watching | Water | WAVE | WAVEfmt
| Waxing crescent | Waxing gibbous | WE | Wednesday | Weekday | WEEKLY | Welcome to lumap | What
the AI may do | What the camera sees | What the habit is | What the projector sees | What's new |
What's new in this version | When turning on | Where every projector sits on the displays | Where
it should stand, across the wall | Where it should stand, down the wall | White | WHOLE ROOM -
drop to apply | Wi-Fi is down | Wi-Fi lost | Wi-Fi lost -> Wall notice | Width | Width of that
part | WifiTools | Wipe a wall people paint on | Wireframe | YEARLY | Your photo spots appear here
| Your room | YYYY-MM-DD or YYYY-MM-DD HH:MM
