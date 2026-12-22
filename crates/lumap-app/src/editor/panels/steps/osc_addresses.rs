//! Every OSC address lumap answers or sends: the app's own list (Perform, Control, *OSC
//! addresses*) and `docs/reference/osc.md`, which a test writes from this table.
//!
//! A value the project holds says nothing about its range here: the page asks the project what
//! it keeps of a very large and a very small number, so the page cannot disagree with the code.

/// One address.
#[derive(Debug, Clone, Copy)]
pub struct Osc {
    /// The address; `<id>` and the like stand for a name.
    pub address: &'static str,
    /// What it does.
    pub what: &'static str,
    /// What to send, for a command. Empty for a value of the project, whose type and range are
    /// read from the project itself.
    pub takes: &'static str,
    /// One whole message, as `address value`.
    pub example: &'static str,
}

/// A value of the project.
const fn value(address: &'static str, what: &'static str, example: &'static str) -> Osc {
    Osc {
        address,
        what,
        takes: "",
        example,
    }
}

/// A command: something that happens, not a value that is kept.
const fn command(
    address: &'static str,
    what: &'static str,
    takes: &'static str,
    example: &'static str,
) -> Osc {
    Osc {
        address,
        what,
        takes,
        example,
    }
}

/// What a button sends.
const PRESS: &str = "nothing, or 1; 0 is ignored";

