# People, hands and several cameras: how it should work

A plan, not a description of today's lumap. It was worked out on 2026-12-15 from the code and from a drawn room in a
script, not on a real wall. Each part is a task in `todo/`; this page holds what they share: the reasons, the sums and
every situation that was thought of.

Build order: `look-before-you-move-the-scene` first and alone (built on 2026-12-15, with its drawn rooms as tests in
`crates/lumap-vision/src/sides_tests.rs`). Then the half of `every-camera-earns-its-say` that needs no proof,
`cameras-come-back-by-themselves`, `one-honest-camera-light`, `camera-proves-it-sees-the-wall`,
`aim-a-camera-by-the-wall`. Then `drawn-room-with-people`, `what-the-camera-should-see`, `one-clock-for-all-cameras`,
`one-camera-desk`. Then `one-room-many-eyes` (one camera, then two, then its readers), `somebody-is-in-the-light`,
`nobody-means-nobody`. The rest follows.

## The geometry, once and simply

Projector at distance **D** from the wall, camera **b** to the side of it, something **z** in front of the wall.

1. **The wall map is only right on the wall.** Anything in front lands beside its true place by `b x z / (D - z)`. With
   D = 3 m: a hand 4 cm off the wall is 3 cm out with a camera 2 m to the side, and half a centimetre with the phone beside the
   projector. A body 1 m off the wall is **1 m** out with the side camera and 17 cm with the phone.
2. **A shadow is never out.** The wall pixels in shadow are exactly the pixels you block, from whatever camera you look. So:
   - every camera that sees the shadow gives the *same* answer in projector pixels, however different the bodies look. **The
     shadow is the name tag that ties two cameras' views of one person together**, with no need to know where the cameras stand;
   - to keep light off a face, use the shadow, not the body. Drawn room, adult at 0.5 to 1.5 m from the wall:

   | Camera | Face covered by the body's outline | By the shadow | Both | Light lost on the wall for nothing |
   |---|---|---|---|---|
   | beside the projector | 6 to 84 % | 67 to 100 % | 100 % | 3 to 14 % of the picture |
   | 2 m to the side | **0 %** | **100 %** | 100 % | up to 16 % |

3. **The projector is a second eye.** The tip of your finger and the tip of its shadow are `g = b z / (D - z)` apart on the wall.
   So `z = g D / (b + g)`. When they meet, you touch. With a reading good to 1.5 px in each picture (drawn sums, 9 of 10 readings,
   anything below zero written as 0):

   | Camera | Finger touching reads as | 4 cm off reads as | 15 cm off |
   |---|---|---|---|
   | 2 m to the side, 1280 px | 0 to 2 cm | 2 to 6 cm | 13 to 17 cm |
   | 1 m to the side, 1280 px | 0 to 3 cm | 1 to 7 cm | 12 to 18 cm |
   | beside the projector, 1280 px | 0 to 9 cm | 0 to 13 cm | 6 to 24 cm |
   | 2 m to the side, 640 px (action camera) | 0 to 3 cm | 1 to 7 cm | 12 to 18 cm |

   **A phone next to the projector cannot tell touching from hovering. A camera well to the side can, after a few pictures.**
4. **Being late.** The dark patch must be wider by `speed x (delay + one picture) x D / (D - z)`. Drawn room, body 1 m off the wall:

   | Camera | Slow step (0.3 m/s) | Walking (1.4 m/s) |
   |---|---|---|
   | Webcam, 0.1 s | 5 cm wider, 22 % of the picture dark | 21 cm wider, 35 % dark |
   | Good phone, 0.64 s | 29 cm, 41 % | 78 cm or more, 72 % |
   | Your phone, 1.5 s or more | 68 cm, 68 % | 78 cm or more, 72 %: the whole middle |

   Past about 35 cm a shaped patch is pointless: dim everything, or say it cannot be done.

## One tracked world

