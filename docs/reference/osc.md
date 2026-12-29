---
updated: 2026-12-22
related: [../perform/control.md, cli.md]
---
# OSC addresses

Every message lumap answers and sends. Switch OSC on in **Perform > Control**, on the **Control from other apps (OSC)** card: choose a port (9000 at first) and press **Start listening**.

Each message has one value, the first argument. `<id>` is the name of a surface, projector, cue or piece of content, as the app shows it. `<number>` is a lamp's, under **More** on its controller's card. A message without a value counts as 1. A number past its range is set to the nearest end. Messages may come in bundles; bundles inside bundles count up to 8 deep, and a packet that nests them deeper than 32 is thrown away whole. "In cues" says whether a cue stores the value, so GO can fade it.

A button on a control surface often sends 1 when it is pressed and 0 when it is let go. lumap hears the 0 and does nothing with it, so letting go of a GO, Back, Pause or Resume button never fires it a second time. A cue message with no argument, or with a single Nil argument (some senders bang a trigger that way), is a press. A GO of one cue while the pre-show countdown runs ends the countdown, and the show stays on that cue.

To copy the address of something on screen, right-click its slider and choose **Copy OSC path**. Widgets, clocks and pets have more addresses than this page lists; that menu shows them.

## /cue

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/cue/go` | GO the next cue | nothing, or 1; 0 is ignored | `/cue/go` | no |
| `/cue/<id>/go` | GO one cue | nothing, or 1; 0 is ignored | `/cue/opening/go` | no |
| `/cue/back` | Back to the cue before | nothing, or 1; 0 is ignored | `/cue/back` | no |
| `/cue/stop` | Stop the fade, the list and the music | nothing | `/cue/stop` | no |
| `/cue/pause` | Hold the show: fade, next cue, music | nothing, or 1; 0 is ignored | `/cue/pause 1` | no |
| `/cue/resume` | Let a paused show run on | nothing, or 1; 0 is ignored | `/cue/resume 1` | no |
| `/cue/seek` | Move the show and its music to this time | seconds | `/cue/seek 90` | no |
| `/cue/active` | Only sent back: id of the active cue, or empty when stopped | not answered | `/cue/active opening` | no |
| `/cue/next` | Only sent back: id of the next cue, or empty at the end | not answered | `/cue/next verse` | no |

## /show

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/show/blackout` | Every projector black | 0 or 1 | `/show/blackout 1` | no |
| `/show/master` | Brightness of the whole show | 0 to 1 | `/show/master 0.8` | no |
| `/show/go_guard` | Seconds a doubled GO is ignored | 0 to 5 | `/show/go_guard 0.5` | no |
| `/show/moment` | Every room effect and look on the wall does its big moment now | nothing, or 1; 0 is ignored | `/show/moment 1` | no |

## /music

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/music/volume` | How loud the songs are | 0 to 1 | `/music/volume 0.7` | no |
| `/music/outside` | Move the music looks with music other apps play | 0 or 1 | `/music/outside 1` | no |

## /record

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/record/start` | Record the show through the camera | nothing, or 1; 0 is ignored | `/record/start 1` | no |
| `/record/stop` | Stop recording | nothing, or 1; 0 is ignored | `/record/stop 1` | no |
| `/record/toggle` | Start or stop recording | nothing, or 1; 0 is ignored | `/record/toggle 1` | no |
| `/record/active` | Record or not; sent back when it changes | 0 or 1 | `/record/active 1` | no |

