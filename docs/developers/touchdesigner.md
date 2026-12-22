---
updated: 2026-12-22
related: [game-kit.md, ../reference/osc.md, unity.md]
---
# TouchDesigner, step by step

Put your TouchDesigner picture on the mapped wall, and bring the room into TouchDesigner.

**TouchDesigner** is a program for making live pictures by joining small boxes with wires. You draw
one flat picture on black, and lumap bends it onto every wall and door. The beat, hands, controllers
and touches come back as channels. It takes about ten minutes.

**Note:** nobody has run this script in TouchDesigner yet. It is written from Derivative's own
documentation for the 2025 builds, and [what is not checked](#what-is-not-checked) is listed below.

## Before you start

- Your surfaces are mapped, and lumap and TouchDesigner run on the same Windows computer.
- That computer has an Nvidia or AMD graphics card. Derivative says that
  [Spout in TouchDesigner](https://docs.derivative.ca/Syphon_Spout_Out_TOP) does not work on Intel
  graphics.
- You know which TouchDesigner you have:

| | Free (Non-Commercial) | Educational, Commercial and Pro |
|---|---|---|
| Largest picture | 1280 x 1280 | No limit |
| Paid work | Not allowed | Commercial and Pro only |

The script sees which one it is. With the free one it keeps the shape of your wall and makes the
picture smaller: 1280 x 720 for one full HD projector, 1280 x 360 for two side by side. It fits the
wall the same and is less sharp. The limits are Derivative's; see
[Licensing](https://docs.derivative.ca/Licensing) for today's.

## Get your picture on the wall

1. In lumap, open **Interactive > Game Mode > For game developers** and press **Export Complete Game
   Kit...**. Leave **TouchDesigner** ticked, then press **Choose a folder and export the kit**.
2. Open `touchdesigner/lumap_touchdesigner.py` from that folder in Notepad and copy all of it. lumap
   has already written the folder's name into it.
3. In TouchDesigner, make a Text DAT and paste. Right-click the Text DAT and choose Run Script. A
   component called `lumap` appears beside it.
4. In lumap, tick **Show a game's picture on the walls (Spout)**. An orange disc wanders over your
   walls.
5. Open the `lumap` component and drag your own TOP onto the TOP setting of `your_picture`. Your
   picture replaces the disc. To get the disc back, drag `example` there.
6. Under *Control from other apps (OSC)* in **Perform**, press **Start listening**, so that
   TouchDesigner can answer.

Then open **Check my game** in lumap. It says which part works and what to do about the rest. With
the free TouchDesigner, *Right size* stays at "not yet", and that is fine.

Keep your own work outside the `lumap` component. When the room or the projectors change, export the
kit again and run the script again: it keeps the picture you chose and sets the rest as it was.

## Draw on the real room

`see_on_the_room` shows your picture over a plan of your surfaces. Only you see it: the plan never
goes to the wall.

For a photo of the room in place of the plan, scan the room, press **Export Film & Story Kit...** and
give it the same folder. Then run the script again. The photo is a picture of your home, and it stays
in that folder until you share it.

Black is no light. Where your picture is black or see-through, the projector leaves the wall dark.

## Use the room

Read any channel from anywhere in your project:

```python
op('lumap/room')['beat']
```

Places run from 0 to 1, from the left and from the bottom, as TouchDesigner counts.

| Channels | What they say | What lumap needs |
|---|---|---|
| `beat` | 1 on the beat, then down to 0 in a quarter of a second | A song of the show plays, and lumap [has listened to it](../perform/show-maker.md). Or another program plays music, and you pressed *Listen to other programs* under *For game developers* since you opened the show |
| `energy`, `low`, `mid`, `high` | How loud it is: all of it, then the low, middle and high notes | A song of the show or the ambient sound plays, or another program's music after that press |
| `heard` | 1 while that sound is another program's, whose beats are less sure; 0 for lumap's own | The same |
| `player1_here`, `player1_stick_x`, `player1_stick_y`, `player1_press`, `player1_r`, `player1_g`, `player1_b` | The controller in seat 1: its left stick from -1 to 1, its Cross (A) and its colour | A controller with a [player's seat](../interactive/players.md) |
| `pointer0_x`, `pointer0_y`, `pointer0_aiming`, `pointer0_trigger` | Where the first controller points | A controller that can feel how it is turned |
| `light_x`, `light_y`, `light_strength`, `light_seen` | The brightest moving light, such as a torch | A camera |
| `zone_door`, `touch_door` | Movement in the zone called `door`, and 1 while somebody stays in it | A camera and a [zone](../interactive/zones-and-gestures.md) that you drew |
| `hand0_x`, `hand0_y`, `hand0_pinch`, `hand0_seen` | The first hand; the second is `hand1` | A camera, and the step below |
| `phone_steer`, `phone_pointer`, `phone_launch`, `phone_restart` | The phone's game pad; the last two count the presses | A phone on the [phone remote](../interactive/phone-remote.md) |

`lumap_hello` counts up once a second while lumap is there. A place is right on the wall only after a
room scan. A hand or a light that goes away keeps its last place, and its `_seen` goes to 0.

To try your work with no room, type a number into the `room_table` DAT.

### Hands need one more step

Game Mode does not make the camera look for hands by itself yet. Tie one sign to a message that does
nothing, and the camera looks for hands from then on:

1. In **Perform > Control**, on the *Camera* card, open **Details: any camera address** and type
   `/game/hello`.
2. Press **Learn as button** (and **A hand sign**, if it asks), pinch three times in front of the
   camera, and say yes when lumap asks whether it was a pinch.

*Forget* beside it turns this off again.

## Send something back

The `answer_lumap` DAT sends to lumap. Any of the [OSC addresses](../reference/osc.md) works:

```python
op('lumap/answer_lumap').sendOSC('/cue/go', [1])
op('lumap/answer_lumap').sendOSC('/show/master', [0.5])
op('lumap/answer_lumap').sendOSC('/game/rumble', ['brick'])
```

## If it goes wrong

Open TouchDesigner's Textport (`Alt+Shift+T`) first. The script says there what it made, and names
any setting that your build does not have.

| What you see | What to do |
|---|---|
| lumap waits for the Spout sender | Look at `to_lumap` in the component: Active must be on, and its Sender Name must be the one in lumap. **Found Spout senders** lists what lumap sees |
| The picture is there but black | Look at `wall_picture`. If it is black too, choose your TOP again in `your_picture` |
| The picture does not arrive on a laptop with Intel graphics | Spout in TouchDesigner needs an Nvidia or AMD card |
| `lumap_hello` stays at 0 | Tick **Show a game's picture on the walls (Spout)**. If it is on, another program may hold port 9001: choose another **Vision OSC port**, export the kit and run the script again |
| *Game hears lumap* says "not yet", and the channels move | Press **Start listening** on the OSC card, on port 9000 |

## Resolume, Notch, Unreal and others

Any program that sends its picture over Spout works the same way, without the script. Read
`canvas_width` and `canvas_height` in `stage.json`, draw at that size on black, and line things up on
`stage_template.png`. Then pick the program's name under **Found Spout senders**. If it hears OSC,
let it listen on port 9001 for [what lumap sends](../reference/osc.md#what-lumap-sends-to-a-game).

## What is not checked

- The script has run only against a stand-in that knows the names on Derivative's pages, never in
  TouchDesigner. The pages were read on 22 December 2026, when the newest build was 2025.33550. An
  older build may name some settings differently.
- Whether the free TouchDesigner sends Spout. Its pages mark what the free one lacks, and
  [Syphon Spout Out](https://docs.derivative.ca/Syphon_Spout_Out_TOP) has no such mark.

The operators it uses, on Derivative's pages:
[OSC In DAT](https://docs.derivative.ca/OSC_In_DAT) and
[its callback](https://docs.derivative.ca/OscinDAT_Class),
[OSC Out DAT](https://docs.derivative.ca/OscoutDAT_Class),
[DAT to CHOP](https://docs.derivative.ca/DAT_to_CHOP),
[Circle](https://docs.derivative.ca/Circle_TOP),
[Composite](https://docs.derivative.ca/Composite_TOP),
[Over](https://docs.derivative.ca/Over_TOP),
[Select](https://docs.derivative.ca/Select_TOP) and
[Movie File In](https://docs.derivative.ca/Movie_File_In_TOP).