Every camera that knows the wall gives **sights**; one place turns them into **tracks**; everything in lumap reads the tracks and
never a camera.

```
 camera A --> what changed --> sights --+
 camera B --> what changed --> sights --+--> one clock --> the world: people, hands, torches
 projector's memory of what it showed --+         (who, where, how high, how sure, seen by whom, how old)
                                                          |
        paint, touch, zones, presence, companion, games, dimming, clock that steps aside, room map
```

- **Sight**: camera, *when it was taken*, kind (person, hand, shadow, torch, "something"), box, points, how sure, the place on
  the wall with its error in cm, and the direction it was seen in.
- **Track**: a number for this visit (no face, nothing kept), place on the wall, height over the wall and its error when known,
  speed, how sure, which cameras see it now, who it belongs to (a hand belongs to a person), and one of three states: **seen**,
  **guessed** (for 0.5 s at most), **gone**.

**How two sights are known to be the same thing**, first rule that can decide:
1. Two sights from the *same* camera at the same moment are always two things.
2. Both are joined to the same shadow: same person.
3. With two cameras' places known (`room3d()`): the two directions pass within 15 cm of each other.
4. On or near the wall: the two wall places lie within each other's error, where the error is a *line* towards the shadow, not a
   circle, because only the height is unknown.
5. Otherwise: one entered as the other did, and they move together for a second. One person in the room needs no rule.

When no rule decides, the newcomer waits half a second as "perhaps" and triggers nothing.

**The echo.** The slow phone sees you where you were 1.5 s ago. Compared with where you are *now*, you would become two people. So
each sight is compared with where each track *was* at the moment the sight was taken. This is the most likely bug in any such
system and gets its own test.

**Handing over.** In a drawn test one person walks to and fro between a quick camera (0.12 s late) and a slow one (0.95 s late) that
overlap a little, with 8 % of sights missing:

| Way | Middle error | Worst twentieth | Biggest jump between two drawn pictures |
|---|---|---|---|
| Newest report wins (two streams simply joined) | 20 cm | 106 cm | 97 cm |
| Average of both | 39 cm | 97 cm | 36 cm |
| **One clock**: sorted by when taken, carried on for 0.4 s at most | **7 cm** | 65 cm | 33 cm |
| The same, gliding to the new place instead of jumping | 15 cm | 74 cm | **13 cm** |

The 65 cm is where only the slow camera sees: about a second old, and nothing repairs that. So the two quick answers are kept
apart: **pointing and dimming use the sharp one, drawings use the gliding one.**

Implementation note (`one-clock-for-all-cameras`, foundation in `lumap-session::vision` and `vision_clock.rs`): every distinct
camera frame is dated to `taken = arrived - delay(camera)` with spread equal to half a frame interval plus measured arrival
unevenness, using delay priority `Scan > Proof > Expect > Unknown` (an unknown-delay camera may count people, not place them).
Identical consecutive frames are skipped without refreshing `at`, `changed`, or `taken` so a stuck camera grows old instead of
being believed forever. The shared `WorldClock` retains 6 s of sights, inserts late sights in chronological order, caps
carry-on at 0.4 s, prevents a camera over 0.5 s behind the quickest one seeing the same spot from steering (it confirms, counts,
and keeps track numbers alive), glides drawn positions over 0.15 s, and exposes `suggest_delay_offset` for along-path drift.
One camera's own detectors are told when its pictures came instead: they only need the time between two pictures, which the
delay does not change, while a delay estimate that moves would stop their time or make it jump.

A `RoomClock` (`vision_room_clock.rs`) is where several cameras meet: it takes the dated reports of their workers, places each
light and hand through that camera's own scan map, and keeps lights and hands on a `WorldClock` each. It counts from one moment
for all cameras, because `Seen::taken_secs` counts from when each worker began and two of them do not compare. Until a slow
camera's pictures reach the moment a quick one saw somebody, the two are counted as one person when a brisk walk (2 m/s) could
join them; the replay decides again once they have. The app does not
use it yet: every job still goes to one camera, so there is nothing to join. `one-room-many-eyes` gives the wall its second
worker and moves the readers over; `slow-camera-says-it-only-counts` tells a person which camera steers.