## /ambient

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/ambient/on` | Show the ambient scene or send it away | 0 or 1 | `/ambient/on 1` | no |
| `/ambient/toggle` | Show it if it is away, send it away if it shows | nothing, or 1; 0 is ignored | `/ambient/toggle 1` | no |
| `/ambient/hold` | Hold it off | 0 or 1 | `/ambient/hold 1` | no |
| `/ambient/override` | Take the room over from its own rules, or hand it back | 0 or 1 | `/ambient/override 1` | no |
| `/ambient/resume` | Hand the room back to its own rules | nothing, or 1; 0 is ignored | `/ambient/resume 1` | no |
| `/ambient/night` | Toggle Evening wind-down warm-amber filter and brightness ceiling | 0 or 1 | `/ambient/night 1` | no |
| `/ambient/quiet` | 0 lifts the quiet hours for tonight, 1 keeps them again | 0 or 1 | `/ambient/quiet 0` | no |
| `/ambient/friends` | 1 says friends are here: only names of apps on the wall; only a person at the computer or on the phone turns it off | 1 | `/ambient/friends 1` | no |
| `/ambient/follower/pin` | Pin all follower screens onto their current wall, or unpin to resume following | 0 or 1 | `/ambient/follower/pin 1` | no |
| `/ambient/follower/<id>/pin` | Pin one follower screen onto its current wall, or unpin it | 0 or 1; nothing toggles | `/ambient/follower/reading/pin 1` | no |
| `/ambient/follower/zone` | Switch the follower screens to a zone's layout, or leave it | a zone's name; empty or 0 leaves | `/ambient/follower/zone "desk"` | no |
| `/ambient/focus` | Focus / Do Not Disturb on or off | 0 or 1; nothing toggles | `/ambient/focus 1` | no |
| `/ambient/path_light` | Start the night Path Light glow; 0 ends it | 1 or 0 | `/ambient/path_light 1` | no |
| `/ambient/last_light/wake` | When Last Light is all the way up in the morning; anything but a number turns it off | minutes after midnight, 0 to 1439 | `/ambient/last_light/wake 420` | no |
| `/ambient/last_light/bedtime` | When Last Light is dark, in minutes after midnight; turns Real sunset off | 0 to 1439 | `/ambient/last_light/bedtime 1380` | no |
| `/ambient/last_light/real_sunset` | Last Light starts to go down when the sun sets outside | 0 or 1 | `/ambient/last_light/real_sunset 1` | no |
| `/ambient/last_light/takes` | How many minutes Last Light takes to go down, and to come up | 5 to 90 | `/ambient/last_light/takes 30` | no |
| `/ambient/last_light/glow` | How bright its night glow is, in percent | 0 to 15 | `/ambient/last_light/glow 12` | no |
| `/ambient/grab` | Enable or disable room grab-and-snap movement | 0 or 1 | `/ambient/grab 1` | no |
| `/ambient/active` | Only sent back: 1 while the scene is on the wall | not answered | `/ambient/active 1` | no |
| `/ambient/enabled` | Comes on between shows by itself | 0 or 1 | `/ambient/enabled 1` | no |
| `/ambient/part_cross_minutes` | Minutes a change between parts of the day fades over | 0 to 60 | `/ambient/part_cross_minutes 10` | no |
| `/ambient/check_position` | Check whether a projector moved before showing the ambient scene | 0 or 1 | `/ambient/check_position 1` | no |
| `/ambient/level` | Its brightness | 0 to 1 | `/ambient/level 0.6` | no |
| `/ambient/sound` | Its sounds heard | 0 or 1 | `/ambient/sound 0` | no |
| `/ambient/sound_level` | How loud its sounds are | 0 to 1 | `/ambient/sound_level 0.4` | no |
| `/ambient/style_pack` | The style its pieces share, by name, or none | text | `/ambient/style_pack none` | no |
| `/ambient/piece/<id>/opacity` | How solid one piece is | 0 to 1 | `/ambient/piece/moon/opacity 0.5` | no |
| `/ambient/piece/<id>/visible` | One piece shown or hidden | 0 or 1 | `/ambient/piece/moon/visible 1` | no |
| `/ambient/piece/<id>/backdrop` | Whether one piece is drawn behind the others | 0 or 1 | `/ambient/piece/moon/backdrop 0` | no |
| `/ambient/piece/<id>/blend` | How one piece mixes with what is under it: normal, add, screen or multiply | text | `/ambient/piece/moon/blend screen` | no |
| `/ambient/piece/<id>/style_pack` | Style one piece uses by name, or none | text | `/ambient/piece/moon/style_pack none` | no |
| `/ambient/piece/<id>/layer/<lid>/opacity` | How solid one layer of a piece is | 0 to 1 | `/ambient/piece/moon/layer/glow/opacity 0.5` | no |
| `/ambient/piece/<id>/layer/<lid>/visible` | One layer of a piece shown or hidden | 0 or 1 | `/ambient/piece/moon/layer/glow/visible 1` | no |
| `/ambient/piece/<id>/layer/<lid>/blend` | How one layer of a piece mixes: normal, add, screen or multiply | text | `/ambient/piece/moon/layer/glow/blend add` | no |
| `/ambient/presence/enabled` | The room notices whether somebody is there | 0 or 1 | `/ambient/presence/enabled 1` | no |
| `/ambient/presence/rest_after_secs` | Seconds without anybody before the room rests | 1 to 86400 | `/ambient/presence/rest_after_secs 300` | no |
| `/ambient/presence/dark_after_secs` | Seconds without anybody before the room goes dark | 2 to 86400 | `/ambient/presence/dark_after_secs 1800` | no |
| `/ambient/presence/rest_level` | How bright the resting room is | 0.05 to 0.9 | `/ambient/presence/rest_level 0.3` | no |
| `/ambient/part_cross_minutes` | Minutes one part of the day takes to fade into the next | 0 to 60 | `/ambient/part_cross_minutes 5` | no |
| `/ambient/check_position` | lumap may flash the wall white, then black, to see that the projector has not moved | 0 or 1 | `/ambient/check_position 0` | no |

## /surface

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/surface/<id>/opacity` | How solid a surface is | 0 to 1 | `/surface/wall/opacity 0.5` | yes |
| `/surface/<id>/level` | How bright a surface is | 0 to 1 | `/surface/wall/level 0.8` | no |
| `/surface/<id>/visible` | A surface shown or hidden | 0 or 1 | `/surface/wall/visible 0` | yes |
| `/surface/<id>/z` | Its place in the stack; higher is in front | -100000 to 100000 | `/surface/wall/z 2` | no |
| `/surface/<id>/corner/<n>/x` | A corner across the picture; corners are 0 to 3, clockwise from top left | any number | `/surface/wall/corner/0/x 0.1` | no |
| `/surface/<id>/corner/<n>/y` | The same corner, down the picture | any number | `/surface/wall/corner/0/y 0.1` | no |
| `/surface/<id>/crop/x` | Left edge of the part of the content shown | 0 to 0.99 | `/surface/wall/crop/x 0.25` | no |
| `/surface/<id>/crop/y` | Top edge of that part | 0 to 0.99 | `/surface/wall/crop/y 0.25` | no |
| `/surface/<id>/crop/w` | Width of that part | 0.01 to 1 | `/surface/wall/crop/w 0.5` | no |
| `/surface/<id>/crop/h` | Height of that part | 0.01 to 1 | `/surface/wall/crop/h 0.5` | no |
| `/surface/<id>/fit` | The picture's shape: 0 is Stretch, 1 is Fill, 2 is Whole picture, and between them it is part way | 0 to 2 | `/surface/wall/fit 1` | no |
| `/surface/<id>/focus/x` | The point Fill keeps in view, across the picture | 0 to 1 | `/surface/wall/focus/x 0.5` | no |
| `/surface/<id>/focus/y` | The same point, down the picture | 0 to 1 | `/surface/wall/focus/y 0.42` | no |