/// What lumap answers on its OSC port, grouped by the first part of the address.
///
/// `osc_addresses_tests.rs` reads the code that answers and fails when an address it names is not
/// here.
pub const OSC_ADDRESSES: &[Osc] = &[
    command(
        "/cue/go",
        "GO the next cue",
        "nothing, or 1; 0 is ignored",
        "/cue/go",
    ),
    command(
        "/cue/<id>/go",
        "GO one cue",
        "nothing, or 1; 0 is ignored",
        "/cue/opening/go",
    ),
    command(
        "/cue/back",
        "Back to the cue before",
        "nothing, or 1; 0 is ignored",
        "/cue/back",
    ),
    command(
        "/cue/stop",
        "Stop the fade, the list and the music",
        "nothing",
        "/cue/stop",
    ),
    command(
        "/cue/pause",
        "Hold the show: fade, next cue, music",
        PRESS,
        "/cue/pause 1",
    ),
    command(
        "/cue/resume",
        "Let a paused show run on",
        PRESS,
        "/cue/resume 1",
    ),
    command(
        "/cue/seek",
        "Move the show and its music to this time",
        "seconds",
        "/cue/seek 90",
    ),
    value(
        "/show/blackout",
        "Every projector black",
        "/show/blackout 1",
    ),
    value(
        "/show/master",
        "Brightness of the whole show",
        "/show/master 0.8",
    ),
    value(
        "/show/go_guard",
        "Seconds a doubled GO is ignored",
        "/show/go_guard 0.5",
    ),
    command(
        "/show/moment",
        "Every room effect on the wall does its big moment now",
        PRESS,
        "/show/moment 1",
    ),
    value("/music/volume", "How loud the songs are", "/music/volume 0.7"),
    value(
        "/music/outside",
        "Move the music looks with music other apps play",
        "/music/outside 1",
    ),
    command(
        "/record/start",
        "Refused: only a person can start a recording, on this computer or on the phone remote",
        PRESS,
        "/record/start 1",
    ),
    command("/record/stop", "Stop recording", PRESS, "/record/stop 1"),
    command(
        "/record/toggle",
        "Refused too: it could start a recording. Send /record/stop to stop one",
        PRESS,
        "/record/toggle 1",
    ),
    command(
        "/record/active",
        "0 stops the recording; 1 is refused. Sent back when a recording starts or ends",
        "0",
        "/record/active 0",
    ),
    command(
        "/ambient/on",
        "Show the ambient scene or send it away",
        "0 or 1",
        "/ambient/on 1",
    ),
    command(
        "/ambient/toggle",
        "Show it if it is away, send it away if it shows",
        PRESS,
        "/ambient/toggle 1",
    ),
    command(
        "/ambient/hold",
        "Hold it off",
        "0 or 1",
        "/ambient/hold 1",
    ),
    command(
        "/ambient/override",
        "Take the room over from its own rules, or hand it back",
        "0 or 1",
        "/ambient/override 1",
    ),
    command(
        "/ambient/resume",
        "Hand the room back to its own rules",
        PRESS,
        "/ambient/resume 1",
    ),
    command(
        "/ambient/night",
        "Toggle Evening wind-down warm-amber filter and brightness ceiling",
        "0 or 1",
        "/ambient/night 1",
    ),
    command(
        "/ambient/quiet",
        "0 lifts the quiet hours for tonight, 1 keeps them again",
        "0 or 1",
        "/ambient/quiet 0",
    ),
    command(
        "/ambient/friends",
        "1 says friends are here: only names of apps on the wall; only a person at the computer \
         or on the phone turns it off",
        "1",
        "/ambient/friends 1",
    ),
    command(
        "/ambient/follower/pin",
        "Pin all follower screens onto their current wall, or unpin to resume following",
        "0 or 1",
        "/ambient/follower/pin 1",
    ),
    command(
        "/ambient/follower/<id>/pin",
        "Pin one follower screen onto its current wall, or unpin it",
        "0 or 1; nothing toggles",
        "/ambient/follower/reading/pin 1",
    ),
    command(
        "/ambient/follower/zone",
        "Switch the follower screens to a zone's layout, or leave it",
        "a zone's name; empty or 0 leaves",
        "/ambient/follower/zone \"desk\"",
    ),
    command(
        "/ambient/focus",
        "Focus / Do Not Disturb on or off",
        "0 or 1; nothing toggles",
        "/ambient/focus 1",
    ),
    command(
        "/ambient/path_light",
        "Start the night Path Light glow; 0 ends it",
        "1 or 0",
        "/ambient/path_light 1",
    ),
    command(
        "/ambient/last_light/wake",
        "When Last Light is all the way up in the morning; anything but a number turns it off",
        "minutes after midnight, 0 to 1439",
        "/ambient/last_light/wake 420",
    ),
    value(
        "/ambient/last_light/bedtime",
        "When Last Light is dark, in minutes after midnight; turns Real sunset off",
        "/ambient/last_light/bedtime 1380",
    ),
    value(
        "/ambient/last_light/real_sunset",
        "Last Light starts to go down when the sun sets outside",
        "/ambient/last_light/real_sunset 1",
    ),
    value(
        "/ambient/last_light/takes",
        "How many minutes Last Light takes to go down, and to come up",
        "/ambient/last_light/takes 30",
    ),
    value(
        "/ambient/last_light/glow",
        "How bright its night glow is, in percent",
        "/ambient/last_light/glow 12",
    ),
    command(
        "/ambient/grab",
        "Enable or disable room grab-and-snap movement",
        "0 or 1",
        "/ambient/grab 1",
    ),
    command(
        "/ambient/active",
        "Only sent back: 1 while the scene is on the wall",
        "not answered",
        "/ambient/active 1",
    ),
    value(
        "/ambient/enabled",
        "Comes on between shows by itself",
        "/ambient/enabled 1",
    ),
    value("/ambient/level", "Its brightness", "/ambient/level 0.6"),
    value("/ambient/sound", "Its sounds heard", "/ambient/sound 0"),
    value(
        "/ambient/sound_level",
        "How loud its sounds are",
        "/ambient/sound_level 0.4",
    ),
    value(
        "/ambient/style_pack",
        "The style its pieces share, by name, or none",
        "/ambient/style_pack none",
    ),
    value(
        "/ambient/piece/<id>/opacity",
        "How solid one piece is",
        "/ambient/piece/moon/opacity 0.5",
    ),
    value(
        "/ambient/piece/<id>/visible",
        "One piece shown or hidden",
        "/ambient/piece/moon/visible 1",
    ),
    value(
        "/ambient/piece/<id>/backdrop",
        "One piece drawn behind the others",
        "/ambient/piece/moon/backdrop 1",
    ),
    command(
        "/ambient/piece/<id>/blend",
        "How one piece mixes with what is under it",
        "normal, add, multiply or screen",
        "/ambient/piece/moon/blend add",
    ),
    command(
        "/ambient/piece/<id>/style_pack",
        "The style of one piece; none follows the room's",
        "a style's name, or none",
        "/ambient/piece/moon/style_pack none",
    ),
    command(
        "/ambient/piece/<id>/layer/<layer>/opacity",
        "How solid one layer of a piece is",
        "0 to 1",
        "/ambient/piece/moon/layer/glow/opacity 0.5",
    ),
    command(
        "/ambient/piece/<id>/layer/<layer>/visible",
        "One layer of a piece shown or hidden",
        "0 or 1",
        "/ambient/piece/moon/layer/glow/visible 1",
    ),
    command(
        "/ambient/piece/<id>/layer/<layer>/blend",
        "How one layer mixes with what is under it",
        "normal, add, multiply or screen",
        "/ambient/piece/moon/layer/glow/blend screen",
    ),
    value(
        "/ambient/presence/enabled",
        "The room notices whether somebody is there",
        "/ambient/presence/enabled 1",
    ),
    value(
        "/ambient/presence/rest_after_secs",
        "Seconds without anybody before the room rests",
        "/ambient/presence/rest_after_secs 300",
    ),
    value(
        "/ambient/presence/dark_after_secs",
        "Seconds without anybody before the room goes dark",
        "/ambient/presence/dark_after_secs 1800",
    ),
    value(
        "/ambient/presence/rest_level",
        "How bright the resting room is",
        "/ambient/presence/rest_level 0.3",
    ),
    value(
        "/ambient/part_cross_minutes",
        "Minutes one part of the day takes to fade into the next",
        "/ambient/part_cross_minutes 5",
    ),
    value(
        "/ambient/check_position",
        "lumap may flash the wall white, then black, to see that the projector has not moved",
        "/ambient/check_position 0",
    ),
    value(
        "/surface/<id>/opacity",
        "How solid a surface is",
        "/surface/wall/opacity 0.5",
    ),
    value(
        "/surface/<id>/level",
        "How bright a surface is",
        "/surface/wall/level 0.8",
    ),
    value(
        "/surface/<id>/visible",
        "A surface shown or hidden",
        "/surface/wall/visible 0",
    ),
    value(
        "/surface/<id>/z",
        "Its place in the stack; higher is in front",
        "/surface/wall/z 2",
    ),
    value(
        "/surface/<id>/corner/<n>/x",
        "A corner across the picture; corners are 0 to 3, clockwise from top left",
        "/surface/wall/corner/0/x 0.1",
    ),
    value(
        "/surface/<id>/corner/<n>/y",
        "The same corner, down the picture",
        "/surface/wall/corner/0/y 0.1",
    ),
    value(
        "/surface/<id>/crop/x",
        "Left edge of the part of the content shown",
        "/surface/wall/crop/x 0.25",
    ),
    value(
        "/surface/<id>/crop/y",
        "Top edge of that part",
        "/surface/wall/crop/y 0.25",
    ),
    value(
        "/surface/<id>/crop/w",
        "Width of that part",
        "/surface/wall/crop/w 0.5",
    ),
    value(
        "/surface/<id>/crop/h",
        "Height of that part",
        "/surface/wall/crop/h 0.5",
    ),
    value(
        "/surface/<id>/fit",
        "The picture's shape: 0 is Stretch, 1 is Fill, 2 is Whole picture, and between them it is part way",
        "/surface/wall/fit 1",
    ),
    value(
        "/surface/<id>/focus/x",
        "The point Fill keeps in view, across the picture",
        "/surface/wall/focus/x 0.5",
    ),
    value(
        "/surface/<id>/focus/y",
        "The same point, down the picture",
        "/surface/wall/focus/y 0.42",
    ),
    value(
        "/output/<id>/enabled",
        "A projector on or off in the show",
        "/output/left/enabled 1",
    ),
    value(
        "/output/<id>/brightness",
        "A projector's brightness",
        "/output/left/brightness 1.1",
    ),
    value(
        "/output/<id>/contrast",
        "Its contrast",
        "/output/left/contrast 1",
    ),
    value("/output/<id>/gamma", "Its gamma", "/output/left/gamma 1"),
    value(
        "/output/<id>/sharpen",
        "Its sharpening",
        "/output/left/sharpen 0.3",
    ),
    value(
        "/output/<id>/gain/r",
        "How much red it shows",
        "/output/left/gain/r 0.95",
    ),
    value(
        "/output/<id>/gain/g",
        "How much green it shows",
        "/output/left/gain/g 1",
    ),
    value(
        "/output/<id>/gain/b",
        "How much blue it shows",
        "/output/left/gain/b 1.05",
    ),
    value(
        "/output/<id>/linear_light",
        "Layers add up the way light does, on or off",
        "/output/left/linear_light 1",
    ),
    value(
        "/output/<id>/blend/<edge>/width",
        "How much of the picture one edge fades over: left, right, top or bottom",
        "/output/left/blend/right/width 0.2",
    ),
    value(
        "/output/<id>/blend/gamma",
        "The blend gamma, to even out a seam",
        "/output/left/blend/gamma 2.2",
    ),
    value(
        "/source/<id>/play",
        "A film plays or is held",
        "/source/clip/play 1",
    ),
    value(
        "/source/<id>/loop",
        "A film starts again at its end",
        "/source/clip/loop 1",
    ),
    value(
        "/source/<id>/speed",
        "How fast it plays; 1 is as filmed",
        "/source/clip/speed 0.5",
    ),
    command(
        "/source/<id>/restart",
        "A film from its start; a look with a beginning starts again",
        "nothing, or any value",
        "/source/clip/restart",
    ),
    command(
        "/source/<id>/moment",
        "A room effect does its big moment now",
        PRESS,
        "/source/arcs/moment 1",
    ),
    value(
        "/source/<id>/audio_reactive",
        "A look moves with the music",
        "/source/look/audio_reactive 1",
    ),
    value(
        "/source/<id>/beats_per_cycle",
        "A look with a pulse keeps the song's beat: beats to a round; 0 runs at its own speed",
        "/source/look/beats_per_cycle 4",
    ),
    value(
        "/source/<id>/dial",
        "A look with a dial of its own sets it, such as how many stars the night sky has",
        "/source/sky/dial 0.75",
    ),
    command(
        "/source/<id>/color/<r|g|b|a>",
        "One part of the colour of a plain colour or of a look: red, green, blue or how solid",
        "0 to 1",
        "/source/sky/color/r 0.8",
    ),
    command(
        "/source/<id>/text",
        "The words a room effect writes",
        "text",
        "/source/room/text \"Hello\"",
    ),
    command(
        "/source/<id>/size",
        "How wide the brush is on a wall people paint on",
        "2 to 80",
        "/source/mural/size 24",
    ),
    command(
        "/source/<id>/fade_seconds",
        "Seconds until paint fades from a wall people paint on; 0 keeps it",
        "0 to 30",
        "/source/mural/fade_seconds 10",
    ),
    command(
        "/source/<id>/passes",
        "How many times the notification banner shows each one",
        "1 to 10",
        "/source/banner/passes 2",
    ),
    command(
        "/source/<id>/wide",
        "How wide the notification banner's letters run",
        "1 to 32",
        "/source/banner/wide 8",
    ),
    command(
        "/source/<id>/style",
        "How the notification banner draws: rich or plain",
        "rich or plain",
        "/source/banner/style plain",
    ),
    command(
        "/source/<id>/images",
        "The notification banner shows the picture that came with one",
        "0 or 1",
        "/source/banner/images 1",
    ),
    command(
        "/source/<id>/image_peak",
        "How bright that picture gets",
        "0 to 1",
        "/source/banner/image_peak 0.8",
    ),
    command(
        "/source/<id>/picture_scale",
        "How much of the banner's height that picture takes",
        "0.4 to 1",
        "/source/banner/picture_scale 0.7",
    ),
    command(
        "/source/<id>/frame",
        "A frame around that picture",
        "0 or 1",
        "/source/banner/frame 1",
    ),
    command(
        "/source/<id>/frame_harmony",
        "How the frame's colour is found from the picture's",
        "auto, analogous, complementary or split",
        "/source/banner/frame_harmony auto",
    ),
    command(
        "/source/<id>/text_follows_frame",
        "The banner's words take the frame's colour",
        "0 or 1",
        "/source/banner/text_follows_frame 1",
    ),
    command(
        "/source/<id>/peak",
        "How bright the notification glow gets",
        "0 to 1",
        "/source/glow/peak 0.6",
    ),
    command(
        "/paint/<id>/clear",
        "Wipe a wall people paint on",
        "nothing",
        "/paint/mural/clear",
    ),
    value("/game/enabled", "Game Mode on", "/game/enabled 1"),
    value(
        "/game/difficulty",
        "How hard Room Breaker is: chill, normal or arcade",
        "/game/difficulty chill",
    ),
    value(
        "/game/deadzone",
        "Stick deadzone, in percent",
        "/game/deadzone 15",
    ),
    value(
        "/game/vibration",
        "Controllers may vibrate",
        "/game/vibration 1",
    ),
    value(
        "/game/vibration_percent",
        "How strongly they vibrate",
        "/game/vibration_percent 70",
    ),
    value(
        "/game/tilt",
        "Tilting the controller steers the game",
        "/game/tilt 1",
    ),
    value(
        "/game/stream_vision",
        "Send what the camera sees to the game",
        "/game/stream_vision 1",
    ),
    value(
        "/game/fallback_to_ambient",
        "Show the ambient scene when the game's picture is not there",
        "/game/fallback_to_ambient 1",
    ),
    value(
        "/game/keep_game_focus",
        "A click on a projector window never takes the keyboard from the game",
        "/game/keep_game_focus 1",
    ),
    value(
        "/game/spout_sender",
        "The name of the Spout sender the game's picture comes from",
        "/game/spout_sender MyGame",
    ),
    command(
        "/game/osc_port",
        "The port lumap sends what the camera sees to",
        "1 to 65535; anything else is refused",
        "/game/osc_port 9001",
    ),
    command(
        "/game/rumble",
        "Vibrate the player's controller",
        "0 to 1, a preset (tap, brick, portal, door, heavy, heartbeat, max, stop), clip:<name>, or left,right,ms,hz",
        "/game/rumble heartbeat",
    ),
    command(
        "/game/hello",
        "A game's answer to `/lumap/hello`: it hears lumap",
        "1",
        "/game/hello 1",
    ),
    command(
        "/game/sound/place",
        "Play a game sound from a place in the room on the room's speakers",
        "text: sound, x, y (0 to 1) and gain",
        "/game/sound/place \"brick 0.2 0.5 1\"",
    ),
    command(
        "/game/lightbar",
        "The controller's light while a game runs; release hands it back",
        "a colour name, #RRGGBB, r,g,b, r,g,b,on,off, or release",
        "/game/lightbar #E86F2C",
    ),
    value(
        "/game/lamp/<number>/rgb",
        "One lamp's own colour: #RRGGBB, r,g,b or a name; room follows the room again",
        "/game/lamp/2/rgb #FF8428",
    ),
    value(
        "/game/lamp/<number>/follow",
        "That lamp glows with the room's colour",
        "/game/lamp/2/follow 1",
    ),
    value(
        "/game/lamp/<number>/brightness",
        "That lamp's brightness, of the room's",
        "/game/lamp/2/brightness 0.5",
    ),
    value(
        "/game/lamp/<number>/rumble",
        "That lamp may buzz when an arc strikes it",
        "/game/lamp/2/rumble 0",
    ),
    value("/lightbar/r", "Room lamp red", "/lightbar/r 1"),
    value("/lightbar/g", "Room lamp green", "/lightbar/g 0.5"),
    value("/lightbar/b", "Room lamp blue", "/lightbar/b 0.2"),
    value(
        "/lightbar/rgb",
        "Room lamp colour in one message: #RRGGBB, r,g,b or a name",
        "/lightbar/rgb #FF8428",
    ),
    value(
        "/lightbar/brightness",
        "Room lamp brightness",
        "/lightbar/brightness 0.6",
    ),
    value(
        "/lightbar/mode",
        "What drives it: show, ambient, manual or off",
        "/lightbar/mode ambient",
    ),
    value(
        "/lightbar/effect",
        "How it moves: solid, breathe, candle or pulse",
        "/lightbar/effect candle",
    ),
    value(
        "/lightbar/breath_rumble",
        "The controller swells faintly with each breath of the lamp",
        "/lightbar/breath_rumble 1",
    ),
    value(
        "/lightbar/tile_alert",
        "The lamp flashes once when a status tile needs eyes",
        "/lightbar/tile_alert 1",
    ),
    command(
        "/tool_stage/button",
        "Take the Set up tool off the wall",
        "back",
        "/tool_stage/button back",
    ),
    command(
        "/screens/cover",
        "Cover every shared screen on the wall with black. OSC can cover, never uncover: that is done on the computer or the full remote",
        "1 or cover; 0 is refused",
        "/screens/cover 1",
    ),
    command(
        "/lumap/stage/audio/sfx_at",
        "Play a game sound from a point on a surface; lumap answers the game with `/lumap/stage/audio/mix`",
        "text: sound, surface, u, v (0 to 1), then volume and pitch if you like",
        "/lumap/stage/audio/sfx_at \"brick wall 0.5 0.5\"",
    ),
    command(
        "/lumap/stage/audio/emitter_pos",
        "Say where a sound of the game is in the room; lumap answers the game with its mix",
        "text: id, x, y, z, then radius if you like",
        "/lumap/stage/audio/emitter_pos \"engine 1.0 0.5 2.0\"",
    ),
    command(
        "/notify",
        "Something happened: your automations and the notice banners hear it",
        "the text of the notice",
        "/notify \"Dinner is ready\"",
    ),
    command(
        "/notify/<topic>",
        "The same, with a topic a rule can look for",
        "the text of the notice, or nothing",
        "/notify/doorbell \"Front gate\"",
    ),
    command(
        "/companion/enabled",
        "AI Companion on or off",
        "0 or 1",
        "/companion/enabled 1",
    ),
    command(
        "/companion/x",
        "Where it should stand, across the wall",
        "0 to 1",
        "/companion/x 0.6",
    ),
    command(
        "/companion/y",
        "Where it should stand, down the wall",
        "0 to 1",
        "/companion/y 0.4",
    ),
    command(
        "/companion/surface",
        "The surface it should stand on",
        "a surface's id",
        "/companion/surface wall",
    ),
    command(
        "/companion/say",
        "Show a speech bubble, and say it when speech is on",
        "text",
        "/companion/say \"Hello\"",
    ),
    command(
        "/companion/mood",
        "How it feels: happy, thinking, listening and more",
        "a mood's name",
        "/companion/mood happy",
    ),
];

