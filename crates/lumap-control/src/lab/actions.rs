use super::{told, Hold, Keep, Pace, Pattern};
use lumap_core::command::Command;
use serde::{Deserialize, Serialize};

/// One step of `POST /lab/act`, mirroring an editor command. On the wire it is an object named
/// by `do` in snake case, for example `{"do": "step", "step": 2}`; unknown fields are refused.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    /// Open a show file.
    Open {
        /// Path of the show file.
        path: String,
    },
    /// Open the demo show.
    Demo,
    /// Start a new, empty show.
    New {
        /// `"outputs"` keeps the projectors (and their open windows, their scans and the
        /// camera) so a new show can be made on a rig already set up.
        #[serde(default)]
        keep: Option<Keep>,
    },
    /// Save the show.
    Save {
        /// Where to save; the show's own file when `None`.
        path: Option<String>,
    },
    /// Go to a step: 1 Setup, 2 Map, 3 Content, 4 Show.
    Step {
        /// The step, 1 to 4.
        step: u8,
    },
    /// Select something, or clear the selection.
    Select {
        /// `projector`, `surface`, `source`, `cue` or `none`.
        what: String,
        /// Its id.
        id: Option<String>,
    },
    /// Add a surface to a projector, optionally named and placed at `corners`.
    AddSurface {
        /// Projector id.
        projector: String,
        /// Starting name for the surface (`surface` when `None`).
        #[serde(default)]
        name: Option<String>,
        /// Optional four quad corners `[x, y]` (top-left, top-right, bottom-right, bottom-left)
        /// in normalised output coordinates (0..1).
        #[serde(default)]
        corners: Option<[[f64; 2]; 4]>,
    },
    /// Rename a surface (keeps ambient pieces, cues, and selection attached).
    RenameSurface {
        /// Existing surface id.
        surface: String,
        /// New surface id (letters, digits, `-`, `_`).
        name: String,
    },
    /// Add the biggest straight screen a projector's scan allows: a surface that looks upright
    /// and rectangular from where the camera stood.
    StraightScreen {
        /// Projector id.
        projector: String,
        /// Keep to wall with nothing standing in front of it (default: the whole picture).
        #[serde(default)]
        clear: bool,
    },
    /// Make a surface on every place the scans found and the show has no surface on yet, all in
    /// one undo step ("Use these" on a finished scan). Places too shallow or too thin to map, or
    /// switched off, are left out and counted.
    MapRoom {
        /// Projector id; every projector with a scan when absent.
        #[serde(default)]
        projector: Option<String>,
        /// Names of places to leave out as well (`name` in `GET /lab/found/<projector>`).
        #[serde(default)]
        leave_out: Vec<String>,
    },
    /// Add a surface for an outline of any shape: a surface over its bounding box, showing
    /// only inside the outline.
    OutlineSurface {
        /// Projector id.
        projector: String,
        /// The outline's corners in order, in normalised output coordinates (0..1, origin
        /// top-left); three at least.
        points: Vec<[f64; 2]>,
        /// What to call the surface (`outline` when `None`).
        #[serde(default)]
        name: Option<String>,
        /// How far, in projector pixels, sides that run along a step back in the room are
        /// pulled in (4 when `None`; 0 keeps the outline as given).
        #[serde(default)]
        guard: Option<f64>,
    },
    /// Set every surface's level from the scans: pale surfaces, which send back far more of
    /// the projector's light than dark ones beside them, are brought down. One undo step.
    BalanceLevels,
    /// Shift every scan by a camera move, so the scans fit where the camera stands now (as
    /// `GET /lab/camera/drift` measured it): nothing is projected.
    FollowCamera {
        /// Across, in camera pixels: what was at x in the scan's photo is at x + dx now.
        dx: f64,
        /// Down, in camera pixels.
        dy: f64,
    },
    /// Square a four-corner surface to the face it lies on: its corners moved so its picture
    /// is a rectangle there as the camera sees it, from the projector's scan. One undo step.
    SquareSurface {
        /// Surface id.
        surface: String,
        /// Put a checkerboard on it too, in the same step.
        #[serde(default)]
        checker: bool,
    },
    /// Light an edge of the room a scan found (`GET /lab/scan/<id>/features.json` lists them),
    /// or take its light off; the same as its switch in the library. One undo step.
    RoomEdge {
        /// Its name as the list has it, or its id; every edge the scans vouch for when left out.
        #[serde(default)]
        edge: Option<String>,
        /// The projector whose scan found it, when more than one has an edge of that name.
        #[serde(default)]
        projector: Option<String>,
        /// On or off.
        on: bool,
        /// How a lit one looks: `warm`, `white`, `line` or `colours`.
        #[serde(default)]
        look: Option<String>,
    },
    /// Put a moment of a film on the wall: its playhead to `seconds`.
    /// Pause it first (`/source/<id>/play` false) to hold that frame.
    Seek {
        /// Source id.
        source: String,
        /// Where, in seconds from the start of the file.
        seconds: f64,
    },
    /// The alignment check: each surface's outline is projected as thin lines and photographed,
    /// and every side measured against the real edge it was mapped to. Answers per-side offsets
    /// in camera pixels (`+` = the line landed outside the object), or why a side was not
    /// measured. Takes the projectors for a few seconds per projector.
    AlignCheck {
        /// The surfaces (every visible surface when empty).
        #[serde(default)]
        surfaces: Vec<String>,
        /// Move the surfaces by the corrections measured, as one undo step.
        #[serde(default)]
        apply: bool,
        /// Apply and check again until every side is within the tolerance, three rounds at
        /// most.
        #[serde(default)]
        auto: bool,
        /// Within this many camera pixels a side counts as aligned (1 when not given).
        #[serde(default)]
        tolerance: Option<f64>,
    },
    /// Read one surface, or one box of a projector's picture, again close up: stripes only
    /// there, with settings chosen for what the room scan read there (dimmer for glare, all the
    /// light for dark, finer at edges), merged into the room scan. About a minute. Answers what
    /// was read and merged.
    ScanCloser {
        /// The surface.
        #[serde(default)]
        surface: Option<String>,
        /// Or a box, projector pixels: left, top, right, bottom.
        #[serde(default, rename = "box")]
        area: Option<[u32; 4]>,
        /// The box's projector (the first one with a scan when not given).
        #[serde(default)]
        projector: Option<String>,
    },
    /// Lay one picture across the room: each surface shows the part of its source that falls
    /// where it stands in the camera's view. One undo step.
    AcrossRoom {
        /// The surfaces (every surface on a scanned projector when empty).
        #[serde(default)]
        surfaces: Vec<String>,
        /// Make this the source of every one of them.
        #[serde(default)]
        source: Option<String>,
    },
    /// Lay one picture across a group of surfaces: the smallest box round them, as the camera
    /// sees them, is the whole picture. One undo step.
    SharePicture {
        /// The surfaces.
        surfaces: Vec<String>,
        /// Make this the source of every one of them.
        #[serde(default)]
        source: Option<String>,
    },
    /// Give surfaces a picture of their own again (every surface when empty).
    OwnPicture {
        /// The surfaces.
        #[serde(default)]
        surfaces: Vec<String>,
    },
    /// Put a named pin on a four-corner surface (or move the one of that name). One undo step.
    Pin {
        /// Surface id.
        surface: String,
        /// The pin's name.
        name: String,
        /// Where, in normalised output coordinates.
        at: [f64; 2],
    },
    /// Take a named pin off a surface.
    Unpin {
        /// Surface id.
        surface: String,
        /// The pin's name.
        name: String,
    },
    /// Move a surface's corner pins.
    SetCorners {
        /// Surface id.
        surface: String,
        /// Top-left, top-right, bottom-right, bottom-left, in normalised output coordinates
        /// (0..1, origin top-left) like lumap's quad corners.
        corners: [[f64; 2]; 4],
    },
    /// Apply a look from the library.
    ApplyLook {
        /// Look name.
        look: String,
        /// Surface id; the selected surface when `None`.
        surface: Option<String>,
    },
    /// Set a parameter, the way OSC does.
    Param {
        /// Parameter address, for example `/show/master`.
        address: String,
        /// Number, bool or text.
        value: serde_json::Value,
    },
    /// Store the current look of the show as a cue.
    StoreCue {
        /// Cue name.
        name: String,
        /// Fade time in seconds, not negative.
        fade: f64,
    },
    /// GO a cue.
    Go {
        /// Cue id; the next cue when `None`.
        cue: Option<String>,
    },
    /// Stop the show where it is: the fade, the cues that follow on by themselves and the
    /// music.
    StopShow,
    /// Add songs to the show's music. They are read in the background: `music.songs` in
    /// `/lab/state` grows when that is done.
    AddSongs {
        /// Paths of the audio files, in playing order.
        paths: Vec<String>,
    },
    /// Make the show: looks on every surface and a cue list that runs itself, to the music
    /// when there is some. With music it is listened to first, in the background: `music.making`
    /// in `/lab/state` says what is going on, and is `null` when the show is made.
    MakeShow {
        /// How long, in minutes; as long as the music (ten minutes without any) when `None`.
        minutes: Option<f64>,
    },
    /// Take the made show out again.
    ClearShow,
    /// Show every projector's name on its output (Identify).
    Identify,
    /// Set or clear a projector's calibration overlay.
    Overlay {
        /// Projector id.
        projector: String,
        /// `grid`, `crosshair`, `bars`, `grey_steps` or `blend_check`; `None` clears it.
        overlay: Option<String>,
    },
    /// Show a test pattern full-screen on a projector, over the show.
    ShowPattern {
        /// Projector id.
        projector: String,
        /// What to show.
        pattern: Pattern,
    },
    /// Open a projector's output window on its display (nothing when it is open already).
    OpenWindow {
        /// Projector id.
        projector: String,
    },
    /// Close a projector's output window.
    CloseWindow {
        /// Projector id.
        projector: String,
    },
    /// Go live (show mode).
    GoLive,
    /// Leave show mode.
    LeaveLive,
    /// Undo the last edit.
    Undo,
    /// Redo the last undone edit.
    Redo,
    /// Pause between actions; the waits of one request may add up to 20 s at most.
    Wait {
        /// Milliseconds.
        ms: u64,
    },
    /// Use a camera, keep it open, or both.
    Camera {
        /// Device name, as `GET /lab/camera.json` lists them, or its alias there
        /// (`camera 2`). Leave it out to keep the camera in use.
        #[serde(default)]
        device: Option<String>,
        /// Target camera slot id or role (`main`, `second_view`, `audience_view`, `drawing`,
        /// `film_only`). Omit for the main camera.
        #[serde(default)]
        camera: Option<String>,
        /// Keep the camera open between photos: `true` (30 minutes), a number of seconds, or
        /// `false` to let it close when nothing else uses it. Reopening a phone's camera can
        /// frame the room a little differently, which a scan does not survive.
        #[serde(default)]
        hold: Option<Hold>,
        /// `true` holds the camera off (the phone is taking a call, say): it closes, and
        /// everything that would use it answers at once that it is busy, until `false`.
        #[serde(default)]
        busy: Option<bool>,
    },
    /// Set the camera's picture upright: turned `degrees` clockwise (0, 90, 180 or 270), from
    /// the picture as the camera sends it. The black bars a phone on its side sends are found
    /// and cut off at the same time. Scans taken another way are not used until the projectors
    /// are scanned again.
    CameraRotation {
        /// Clockwise quarter turns, in degrees: 0, 90, 180 or 270.
        degrees: i32,
        /// Flip the picture left to right too; left out keeps the flip as it is.
        #[serde(default)]
        mirror: Option<bool>,
    },
    /// Start or stop recording the show through the camera.
    Recording {
        /// True starts, false stops.
        on: bool,
        /// What to call the recording's file (letters, numbers, spaces and dashes are kept),
        /// in place of the time it started.
        #[serde(default)]
        name: Option<String>,
    },
    /// The ambient scene (what the room shows between shows): its settings, and showing it or
    /// sending it away now. Every field is optional; only those given change. Works while live.
    Ambient {
        /// Switch it on or off in the show: on, it comes by itself whenever the room is quiet.
        #[serde(default)]
        enabled: Option<bool>,
        /// Show it now (true) or send it away (false; it comes back by itself after the wait).
        #[serde(default)]
        on: Option<bool>,
        /// Hold it off until released with false.
        #[serde(default)]
        hold: Option<bool>,
        /// Quiet seconds after a show before it comes back.
        #[serde(default)]
        after: Option<f64>,
        /// Seconds it takes to fade in.
        #[serde(default)]
        fade: Option<f64>,
        /// Its own brightness, 0 to 1.
        #[serde(default)]
        level: Option<f64>,
        /// Hold an hour of the day (0 to 24) on the wall in place of the clock's, to look at
        /// the pieces of that part of the day; `null` follows the clock again, as it does by
        /// itself after ten minutes. Automations and the lamp keep the real time.
        #[serde(default, deserialize_with = "told")]
        hour: Option<Option<f64>>,
        /// Hear its pieces' sounds (true) or mute them (false).
        #[serde(default)]
        sound: Option<bool>,
        /// How loud its sounds are, 0 to 1.
        #[serde(default)]
        sound_level: Option<f64>,
    },
    /// Put one piece of the ambient scene on a surface: a new piece, or in place of the piece
    /// with the same id. Every other piece stays as it is. Give exactly one of `source`, `look`
    /// and `content`. Works while live.
    AmbientPut {
        /// The piece's id (one is made from the surface's name when `None`).
        #[serde(default)]
        id: Option<String>,
        /// The surface it sits on: it borrows that surface's shape, masks and level.
        surface: String,
        /// Show a source the show already has.
        #[serde(default)]
        source: Option<String>,
        /// Show a look from the library, by name.
        #[serde(default)]
        look: Option<String>,
        /// Show something made for this piece, as a show file writes a source:
        /// `{"kind": "clock", "face": "analog"}`.
        #[serde(default)]
        content: Option<lumap_core::project::SourceKind>,
        /// Opacity, 0 to 1 (1, or what the replaced piece had, when `None`).
        #[serde(default)]
        opacity: Option<f64>,
        /// `normal`, `add`, `multiply` or `screen`.
        #[serde(default)]
        blend: Option<lumap_core::project::BlendMode>,
        /// The part of the day it shows in, by name: `always`, `dawn`, `morning`, `midday`,
        /// `afternoon`, `golden`, `dusk`, `evening` or `night` (what the replaced piece had,
        /// or always, when `None`).
        #[serde(default)]
        when: Option<String>,
        /// Or its own hours (0 to 24, both together): the hour it comes,
        #[serde(default)]
        from: Option<f64>,
        /// and the hour it goes, which may be past midnight.
        #[serde(default)]
        until: Option<f64>,
        /// The sound it makes, heard from where it is: `{"path": "birds.ogg", "level": 0.6,
        /// "depth": 0.3, "track": "track.json", "loop_seconds": 48}`; `null` takes it away,
        /// and without it the replaced piece's sound stays.
        #[serde(default, deserialize_with = "told")]
        sound: Option<Option<Box<lumap_core::project::ambient_sound::PieceSound>>>,
    },
    /// Take one piece out of the ambient scene.
    AmbientRemove {
        /// The piece's id.
        id: String,
    },
    /// Take every piece out of the ambient scene.
    AmbientClear,
    /// Show a notification on every notifications banner (and light every notifications
    /// glow), as if the computer had just had it: how a banner is checked on the wall without
    /// waiting for a real one.
    Notice {
        /// The app it is from (`lumap` when `None`).
        #[serde(default)]
        app: Option<String>,
        /// Its first line.
        title: String,
        /// The rest.
        #[serde(default)]
        body: Option<String>,
        /// A picture file (PNG, JPEG or GIF) it carries, as a message's photo would be: read
        /// in the background, so the notice comes once it has been.
        #[serde(default)]
        image: Option<String>,
    },
    /// Make the ambient scene what is on the wall now: one piece for every lit surface.
    AmbientKeepWall,
    /// Add a piece of content to the show without touching what is playing.
    AddSource {
        /// Its id (one is made from its kind when `None`).
        #[serde(default)]
        id: Option<String>,
        /// The content, as a show file writes a source: `{"kind": "video", "path": "a.mp4"}`.
        content: lumap_core::project::SourceKind,
    },
    /// Choose what a surface shows.
    SetContent {
        /// Surface id.
        surface: String,
        /// Source id.
        source: String,
    },
    /// Save the show's current projector calibration, surface geometry and camera scans as a
    /// reusable named room spot (`mappings/<slug>.lumap-map.toml`).
    SaveMapping {
        /// Human name for this projector spot (e.g. `"Desk shelf"`).
        name: String,
        /// Optional placement reminder note.
        #[serde(default)]
        note: String,
        /// Copy projector camera scans into the bundle (defaults to `true`).
        #[serde(default = "default_true_bool")]
        include_scans: bool,
    },
    /// Apply a saved room spot (by name, slug, or file path) onto the current show, keeping
    /// existing content assignments where surface ids match.
    ApplyMapping {
        /// Saved spot name/slug or path to `.lumap-map.toml`.
        spot: String,
    },
    /// Export the show's projector & surface calibration (with companion scans) to a chosen path.
    ExportMapping {
        /// Destination path (`.lumap-map.toml` is appended if missing).
        path: String,
        /// Optional spot name written inside the file.
        #[serde(default)]
        name: String,
        /// Optional placement note.
        #[serde(default)]
        note: String,
        /// Copy projector camera scans into `<stem>.scan/` (defaults to `true`).
        #[serde(default = "default_true_bool")]
        include_scans: bool,
    },
    /// Import a `.lumap-map.toml` mapping file onto the current show.
    ImportMapping {
        /// Source `.lumap-map.toml` path.
        path: String,
    },
    /// Remove a saved room spot from the user library by name or slug.
    DeleteMapping {
        /// Saved spot name or slug.
        spot: String,
    },
    /// Game Mode controls: the built-in games, Spout sender, Stage Kit export, and controller
    /// rumble trigger. Every field is optional; only given fields change.
    Game {
        /// Enable (`true`) or disable (`false`) external Spout Game Mode.
        #[serde(default)]
        enabled: Option<bool>,
        /// The built-in game to start, by name (`"Light Chase"`, `"light_chase"`), `true` for
        /// Room Breaker, or `false` to stop whichever runs.
        #[serde(default)]
        builtin: Option<BuiltinGame>,
        /// Restart the running game's wave (`true`).
        #[serde(default)]
        restart: Option<bool>,
        /// Spout sender name expected by Game Mode.
        #[serde(default)]
        sender: Option<String>,
        /// Directory path to export `stage.json` and `stage_template.png` into.
        #[serde(default)]
        export: Option<String>,
        /// Trigger a rumble preset or custom `l,r,ms[,hz]` pulse immediately.
        #[serde(default)]
        rumble: Option<String>,
    },
    /// Controller Room Lamp controls: priority mode, animated effect, ambient behaviour,
    /// brightness, RGB colour, and game reactivity.
    Lamp {
        /// Lamp priority owner: `show`, `ambient`, `manual`, or `off`.
        #[serde(default)]
        mode: Option<String>,
        /// Lamp animation effect: `solid`, `breathe`, `candle`, or `pulse`.
        #[serde(default)]
        effect: Option<String>,
        /// Ambient lamp mode: `off`, `fixed`, `day_cycle`, or `light_bridge`.
        #[serde(default)]
        ambient: Option<String>,
        /// Master dimmer percent (`0..=100`).
        #[serde(default)]
        brightness: Option<u8>,
        /// Manual/Show base RGB colour (`[r, g, b]`).
        #[serde(default)]
        rgb: Option<[u8; 3]>,
        /// Ambient fixed-shade RGB colour (`[r, g, b]`).
        #[serde(default)]
        ambient_rgb: Option<[u8; 3]>,
        /// Hardware blink timing `[on, off]` (`[0, 0]` = solid).
        #[serde(default)]
        flash: Option<[u8; 2]>,
        /// Mirror game hits onto the controller lightbar.
        #[serde(default)]
        reactive: Option<bool>,
    },
    /// Send a notification into lumap's IFTTT automation engine (can trigger rumble, LED flash,
    /// wall toast, cues, or ambient mode).
    Notify {
        /// Notification topic (`"alert"`, `"doorbell"`, `"notice"`, …).
        #[serde(default)]
        topic: Option<String>,
        /// Notification title.
        #[serde(default)]
        title: Option<String>,
        /// Optional message body.
        #[serde(default)]
        body: Option<String>,
        /// Optional RGB colour accent.
        #[serde(default)]
        color: Option<[u8; 3]>,
    },
    /// Manage or test IFTTT (`When -> Then`) automation rules.
    Rule {
        /// Add a starter recipe preset by id (`"notification_rumble"`, `"urgent_alert"`, `"doorbell"`, …).
        #[serde(default)]
        preset: Option<String>,
        /// Add a custom [`lumap_core::rules::Rule`].
        #[serde(default)]
        rule: Option<lumap_core::rules::Rule>,
        /// Remove a rule by id.
        #[serde(default)]
        remove: Option<String>,
        /// Enable a rule by id.
        #[serde(default)]
        enable: Option<String>,
        /// Disable a rule by id.
        #[serde(default)]
        disable: Option<String>,
        /// Immediately test a rule by id (bypassing cooldown).
        #[serde(default)]
        test: Option<String>,
    },
    /// Configure or drive the spatial AI Companion (`lumap.companion.v1`). Every field is
    /// optional; only supplied fields are applied. Works both offline and while live.
    Companion {
        /// Turn the AI Companion on or off.
        #[serde(default)]
        enabled: Option<bool>,
        /// Display name on speech bubbles.
        #[serde(default)]
        name: Option<String>,
        /// Uploaded face image path (empty restores procedural face).
        #[serde(default)]
        avatar: Option<String>,
        /// Move X (`0..=1` in projector space).
        #[serde(default)]
        x: Option<f32>,
        /// Move Y (`0..=1` in projector space).
        #[serde(default)]
        y: Option<f32>,
        /// Move onto a named mapped surface's cleanest legible spot.
        #[serde(default)]
        surface: Option<String>,
        /// Floating screen `[width, height]` (`0.08..=0.65`).
        #[serde(default)]
        size: Option<[f32; 2]>,
        /// Speak text in a bubble (and OS TTS if `speak` / `speak_audio` is enabled).
        #[serde(default)]
        say: Option<String>,
        /// Expression mood (`neutral`, `happy`, `thinking`, `listening`, `speaking`, `alert`, `sleepy`).
        #[serde(default)]
        mood: Option<String>,
        /// Structured info card title.
        #[serde(default)]
        card_title: Option<String>,
        /// Structured info card body.
        #[serde(default)]
        card_body: Option<String>,
        /// Clear the structured card.
        #[serde(default)]
        clear_card: Option<bool>,
        /// Override audio TTS on `say`.
        #[serde(default)]
        speak: Option<bool>,
        /// Camera follow mode (`off`, `beside_user`, `toward_user`).
        #[serde(default)]
        follow_camera: Option<String>,
        /// Add a dead zone `{ label, rect: [x, y, w, h], reason? }`.
        #[serde(default)]
        add_dead_zone: Option<DeadZoneInput>,
        /// Remove a dead zone by id.
        #[serde(default)]
        remove_dead_zone: Option<String>,
        /// Maximum blur radius (px) before auto-blocking an area as unreadable.
        #[serde(default)]
        max_blur_px: Option<f32>,
        /// Enable or disable automatic blurry-zone avoidance.
        #[serde(default)]
        auto_avoid_blur: Option<bool>,
        /// Enable or disable automatic shadow-zone avoidance.
        #[serde(default)]
        auto_avoid_shadows: Option<bool>,
        /// Directory path to export the drop-in Companion SDK bundle into.
        #[serde(default)]
        export_sdk: Option<String>,
        /// Granular vision/masking settings patch (`CompanionVisionPatch`).
        #[serde(default)]
        vision: Option<Box<lumap_core::companion::CompanionVisionPatch>>,
        /// Replace `allowed_surfaces` (empty allows every mapped surface).
        #[serde(default)]
        allow_surfaces: Option<Vec<String>>,
        /// Replace `blocked_surfaces`.
        #[serde(default)]
        block_surfaces: Option<Vec<String>>,
        /// Clear both `allowed_surfaces` and `blocked_surfaces`.
        #[serde(default)]
        clear_surface_filters: Option<bool>,
        /// Privacy flag allowing `LiveCamera` view mode for external AI agents.
        #[serde(default)]
        allow_camera_view: Option<bool>,
        /// Allow external HTTP/Lab requests to pass temporary per-request vision overrides.
        #[serde(default)]
        allow_ai_vision_override: Option<bool>,
        /// Automatically pause/hide companion output while a timeline cue or show is actively running.
        #[serde(default)]
        pause_during_show: Option<bool>,
        /// Seconds of inactivity before transitioning mood to `Sleepy` (`0` disables).
        #[serde(default)]
        idle_sleep_seconds: Option<f32>,
        /// Automatically avoid scanned high-clutter keep-dark zones when resolving safe spots.
        #[serde(default)]
        auto_avoid_clutter: Option<bool>,
        /// Automatically enlarge speech bubble font slightly on softer walls (`legibility < 0.75`).
        #[serde(default)]
        adaptive_text_scale: Option<bool>,
        /// Whether the companion's AI may change the ambient scene (on by default).
        #[serde(default)]
        allow_ambient_edits: Option<bool>,
        /// Change the ambient scene by name, as the companion's AI would (`POST
        /// /api/companion/ambient`): `{"op": "remove", "shows": "the clock"}`,
        /// `{"op": "put", "what": {"illusion": "globe"}, "place": "surface 2"}`.
        #[serde(default)]
        ambient: Option<Box<lumap_core::companion::ambient::AmbientRequest>>,
    },
    /// Snap a quad surface's sides onto the edges the scan's photo shows for them within `reach`
    /// pixels. A side stays where it is when the photo does not tell which edge is its own.
    SnapEdges {
        /// Surface id.
        surface: String,
        /// Search distance each way in camera pixels (without it, 26 projector pixels).
        #[serde(default)]
        reach: Option<f64>,
    },
    /// Square a quad surface to real horizontal and vertical on its scanned wall.
    MakeLevel {
        /// Surface id.
        surface: String,
    },
    /// Set the visible pace for lab actions (`instant`, `watch`, or `slow`).
    Pace {
        /// Execution pace.
        pace: Pace,
    },
    /// Delete a named surface, cue, or source (or whatever is currently selected).
    Delete {
        /// Optional surface id.
        #[serde(default)]
        surface: Option<String>,
        /// Optional cue id.
        #[serde(default)]
        cue: Option<String>,
        /// Optional content source id.
        #[serde(default)]
        source: Option<String>,
    },
    /// Duplicate a surface or cue (or the currently selected surface).
    Duplicate {
        /// Optional surface id.
        #[serde(default)]
        surface: Option<String>,
        /// Optional cue id.
        #[serde(default)]
        cue: Option<String>,
    },
    /// Lock or unlock a surface against pointer edits.
    Lock {
        /// Surface id.
        surface: String,
        /// Desired locked flag (defaults to `true`).
        #[serde(default = "default_true_bool")]
        locked: bool,
    },
    /// Run a surface Align operation (`flip_h`, `flip_v`, `rotate`, `fit`, `center`, `match_aspect`).
    Align {
        /// Surface id.
        surface: String,
        /// Align operation name.
        op: String,
    },
    /// Toggle a surface between Bezier mesh (`curved: true`) and four corners (`curved: false`).
    Curve {
        /// Surface id.
        surface: String,
        /// Whether to switch to curved Bezier control points (defaults to `true`).
        #[serde(default = "default_true_bool")]
        curved: bool,
    },
    /// Add, clear, or invert cutout masks on a surface.
    Mask {
        /// Surface id.
        surface: String,
        /// Operation (`add`, `clear`, `invert`).
        action: String,
        /// Optional polygon vertices `[[u, v], ...]` in surface space for `add`.
        #[serde(default)]
        points: Option<Vec<[f64; 2]>>,
    },
    /// Control the room-scan session (`start`, `cancel`, `close`, `retry`, `accept`).
    ScanControl {
        /// Control verb (`start`, `cancel`, `close`, `retry`, `accept`).
        verb: String,
    },
    /// Register or update a viewer viewpoint for perspective illusion content.
    IllusionViewpoint {
        /// Viewpoint identifier.
        id: String,
        /// Optional human-readable label.
        #[serde(default)]
        name: Option<String>,
        /// At least 4 `(viewer_uv, projector_uv)` correspondence pairs.
        pairs: Vec<([f64; 2], [f64; 2])>,
        /// Optional measured room white point photo filename inside the scan folder.
        #[serde(default)]
        white_ref: Option<String>,
        /// Optional measured room black floor photo filename inside the scan folder.
        #[serde(default)]
        black_ref: Option<String>,
    },
}

/// What [`Action::Game`] does with the built-in games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BuiltinGame {
    /// `true` starts Room Breaker, `false` stops whichever game runs.
    On(bool),
    /// Starts the game of this name: `"Light Chase"`, `"light_chase"`.
    Named(String),
}

impl BuiltinGame {
    /// The command that does it, for whoever asks.
    #[must_use]
    pub fn command(&self) -> Command {
        match self {
            Self::On(true) => Command::PlayRoomBreaker,
            Self::On(false) => Command::StopRoomBreaker,
            Self::Named(game) => Command::PlayRoomGame { game: game.clone() },
        }
    }
}

/// Input payload for adding a dead zone via [`Action::Companion`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeadZoneInput {
    /// Human label shown on the canvas.
    pub label: String,
    /// Normalised `[x, y, width, height]` (`0..1`).
    pub rect: [f32; 4],
    /// Optional reason slug (`user_blocked`, `window`, `private`, ...).
    #[serde(default)]
    pub reason: Option<String>,
}

fn default_true_bool() -> bool {
    true
}