## /output

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/output/<id>/enabled` | A projector on or off in the show | 0 or 1 | `/output/left/enabled 1` | yes |
| `/output/<id>/brightness` | A projector's brightness | 0 to 4 | `/output/left/brightness 1.1` | yes |
| `/output/<id>/contrast` | Its contrast | 0 to 4 | `/output/left/contrast 1` | yes |
| `/output/<id>/gamma` | Its gamma | 0.2 to 5 | `/output/left/gamma 1` | yes |
| `/output/<id>/sharpen` | Its sharpening | 0 to 2 | `/output/left/sharpen 0.3` | no |
| `/output/<id>/gain/r` | How much red it shows | 0 to 2 | `/output/left/gain/r 0.95` | no |
| `/output/<id>/gain/g` | How much green it shows | 0 to 2 | `/output/left/gain/g 1` | no |
| `/output/<id>/gain/b` | How much blue it shows | 0 to 2 | `/output/left/gain/b 1.05` | no |
| `/output/<id>/linear_light` | Layers add up the way light does, on or off | 0 or 1 | `/output/left/linear_light 1` | no |
| `/output/<id>/blend/<edge>/width` | How much of the picture one edge fades over: left, right, top or bottom | 0 to 1 | `/output/left/blend/right/width 0.2` | no |
| `/output/<id>/blend/gamma` | The blend gamma, to even out a seam | 0.5 to 4 | `/output/left/blend/gamma 2.2` | no |

## /source

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/source/<id>/play` | A film plays or is held | 0 or 1 | `/source/clip/play 1` | yes |
| `/source/<id>/loop` | A film starts again at its end | 0 or 1 | `/source/clip/loop 1` | yes |
| `/source/<id>/speed` | How fast it plays; 1 is as filmed | 0 to 16 | `/source/clip/speed 0.5` | yes |
| `/source/<id>/restart` | A film from its start; a look with a beginning starts again | nothing, or any value | `/source/clip/restart` | no |
| `/source/<id>/moment` | A room effect, or a look that has one, does its big moment now | nothing, or 1; 0 is ignored | `/source/arcs/moment 1` | no |
| `/source/<id>/audio_reactive` | A look moves with the music | 0 or 1 | `/source/look/audio_reactive 1` | no |
| `/source/<id>/beats_per_cycle` | A look with a pulse keeps the song's beat: beats to a round; 0 runs at its own speed | 0 to 64 | `/source/look/beats_per_cycle 4` | no |
| `/source/<id>/dial` | A look with a dial of its own sets it, such as how many stars the night sky has | 0 to 1 | `/source/sky/dial 0.75` | no |
| `/source/<id>/brightness` | How bright a light looks | 0 to 1 | `/source/lamplight/brightness 0.4` | yes |
| `/source/<id>/warmth` | How warm a light burns, in kelvin; lower is redder | 1800 to 6500 | `/source/lamplight/warmth 2200` | yes |
| `/source/<id>/softness` | How gently a light fades | 0 to 1 | `/source/lamplight/softness 0.7` | yes |
| `/source/<id>/match_controllers` | The controllers glow as this light does | 0 or 1 | `/source/lamplight/match_controllers 1` | no |
| `/source/<id>/color/r` | Red channel of a solid colour or generator | 0 to 1 | `/source/lamplight/color/r 1` | no |
| `/source/<id>/color/g` | Green channel of a solid colour or generator | 0 to 1 | `/source/lamplight/color/g 0.8` | no |
| `/source/<id>/color/b` | Blue channel of a solid colour or generator | 0 to 1 | `/source/lamplight/color/b 0.5` | no |
| `/source/<id>/color/a` | Alpha channel of a solid colour or generator | 0 to 1 | `/source/lamplight/color/a 1` | no |
| `/source/<id>/color/<r\|g\|b\|a>` | One part of the colour of a plain colour or of a look: red, green, blue or how solid | 0 to 1 | `/source/sky/color/r 0.8` | no |
| `/source/<id>/text` | The words a room effect writes | text | `/source/room/text "Hello"` | no |
| `/source/<id>/size` | How wide the brush is on a wall people paint on | 2 to 80 | `/source/mural/size 24` | no |
| `/source/<id>/fade_seconds` | Seconds until paint fades from a wall people paint on; 0 keeps it | 0 to 30 | `/source/mural/fade_seconds 10` | no |
| `/source/<id>/passes` | How many times the notification banner shows each one | 1 to 10 | `/source/banner/passes 2` | no |
| `/source/<id>/wide` | How wide the notification banner's letters run | 1 to 32 | `/source/banner/wide 8` | no |
| `/source/<id>/style` | How the notification banner draws: rich or plain | rich or plain | `/source/banner/style plain` | no |
| `/source/<id>/images` | The notification banner shows the picture that came with one | 0 or 1 | `/source/banner/images 1` | no |
| `/source/<id>/image_peak` | How bright that picture gets | 0 to 1 | `/source/banner/image_peak 0.8` | no |
| `/source/<id>/picture_scale` | How much of the banner's height that picture takes | 0.4 to 1 | `/source/banner/picture_scale 0.7` | no |
| `/source/<id>/frame` | A frame around that picture | 0 or 1 | `/source/banner/frame 1` | no |
| `/source/<id>/frame_harmony` | How the frame's colour is found from the picture's | auto, analogous, complementary or split | `/source/banner/frame_harmony auto` | no |
| `/source/<id>/text_follows_frame` | The banner's words take the frame's colour | 0 or 1 | `/source/banner/text_follows_frame 1` | no |
| `/source/<id>/peak` | How bright the notification glow gets | 0 to 1 | `/source/glow/peak 0.6` | no |