/// What lumap sends to a game (Vision OSC), on the port Game Mode names, 9001 at first.
pub const VISION_OSC: &[Osc] = &[
    command(
        "/lumap/zone/<id>",
        "Movement or presence in a camera zone",
        "0 to 1",
        "/lumap/zone/door 0.8",
    ),
    command(
        "/lumap/stage/point/0",
        "A light the camera sees, where it is on the stage, as in `stage.json`",
        "across and down the stage, strength, each 0 to 1, and 1 while it is seen (0 once when it is gone)",
        "/lumap/stage/point/0 0.42 0.61 0.9 1",
    ),
    command(
        "/lumap/stage/hand/<n>",
        "Tracked hand n (0 to 11), where it is on the stage, as in stage.json",
        "x, y (0 to 1), pinch (0 or 1), seen (1 while seen, 0 once when gone), depth z_m (0 if 2D), confidence (0 to 1)",
        "/lumap/stage/hand/0 0.42 0.61 0 1 0.0 0.95",
    ),
    command(
        "/lumap/stage/touch/<id>",
        "Somebody staying in a camera zone, sent as a touch at the middle of the stage (x and y are 0.5)",
        "x, y (0 to 1), depth_m_or_strength, touching (1 while touching, 0 once when released)",
        "/lumap/stage/touch/door 0.50 0.50 0.8 1",
    ),
    command(
        "/lumap/stage/viewer/0",
        "Planned, not sent yet: a viewer's eye position and head aim from a depth sensor",
        "x, y, z, yaw, pitch (radians), seen (1 while tracked, 0 once when lost)",
        "/lumap/stage/viewer/0 0.0 1.4 2.2 0.05 -0.10 1",
    ),
    command(
        "/lumap/stage/pointer/<n>",
        "Gyro controller pointer n (0 to 7) on the stage with trigger state and player lightbar colour",
        "x, y (0 to 1), aiming (1 or 0), trigger (1 or 0), r, g, b (0 to 1)",
        "/lumap/stage/pointer/0 0.50 0.45 1 1 0.91 0.44 0.17",
    ),
    command(
        "/lumap/stage/audio/beat",
        "The beat of the song that plays, when lumap has listened to that song",
        "1 on the beat, down to 0 in a quarter of a second",
        "/lumap/stage/audio/beat 0.8",
    ),
    command(
        "/lumap/stage/audio/energy",
        "How loud the show's songs or the ambient sound are now",
        "0 to 1",
        "/lumap/stage/audio/energy 0.6",
    ),
    command(
        "/lumap/stage/audio/bands",
        "How loud the low, middle and high notes are now",
        "low, middle, high, each 0 to 1",
        "/lumap/stage/audio/bands 0.8 0.5 0.3",
    ),
    command(
        "/lumap/player/<seat>/here",
        "A controller took that player's seat, or left it",
        "1 or 0",
        "/lumap/player/2/here 1",
    ),
    command(
        "/lumap/player/<seat>/colour",
        "That player's colour",
        "red, green, blue, each 0 to 1",
        "/lumap/player/1/colour 0.91 0.44 0.17",
    ),
    command(
        "/lumap/player/<seat>/move",
        "Their left stick, when it changes",
        "across and up, each -1 to 1",
        "/lumap/player/2/move 0.5 -1",
    ),
    command(
        "/lumap/player/<seat>/press",
        "Their Cross (A)",
        "1 or 0",
        "/lumap/player/2/press 1",
    ),
    command(
        "/lumap/hello",
        "Once a second; answer with `/game/hello` on lumap's own port",
        "1",
        "/lumap/hello 1",
    ),
    command(
        "/lumap/point/0",
        "The brightest moving spot the camera sees, such as a torch",
        "across and down the camera's picture, and strength, each 0 to 1",
        "/lumap/point/0 0.42 0.61 0.9",
    ),
    command(
        "/lumap/hand/<n>",
        "Tracked hand n (0 to 11) in the camera's picture; first 3 numbers match /lumap/hand/0",
        "x, y (0 to 1), pinch (0 or 1), seen (0 or 1), depth z_m (0 if 2D), confidence (0 to 1)",
        "/lumap/hand/0 0.42 0.61 1 1 0.0 0.95",
    ),
    command(
        "/lumap/stage/body/<id>/joint/<idx>",
        "Planned, not sent yet: a skeleton joint from a depth sensor such as a Kinect",
        "x, y, z_m, confidence (0 to 1)",
        "/lumap/stage/body/0/joint/11 0.52 0.44 1.85 1.0",
    ),
    command(
        "/lumap/gamepad/steer",
        "The phone game pad's stick",
        "-1 to 1",
        "/lumap/gamepad/steer -0.4",
    ),
    command(
        "/lumap/gamepad/pointer",
        "Where a finger is across the phone game pad",
        "0 to 1",
        "/lumap/gamepad/pointer 0.5",
    ),
    command(
        "/lumap/gamepad/launch",
        "The phone game pad's launch button",
        "1",
        "/lumap/gamepad/launch 1",
    ),
    command(
        "/lumap/gamepad/restart",
        "The phone game pad's restart button",
        "1",
        "/lumap/gamepad/restart 1",
    ),
];

#[cfg(test)]
#[allow(clippy::expect_used)]
#[path = "osc_addresses_tests.rs"]
mod tests;