**Which camera to believe at a spot.** `trust = how well it sees that spot (merged()) x size of the thing in its picture (a hand under
40 px counts less) x how fresh x well lit, not burnt out x its proof`. The best one steers. Others join only when they are at
least half as good. A similar rule is used in large systems: another camera's reading is taken only if it sees the target
better and from nearer ([MV3DT](https://arxiv.org/html/2606.13127)).

**When cameras disagree** by more than their errors, for longer than a second:
1. Does one camera's picture of the still room no longer match its scan photo? Then that one moved; it loses its proof.
2. Does the shadow agree with one? Believe that one.
3. Three or more: the odd one out waits.
4. Else keep the one that was already steering and say: "Two cameras disagree by 12 cm near the door. Check them."
Never average two answers that disagree: the middle is wrong for both.

**Not seen is not "not there".** A missing sight only counts against a track at spots that camera can really see: inside its proven
part, lit, not behind somebody. When no camera can judge a spot, the track is "guessed", then "gone", and nothing says "left".

**Left and right.** A place on the wall never depends on mirroring, because the scan's map already holds it. Which *hand* it is does
(`gestures.rs:62-64` assumes a selfie picture). The map also gives the answer for free: if going right in the picture means going left on
the wall, the camera is mirrored, so left and right are swapped back. The same sign turned round in *one patch* of the picture means
a mirror on the wall: that patch is left out.

**Three people, six hands.** Six numbers, matched to the nearest guess, and each wrist to the person whose box holds it. More than two
hands on one person is a mistake: the least sure waits. Hands that touch may swap; nothing may break when they do.

## Every situation

*Today* was seen in the code; (d) is from the drawn room, (s) is suspected. The last column names the task that does it.

| Situation | Today | Should | How it knows | By |
|---|---|---|---| --- |
| **Cameras** | | | |  |
| Hand seen by one of two wall cameras | Followed only if it is the one chosen camera | Followed | Each camera's own scan map | `one-room-many-eyes` |
| Hand seen by both | Second one ignored | One hand, steadier | Same shadow, or directions that cross | `one-room-many-eyes` |
| Hand seen by neither for a moment | Pen lifts; the companion says "left" | Carried on 0.5 s, then let go; no jump on return | Last speed; same place within 3 s keeps its number | `one-room-many-eyes` |
| Person walks from one view to the other | Lost | Same person, glides | Compared at the time of taking | `one-room-many-eyes`, `one-clock-for-all-cameras` |
| Two cameras disagree | Cannot happen: one is used | Believe the one the shadow agrees with; say so | Rule above | `one-room-many-eyes` |
| Phone 1.5 s late, webcam 0.1 s | Whichever is chosen | Webcam steers, phone confirms and counts | Measured delay | `one-clock-for-all-cameras` |
| Delay grows while the phone gets hot | Not noticed | Its sights count less, then not at all for pointing | `what-the-camera-should-see` keeps the delay fresh | `one-clock-for-all-cameras` |
| Different size or speed of pictures | Another size than the scan's: shadows off, silently | Shrunk to one grid, weight by size | Size is in every picture | `one-room-many-eyes` |
| One camera stuck | Believed for ever | Out of the vote at once | Hub knows it is frozen; `cameras-come-back-by-themselves` | `one-clock-for-all-cameras` |
| One camera unplugged | All watching stops if it was the one | The next one takes over, said on its card | Hub | `one-room-many-eyes`, `who-sees-what` |
| Camera nudged | Found after 15 to 45 s, never in a show | Loses wall places at once, also in a show | Still parts of the picture shifted | `every-camera-earns-its-say` |
| Somebody carries the phone that is the camera | Places go on, wrong | That camera says nothing; others go on | Whole picture slides | `every-camera-earns-its-say` |
| Camera not scanned | Taken for a mirrored desk camera over the whole wall | Presence only, or whole-picture dimming if proved | No map | `every-camera-earns-its-say` |
| Camera mirrored | Place right; left and right hand swapped | Both right | Sign of its map | `one-room-many-eyes` |
| Camera sees only part of the wall | Nothing said | Used there, "no camera" elsewhere | Proof squares, `merged()` | `every-camera-earns-its-say`, `who-sees-what` |
| Camera looks at the sofa | Wall features use it anyway | Presence, never wall | `looks_at` (`camera-proves-it-sees-the-wall`) | `every-camera-earns-its-say`, `nobody-means-nobody` |
| Three people, six hands | Two hands found, one used | Six, each with its person | Numbers, wrist in box | `one-room-many-eyes`, `spend-the-looking-where-it-counts` |
| **In the beam** | | | |  |
| Standing in the beam, side webcam | Light stays on (our tree) | Light goes low on the body within 0.2 s | Shadow | `somebody-is-in-the-light` |
| Standing in the beam, only the phone | Light stays on | Whole picture to 30 % after the phone's delay, and lumap says it is late | Shadow or body, late | `somebody-is-in-the-light` |
| Standing in the beam, no camera | Light stays on | The same, honestly; *People walk here* stays dim | Not knowable | `somebody-is-in-the-light` |
| Standing still for minutes | Branch: flashes of full light (d) | Low steady light, no flashes | A little light is always left, so the shadow stays visible | `somebody-is-in-the-light` |
| Walking through fast | Branch: the patch runs behind (d) | Webcam: wider patch. Phone: whole picture or nothing | Speed and delay | `somebody-is-in-the-light` |
| Child or pet right at the projector | Nothing | Whole picture to 10 % at once | A shadow over 45 % of the picture with soft edges | `somebody-is-in-the-light` |
| Cue jumps to white while somebody is there | Full flash | Fades up over 0.5 s | Somebody in the beam in the last 10 s | `somebody-is-in-the-light` |
| White shirt becomes a screen | Part of it may pass for wall | Found by outline and shadow | Wall's own pattern is hidden | `shadow-body-or-only-dark` |
| Dark shirt | Taken for shadow | The same for dimming; a person for counting | Person finder (`somebody-not-something`) | `shadow-body-or-only-dark` |
| Finger on the wall | Nothing (map says where, not whether) | Touch, with a camera well to the side | Hand and shadow meet | `shadow-is-a-second-eye` |
| Hand paints close to the wall, camera at the side | Dot 3 cm off at 4 cm | Dot at the finger | Same | `shadow-is-a-second-eye` |
| Clock hidden by somebody standing there | Hidden | Fades, shows on the nearest free place, comes back | Share of its pixels in shadow | `clock-steps-aside` |
| Message while I stand in front of it | Projected on me | Shown beside me | Same | `clock-steps-aside` |
| Shadow game or effect running | Light aimed at the body | Drawn round and after the shadow | Effect says "shadows welcome" | `shadow-tricks-keep-out-of-faces` |
| Two projectors, one blocked | Dark | Other one fills | Both maps; pixel blocked in one | later |
| **Checks** | | | |  |
| Person there when the projector is checked | Scene moved or hidden (d) | "Something is in the way", tried again later | Sides of the light disagree | `look-before-you-move-the-scene` |
| Chair or plant left in the beam | Same fault, for ever | After 10 min: "Something new stands in the light. Scan again?" | Still, not a person | `look-before-you-move-the-scene`, `shadow-body-or-only-dark` |
| Person walks through a scan | Hole or ghost (s) | That pair again | The scan repeats a pair that went wrong | `check-each-pair-and-shoot-again` |
| Opening a show with people about | "The projector has moved" (d) | Nothing said until it can be judged | As above | `look-before-you-move-the-scene` |
| Brightness taken from a desk camera | Yes (`every-feature-asks-the-camera-first`) | Only from a camera that sees the wall | Proof | `every-camera-earns-its-say` |
| **The room** | | | |  |
| Sunset during a long evening | Wall slowly becomes "shadow" or stops being one (s) | Nothing | B ages slowly where nobody stands | `shadow-body-or-only-dark` |
| Lamp switched on | Same, at once | One quiet second, then goes on | Most cells differ alike | `shadow-body-or-only-dark` |
| Car headlights sweep by | Presence wakes | Nothing | Brighter than a projection can be | `shadow-body-or-only-dark`, `nobody-means-nobody` |
| Television beside the wall | Presence never rests | Nothing; its actors are not guests | People who never leave one rectangle; or you mark *Ignore this* | `nobody-means-nobody` |
| Curtain moves | Presence never rests | Nothing | Not a person; outside the beam | `nobody-means-nobody` |
| Cat or dog | Wakes the room, moves the scene | Does neither; a small shadow may still play | Size, person finder | `look-before-you-move-the-scene`, `nobody-means-nobody` |
| Mirror or glossy door | Person may appear twice (s) | Once | Map turned round in that patch | `one-room-many-eyes` |
| Smoke, haze, steam | Everything differs (s) | Judge nothing; say "The air is hazy" after a minute | Most cells brighter alike | `shadow-body-or-only-dark` |
| Very bright wall, burnt out | Cannot see small changes | Shadows still work there; touch does not | E is at the top of the scale | `shadow-body-or-only-dark` |
| Total darkness, projector black | Camera sees noise; may say empty | "Cannot see", holds the last state | E and O both near nothing | `nobody-means-nobody` |
| Moving content behind a person | False shadows | None | Right picture for the right time (`what-the-camera-should-see`) | `shadow-body-or-only-dark`, `one-clock-for-all-cameras` |
| Person reads without moving | Room rests or goes dark | Stays awake | Person finder, any camera | `nobody-means-nobody` |
| Somebody leaves through a spot no camera sees | "Empty" after the quiet time | Same, but later and gently | Last seen at an exit, not in the middle | `nobody-means-nobody` |

## With the gear at hand

| You have | Useful for | Not worth it |
|---|---|---|
| **The phone alone**, 1.5 to 4 s late | The projector check, trust, names for shadows, presence, shadow tricks; the clock that steps aside; whole-picture dimming | Touch, shaped dimming, following a hand |
| **+ laptop or USB webcam at the wall**, about 0.1 s | Everything. This is the step that changes the most | |
| **+ action camera**, 640 x 360, about 12 a second | A third view of who is where; filming | Touch; small hands. Its picture starts once per battery, so do not spend it on tracking alone |
| **+ more phones** | Who is in which corner, presence, filming | Speed: ten slow cameras are still slow |

## Left out on purpose

- **Averaging the cameras' answers:** worse than the better one alone in the drawn test (39 cm against 20).
- **Stitching the cameras into one picture:** the wall map already joins them; bodies cannot be stitched.
- **One big network for all cameras together:** needs training on your room and a graphics card.
- **Knowing which person it is** by face, height or clothes: not wanted; a number for the visit is enough.
- **An infrared lamp and camera:** the cleanest way to see people in a projection, but it is more to buy and set up. One line in the help.
- **Depth cameras:** the same.
- **A black hole round the person:** the camera loses them there. Low light is better.
- **Guessing over half a second ahead to hide the phone's delay:** wrong at every turn.
- **A sound or a flash to warn people near the lens:** a flash is the problem, and parties are loud.
- **Second projector fills the shadow:** right, and well proven by others, but it waits for a second projector. It belongs in `scan-sets-up-several-projectors`: give each wall spot to the projector that still
  reaches it, at once, not by slow correction.
- **Promising eye safety:** never. It is a comfort.