## /paint

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/paint/<id>/clear` | Wipe a wall people paint on | nothing | `/paint/mural/clear` | no |

## /game

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/game/enabled` | Game Mode on | 0 or 1 | `/game/enabled 1` | no |
| `/game/stream_vision` | Stream camera vision OSC events to the game | 0 or 1 | `/game/stream_vision 1` | no |
| `/game/fallback_to_ambient` | Show the ambient scene when no game runs | 0 or 1 | `/game/fallback_to_ambient 1` | no |
| `/game/keep_game_focus` | Keep keyboard focus on the game window | 0 or 1 | `/game/keep_game_focus 1` | no |
| `/game/tilt` | Steer by tilting the controller | 0 or 1 | `/game/tilt 0` | no |
| `/game/spout_sender` | Name of the Spout/Syphon sender Game Mode receives | text | `/game/spout_sender LumapGame` | no |
| `/game/osc_port` | UDP port lumap sends Game Mode Vision OSC to | a number | `/game/osc_port 9001` | no |
| `/game/difficulty` | How hard Room Breaker is: chill, normal or arcade | text | `/game/difficulty chill` | no |
| `/game/deadzone` | Stick deadzone, in percent | 0 to 40 | `/game/deadzone 15` | no |
| `/game/vibration` | Controllers may vibrate | 0 or 1 | `/game/vibration 1` | no |
| `/game/vibration_percent` | How strongly they vibrate | 0 to 100 | `/game/vibration_percent 70` | no |
| `/game/tilt` | Tilting the controller steers the game | 0 or 1 | `/game/tilt 1` | no |
| `/game/stream_vision` | Send what the camera sees to the game | 0 or 1 | `/game/stream_vision 1` | no |
| `/game/fallback_to_ambient` | Show the ambient scene when the game's picture is not there | 0 or 1 | `/game/fallback_to_ambient 1` | no |
| `/game/keep_game_focus` | A click on a projector window never takes the keyboard from the game | 0 or 1 | `/game/keep_game_focus 1` | no |
| `/game/spout_sender` | The name of the Spout sender the game's picture comes from | text | `/game/spout_sender MyGame` | no |
| `/game/osc_port` | The port lumap sends what the camera sees to | 1 to 65535; anything else is refused | `/game/osc_port 9001` | no |
| `/game/rumble` | Vibrate the player's controller | 0 to 1, a preset (tap, brick, portal, door, heavy, heartbeat, max, stop), clip:a clip's name, or left,right,ms,hz | `/game/rumble heartbeat` | no |
| `/game/hello` | A game's answer to `/lumap/hello`: it hears lumap | 1 | `/game/hello 1` | no |
| `/game/sound/place` | Play a game sound from a place in the room on the room's speakers | text: sound, x, y (0 to 1) and gain | `/game/sound/place "brick 0.2 0.5 1"` | no |
| `/game/lightbar` | The controller's light while a game runs; release hands it back | a colour name, #RRGGBB, r,g,b, r,g,b,on,off, or release | `/game/lightbar #E86F2C` | no |
| `/game/lamp/<number>/rgb` | One lamp's own colour: #RRGGBB, r,g,b or a name; room follows the room again | text | `/game/lamp/2/rgb #FF8428` | no |
| `/game/lamp/<number>/follow` | That lamp glows with the room's colour | 0 or 1 | `/game/lamp/2/follow 1` | no |
| `/game/lamp/<number>/brightness` | That lamp's brightness, of the room's | 0 to 1 | `/game/lamp/2/brightness 0.5` | no |
| `/game/lamp/<number>/rumble` | That lamp may buzz when an arc strikes it | 0 or 1 | `/game/lamp/2/rumble 0` | no |

## /lightbar

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/lightbar/r` | Room lamp red | 0 to 1 | `/lightbar/r 1` | yes |
| `/lightbar/g` | Room lamp green | 0 to 1 | `/lightbar/g 0.5` | yes |
| `/lightbar/b` | Room lamp blue | 0 to 1 | `/lightbar/b 0.2` | yes |
| `/lightbar/rgb` | Room lamp colour in one message: #RRGGBB, r,g,b or a name | text | `/lightbar/rgb #FF8428` | no |
| `/lightbar/brightness` | Room lamp brightness | 0 to 1 | `/lightbar/brightness 0.6` | yes |
| `/lightbar/mode` | What drives it: show, ambient, manual or off | text | `/lightbar/mode ambient` | no |
| `/lightbar/effect` | How it moves: solid, breathe, candle or pulse | text | `/lightbar/effect candle` | no |
| `/lightbar/breath_rumble` | The controller swells faintly with each breath of the lamp | 0 or 1 | `/lightbar/breath_rumble 1` | no |
| `/lightbar/tile_alert` | The lamp flashes once when a status tile needs eyes | 0 or 1 | `/lightbar/tile_alert 1` | no |

## /tool_stage

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/tool_stage/button` | Take the Set up card off the wall, or put the next one up in its place | back, next | `/tool_stage/button back` | no |

## /screens

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/screens/cover` | Cover every shared screen on the wall with black. OSC can cover, never uncover: that is done on the computer or the full remote | 1 or cover; 0 is refused | `/screens/cover 1` | no |

## /lumap

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/lumap/stage/audio/sfx_at` | Play a game sound from a point on a surface; lumap answers the game with `/lumap/stage/audio/mix` | text: sound, surface, u, v (0 to 1), then volume and pitch if you like | `/lumap/stage/audio/sfx_at "brick wall 0.5 0.5"` | no |
| `/lumap/stage/audio/emitter_pos` | Say where a sound of the game is in the room; lumap answers the game with its mix | text: id, x, y, z, then radius if you like | `/lumap/stage/audio/emitter_pos "engine 1.0 0.5 2.0"` | no |
| `/lumap/follower/pin` | Pin all follower screens onto their current wall, or unpin them | 0 or 1 | `/lumap/follower/pin 1` | no |
| `/lumap/follower/<id>/pin` | Pin one follower screen onto its current wall, or unpin it | 0 or 1; nothing toggles | `/lumap/follower/reading/pin 1` | no |
| `/lumap/follower/zone` | Switch the follower screens to a zone's layout, or leave it | a zone's name; empty or 0 leaves | `/lumap/follower/zone "desk"` | no |
| `/lumap/error` | Only sent back to the sender: why an OSC message was refused | not answered | `/lumap/error "unknown"` | no |

## /camera

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/camera/hands` | Hand signs on or off | 0 or 1 | `/camera/hands 1` | no |

## /screens

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/screens/cover` | Cover every computer screen on the wall (1 covers; 0 is refused over OSC) | 1 | `/screens/cover 1` | no |

## /notify

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/notify` | Something happened: your automations and the notice banners hear it | the text of the notice | `/notify "Dinner is ready"` | no |
| `/notify/<topic>` | The same, with a topic a rule can look for | the text of the notice, or nothing | `/notify/doorbell "Front gate"` | no |

## /companion

| Address | What it does | Value | Example | In cues |
|---|---|---|---|---|
| `/companion/enabled` | AI Companion on or off | 0 or 1 | `/companion/enabled 1` | no |
| `/companion/x` | Where it should stand, across the wall | 0 to 1 | `/companion/x 0.6` | no |
| `/companion/y` | Where it should stand, down the wall | 0 to 1 | `/companion/y 0.4` | no |
| `/companion/surface` | The surface it should stand on | a surface's id | `/companion/surface wall` | no |
| `/companion/say` | Show a speech bubble, and say it when speech is on | text | `/companion/say "Hello"` | no |
| `/companion/mood` | How it feels: happy, thinking, listening and more | a mood's name | `/companion/mood happy` | no |

## What lumap sends back

Type `host:port` into **Send changes to (address:port)** on the OSC card and press **Send changes back**. Every change, from the screen, a cue, MIDI or the phone remote, then goes out as the same address and value, so the faders on your controller follow the app.

A message lumap refuses is answered there too, on `/lumap/error`: a sentence that says why (the address is not one lumap knows, the value is the wrong kind, it cannot be done now), then how many messages lumap has refused since it started. It answers at most once a second in all, with the newest. The same sentence shows on the status line, after what stands there. A game message (`/game/enabled` and the sounds) is answered on `/lumap/refused` instead. Sending a value that is set already is not refused.

## What runs first

`/show/blackout` runs before anything else that is waiting, in the frame it arrives, and is never thrown away; of several in one frame the last sent counts, so on, then off, ends lit. GO, Back, stop, pause, resume and seek run in the frame they arrive too (64 at most), in the order they were sent; of a run of seeks only the newest. Of everything else lumap runs 64 messages a frame, in the order they came, and keeps 4,096 waiting; past that the oldest are let go.

## What lumap sends to a game

While Game Mode is on, lumap sends what the camera sees, the players and the phone game pad to the game, on port 9001 unless Game Mode names another.

| Address | What it says | Values | Example |
|---|---|---|---|
| `/lumap/zone/<id>` | Movement or presence in a camera zone | 0 to 1 | `/lumap/zone/door 0.8` |
| `/lumap/stage/point/0` | A light the camera sees, where it is on the stage, as in `stage.json` | across and down the stage, strength, each 0 to 1, and 1 while it is seen (0 once when it is gone) | `/lumap/stage/point/0 0.42 0.61 0.9 1` |
| `/lumap/stage/hand/<n>` | Tracked hand n (0 to 11), where it is on the stage, as in stage.json | x, y (0 to 1), pinch (0 or 1), seen (1 while seen, 0 once when gone), depth z_m (0 if 2D), confidence (0 to 1) | `/lumap/stage/hand/0 0.42 0.61 0 1 0.0 0.95` |
| `/lumap/stage/touch/<id>` | Somebody staying in a camera zone, sent as a touch at the middle of the stage (x and y are 0.5) | x, y (0 to 1), depth_m_or_strength, touching (1 while touching, 0 once when released) | `/lumap/stage/touch/door 0.50 0.50 0.8 1` |
| `/lumap/stage/viewer/0` | Planned, not sent yet: a viewer's eye position and head aim from a depth sensor | x, y, z, yaw, pitch (radians), seen (1 while tracked, 0 once when lost) | `/lumap/stage/viewer/0 0.0 1.4 2.2 0.05 -0.10 1` |
| `/lumap/stage/pointer/<n>` | Gyro controller pointer n (0 to 7) on the stage with trigger state and player lightbar colour | x, y (0 to 1), aiming (1 or 0), trigger (1 or 0), r, g, b (0 to 1) | `/lumap/stage/pointer/0 0.50 0.45 1 1 0.91 0.44 0.17` |
| `/lumap/stage/audio/beat` | The beat of the song that plays, when lumap has listened to that song | 1 on the beat, down to 0 in a quarter of a second | `/lumap/stage/audio/beat 0.8` |
| `/lumap/stage/audio/energy` | How loud the show's songs or the ambient sound are now | 0 to 1 | `/lumap/stage/audio/energy 0.6` |
| `/lumap/stage/audio/bands` | How loud the low, middle and high notes are now | low, middle, high, each 0 to 1 | `/lumap/stage/audio/bands 0.8 0.5 0.3` |
| `/lumap/player/<seat>/here` | A controller took that player's seat, or left it | 1 or 0 | `/lumap/player/2/here 1` |
| `/lumap/player/<seat>/colour` | That player's colour | red, green, blue, each 0 to 1 | `/lumap/player/1/colour 0.91 0.44 0.17` |
| `/lumap/player/<seat>/move` | Their left stick, when it changes | across and up, each -1 to 1 | `/lumap/player/2/move 0.5 -1` |
| `/lumap/player/<seat>/press` | Their Cross (A) | 1 or 0 | `/lumap/player/2/press 1` |
| `/lumap/hello` | Once a second; answer with `/game/hello` on lumap's own port | 1 | `/lumap/hello 1` |
| `/lumap/point/0` | The brightest moving spot the camera sees, such as a torch | across and down the camera's picture, and strength, each 0 to 1 | `/lumap/point/0 0.42 0.61 0.9` |
| `/lumap/hand/<n>` | Tracked hand n (0 to 11) in the camera's picture; first 3 numbers match /lumap/hand/0 | x, y (0 to 1), pinch (0 or 1), seen (0 or 1), depth z_m (0 if 2D), confidence (0 to 1) | `/lumap/hand/0 0.42 0.61 1 1 0.0 0.95` |
| `/lumap/stage/body/<id>/joint/<idx>` | Planned, not sent yet: a skeleton joint from a depth sensor such as a Kinect | x, y, z_m, confidence (0 to 1) | `/lumap/stage/body/0/joint/11 0.52 0.44 1.85 1.0` |
| `/lumap/gamepad/steer` | The phone game pad's stick | -1 to 1 | `/lumap/gamepad/steer -0.4` |
| `/lumap/gamepad/pointer` | Where a finger is across the phone game pad | 0 to 1 | `/lumap/gamepad/pointer 0.5` |
| `/lumap/gamepad/launch` | The phone game pad's launch button | 1 | `/lumap/gamepad/launch 1` |
| `/lumap/gamepad/restart` | The phone game pad's restart button | 1 | `/lumap/gamepad/restart 1` |
