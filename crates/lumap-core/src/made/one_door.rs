//! The one door for making your own look, room effect, mask, game or Wall app.
//!
//! Every kind shares the same plain-language ladder ([`MakeStep`]), safe file and picture path
//! checks ([`validate_asset_path`]), room-readiness words ([`readiness_summary`]), undoable draft
//! session that keeps live shows untouched until saved ([`DraftSession`]), and live room input
//! values ([`RoomSnapshot`]) matching [`RoomInput::fields`] one for one.

use super::{MadeError, MadeKind, MadeThing, RoomInput, RoomNeed};
use crate::project::is_valid_id;

/// File name of the main TOML description inside a made thing's folder.
pub const THING_FILE: &str = "thing.toml";

/// File name of the tile picture taken from the wall inside a made thing's folder.
pub const TILE_IMAGE_FILE: &str = "tile.png";

/// Subfolder holding pictures referenced by a made thing.
pub const ASSETS_DIR: &str = "assets";

/// Maximum number of undo steps kept by a [`DraftSession`].
pub const MAX_UNDO: usize = 64;

/// Allowed picture extensions inside a made thing's [`ASSETS_DIR`] folder.
const ALLOWED_IMAGE_EXTS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Ordered steps on the "Make your own" ladder, plainest first.
///
/// No step uses technical jargon in its screen label or one-line explanation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MakeStep {
    /// Step 1: tweak sliders on something that already exists.
    Remix,
    /// Step 2: describe what you want to the Co-Pilot.
    Describe,
    /// Step 3: fill in a plain sentence.
    Sentence,
    /// Step 4: draw or bring a picture.
    Picture,
    /// Step 5: snap simple blocks together.
    Blocks,
    /// Step 6: write the instructions in a small text file.
    Write,
    /// Step 7: connect another program.
    Program,
}

impl MakeStep {
    /// Every step in order from plainest to most open-ended.
    pub const ALL: [Self; 7] = [
        Self::Remix,
        Self::Describe,
        Self::Sentence,
        Self::Picture,
        Self::Blocks,
        Self::Write,
        Self::Program,
    ];

    /// 1-based step number on the ladder.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Remix => 1,
            Self::Describe => 2,
            Self::Sentence => 3,
            Self::Picture => 4,
            Self::Blocks => 5,
            Self::Write => 6,
            Self::Program => 7,
        }
    }

    /// Stable lowercase identifier saved under `recipe.step`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Remix => "remix",
            Self::Describe => "describe",
            Self::Sentence => "sentence",
            Self::Picture => "picture",
            Self::Blocks => "blocks",
            Self::Write => "write",
            Self::Program => "program",
        }
    }

    /// Parses a saved step identifier.
    #[must_use]
    pub fn parse(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.id() == id)
    }

    /// Plain-language button title shown in the door.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Remix => "Change one I like",
            Self::Describe => "Say what I want",
            Self::Sentence => "Fill in a sentence",
            Self::Picture => "Draw or bring a picture",
            Self::Blocks => "Build from blocks",
            Self::Write => "Write the instructions",
            Self::Program => "Bring another program",
        }
    }

    /// One-line explanation of what the person will do and roughly how long it takes.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Remix => "Move three sliders - a minute",
            Self::Describe => "Tell the Co-Pilot in plain words - a minute",
            Self::Sentence => "Choose words to finish a sentence - two minutes",
            Self::Picture => "Sketch or bring a picture - two minutes",
            Self::Blocks => "Snap simple pieces together - five minutes",
            Self::Write => "Edit a small text file - ten minutes",
            Self::Program => "Connect another program you built - open ended",
        }
    }

    /// Whether this step applies to `kind`.
    #[must_use]
    pub const fn supports(self, kind: MadeKind) -> bool {
        match self {
            Self::Picture => matches!(kind, MadeKind::Look | MadeKind::RoomEffect | MadeKind::Mask),
            Self::Remix
            | Self::Describe
            | Self::Sentence
            | Self::Blocks
            | Self::Write
            | Self::Program => true,
        }
    }

    /// Ordered steps offered for `kind`, plainest first.
    #[must_use]
    pub fn steps_for(kind: MadeKind) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|step| step.supports(kind))
            .collect()
    }

    /// The natural next step for "Open at the next step" (for example, remix opens as blocks).
    #[must_use]
    pub const fn next_for(self, kind: MadeKind) -> Option<Self> {
        match self {
            Self::Remix | Self::Describe | Self::Sentence | Self::Picture => Some(Self::Blocks),
            Self::Blocks => Some(Self::Write),
            Self::Write => {
                let _ = kind;
                Some(Self::Program)
            }
            Self::Program => None,
        }
    }
}

/// Text shown on the quick-open (`Ctrl+K`) action that opens the door for `kind`.
#[must_use]
pub const fn ctrl_k_label(kind: MadeKind) -> &'static str {
    match kind {
        MadeKind::Look => "Make a look",
        MadeKind::RoomEffect => "Make a room effect",
        MadeKind::Mask => "Make a mask",
        MadeKind::Game => "Make a game",
        MadeKind::WallApp => "Make a Wall app",
    }
}

/// Text shown on the card tile button that opens an existing item in the door.
pub const CHANGE_THIS_LABEL: &str = "Change this";

/// Text shown on the leading tile at the start of every kind's Library row.
pub const MAKE_YOUR_OWN_LABEL: &str = "Make your own";

/// Text shown on the button that promotes a draft to the next step on the ladder.
pub const OPEN_NEXT_STEP_LABEL: &str = "Open at the next step";

/// Relative folder and file layout for one made thing kept alongside a show or in the Library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeFolder {
    /// Identifier of the made thing (validated folder name).
    pub id: String,
}

impl MadeFolder {
    /// Creates a folder layout after checking that `id` is a safe plain identifier.
    pub fn new(id: &str) -> Result<Self, &'static str> {
        if !is_valid_id(id) {
            return Err("Folder id must use plain letters, digits, - or _ only.");
        }
        Ok(Self { id: id.to_owned() })
    }

    /// Relative path to `thing.toml` using forward slashes.
    #[must_use]
    pub fn thing_path(&self) -> String {
        format!("{}/{THING_FILE}", self.id)
    }

    /// Relative path to the wall-captured tile picture using forward slashes.
    #[must_use]
    pub fn tile_image_path(&self) -> String {
        format!("{}/{TILE_IMAGE_FILE}", self.id)
    }

    /// Validates and builds the relative path to a picture inside `assets/`.
    pub fn asset_path(&self, relative: &str) -> Result<String, &'static str> {
        validate_asset_path(relative)?;
        Ok(format!("{}/{ASSETS_DIR}/{relative}", self.id))
    }
}

/// Refuses unsafe picture paths (traversal, absolute paths, backslashes, dotfiles, wrong types).
pub fn validate_asset_path(path: &str) -> Result<(), &'static str> {
    if path.is_empty() {
        return Err("Picture path is empty.");
    }
    if path.starts_with('/') || path.starts_with('\\') || path.contains(':') {
        return Err("Picture path must stay inside this item's folder.");
    }
    if path.contains('\\') || path.chars().any(char::is_control) {
        return Err("Picture path uses characters that are not allowed.");
    }
    let mut parts = path.split('/').peekable();
    let mut file_name = "";
    while let Some(part) = parts.next() {
        if part.is_empty() || part == "." || part == ".." || part.starts_with('.') {
            return Err("Picture path must stay inside the assets folder.");
        }
        if !part
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        {
            return Err("Picture path may use only letters, digits, -, _, and dots.");
        }
        if parts.peek().is_none() {
            file_name = part;
        }
    }
    let Some((_, ext)) = file_name.rsplit_once('.') else {
        return Err("Picture file needs an image extension (png, jpg, jpeg, or webp).");
    };
    let lower = ext.to_ascii_lowercase();
    if !ALLOWED_IMAGE_EXTS.contains(&lower.as_str()) {
        return Err("Only png, jpg, jpeg, or webp pictures are allowed.");
    }
    Ok(())
}

/// What the current room actually has available for a made thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct RoomAvailability {
    /// A scan of the room is available.
    pub scan: bool,
    /// At least one mapped surface exists.
    pub surface: bool,
    /// A live camera is connected.
    pub camera: bool,
    /// At least one lamp has a known place in the room.
    pub lamp: bool,
    /// Music or sound is available.
    pub music: bool,
}

impl RoomAvailability {
    /// Returns whether `need` is satisfied in this room.
    #[must_use]
    pub const fn has(self, need: RoomNeed) -> bool {
        match need {
            RoomNeed::Scan => self.scan,
            RoomNeed::Surface => self.surface,
            RoomNeed::Camera => self.camera,
            RoomNeed::Lamp => self.lamp,
            RoomNeed::Music => self.music,
        }
    }
}

/// Plain-English readiness summary for a tile or the door preview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Readiness {
    /// True when every required [`RoomNeed`] is present.
    pub can_run: bool,
    /// Required needs that are missing in this room.
    pub missing_needed: Vec<RoomNeed>,
    /// Optional needs that would improve the item.
    pub missing_better: Vec<RoomNeed>,
    /// Short badge text for the tile (never technical).
    pub badge: String,
    /// Optional fallback notes supplied by the maker for missing optional inputs.
    pub fallback_lines: Vec<String>,
}

/// Builds plain-English "Needs" and "Better with" words from [`MadeThing::needs`] and
/// [`MadeThing::better_with`] against the current room.
#[must_use]
pub fn readiness_summary(thing: &MadeThing, room: RoomAvailability) -> Readiness {
    let missing_needed: Vec<_> = thing
        .needs()
        .into_iter()
        .filter(|need| !room.has(*need))
        .collect();
    let missing_better: Vec<_> = thing
        .better_with()
        .into_iter()
        .filter(|need| !room.has(*need))
        .collect();
    let fallback_lines: Vec<_> = thing
        .inputs
        .iter()
        .filter(|(input, used)| {
            !used.needed
                && !used.without.trim().is_empty()
                && input.needs().is_some_and(|need| !room.has(need))
        })
        .map(|(_, used)| used.without.trim().to_owned())
        .collect();
    let badge = if !missing_needed.is_empty() {
        format!("Needs {}", join_labels(&missing_needed))
    } else if !missing_better.is_empty() {
        format!("Better with {}", join_labels(&missing_better))
    } else {
        "Ready for this room".to_owned()
    };
    Readiness {
        can_run: missing_needed.is_empty(),
        missing_needed,
        missing_better,
        badge,
        fallback_lines,
    }
}

fn join_labels(needs: &[RoomNeed]) -> String {
    let labels: Vec<_> = needs.iter().map(|n| n.label()).collect();
    match labels.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [first, last] => format!("{first} and {last}"),
        many => {
            let Some((last, head)) = many.split_last() else {
                return String::new();
            };
            format!("{}, and {last}", head.join(", "))
        }
    }
}

/// Undoable editing session enforcing that nothing made changes a live show until kept.
#[derive(Debug, Clone)]
pub struct DraftSession {
    saved: MadeThing,
    draft: MadeThing,
    step: MakeStep,
    preview_on_wall: bool,
    undo_stack: Vec<MadeThing>,
}

impl DraftSession {
    /// Opens a draft session from a saved [`MadeThing`] at `step`.
    #[must_use]
    pub fn open(thing: MadeThing, step: MakeStep) -> Self {
        let mut draft = thing.clone();
        draft
            .recipe
            .insert("step".to_owned(), toml::Value::String(step.id().to_owned()));
        Self {
            saved: thing,
            draft,
            step,
            preview_on_wall: false,
            undo_stack: Vec::new(),
        }
    }

    /// Reads the saved step from `thing.recipe.step`, falling back to [`MakeStep::Remix`].
    #[must_use]
    pub fn step_of(thing: &MadeThing) -> MakeStep {
        thing
            .recipe
            .get("step")
            .and_then(toml::Value::as_str)
            .and_then(MakeStep::parse)
            .unwrap_or(MakeStep::Remix)
    }

    /// The last kept version that the live show is allowed to use.
    #[must_use]
    pub const fn saved(&self) -> &MadeThing {
        &self.saved
    }

    /// The working copy shown in the editor and optional wall preview.
    #[must_use]
    pub const fn draft(&self) -> &MadeThing {
        &self.draft
    }

    /// Active step on the ladder.
    #[must_use]
    pub const fn step(&self) -> MakeStep {
        self.step
    }

    /// Whether the wall preview is currently showing the draft.
    #[must_use]
    pub const fn preview_on_wall(&self) -> bool {
        self.preview_on_wall
    }

    /// Turns the wall preview on or off without touching the kept version.
    pub fn set_preview_on_wall(&mut self, on: bool) {
        self.preview_on_wall = on;
    }

    /// True when the draft differs from the last kept version.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.draft != self.saved
    }

    /// Number of undo states currently stored.
    #[must_use]
    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    /// Applies an edit to the draft only, pushing an undo snapshot first.
    pub fn edit(&mut self, mutate: impl FnOnce(&mut MadeThing)) {
        self.push_undo();
        mutate(&mut self.draft);
    }

    /// Promotes the draft to the next step on the ladder ("Open at the next step").
    ///
    /// Preserves `id`, `name`, `kind`, `inputs`, and previous recipe origin under `recipe.from_step`.
    pub fn open_next_step(&mut self) -> Result<MakeStep, &'static str> {
        let Some(next) = self.step.next_for(self.draft.kind) else {
            return Err("Already at the last step.");
        };
        let prev = self.step;
        self.push_undo();
        self.draft.recipe.insert(
            "from_step".to_owned(),
            toml::Value::String(prev.id().to_owned()),
        );
        self.draft
            .recipe
            .insert("step".to_owned(), toml::Value::String(next.id().to_owned()));
        self.step = next;
        Ok(next)
    }

    /// Steps backward one edit, restoring the previous draft and its step identifier.
    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo_stack.pop() else {
            return false;
        };
        self.step = Self::step_of(&prev);
        self.draft = prev;
        true
    }

    /// Discards unkept edits and reverts the draft to the last kept version.
    pub fn revert(&mut self) {
        self.undo_stack.clear();
        self.draft = self.saved.clone();
        self.step = Self::step_of(&self.saved);
    }

    /// Validates and keeps the draft, making it the new version a live show may use.
    pub fn keep(&mut self) -> Result<&MadeThing, MadeError> {
        let wrong = self.draft.problems();
        if !wrong.is_empty() {
            return Err(MadeError::Wrong(wrong));
        }
        self.saved = self.draft.clone();
        Ok(&self.saved)
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.draft.clone());
    }
}

/// One lamp position and trigger state matching [`RoomInput::Lamps`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LampSnapshot {
    /// Normalised horizontal position (`0.0..=1.0`).
    pub x: f32,
    /// Normalised vertical position (`0.0..=1.0`).
    pub y: f32,
    /// Red, green and blue color shown by the lamp (`0.0..=1.0`).
    pub rgb: [f32; 3],
    /// Trigger pull pulse (`0.0..=1.0`).
    pub pulled: f32,
    /// Trigger hold amount (`0.0..=1.0`).
    pub held: f32,
}

/// One music reading matching [`RoomInput::Music`] (levels and beats, not frequency bands).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MusicSnapshot {
    /// Instantaneous loudness (`0.0..=1.0`).
    pub loudness: f32,
    /// Slow smoothed loudness / swell (`0.0..=1.0`).
    pub swell: f32,
    /// Beat trigger pulse (`0.0..=1.0`).
    pub beat: f32,
    /// Progress toward the next beat (`0.0..=1.0`).
    pub beat_phase: f32,
}

/// Running clock and hour of day matching [`RoomInput::Time`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimeSnapshot {
    /// Seconds since the item started.
    pub seconds: f64,
    /// Time of day in hours (`0.0..=24.0`).
    pub hour: f32,
}

/// Room mood matching [`RoomInput::Mood`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MoodSnapshot {
    /// How lively the room is (`0.0..=1.0`).
    pub energy: f32,
    /// How cheerful the room is (`0.0..=1.0`).
    pub cheer: f32,
}

/// Shared per-frame room values handed to every made thing, matching [`RoomInput::fields`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoomSnapshot {
    /// Whether edge distance field from a room scan is present.
    pub has_edges: bool,
    /// Whether depth relief field from a room scan is present.
    pub has_depth: bool,
    /// Whether at least one mapped surface outline is present.
    pub surface_count: usize,
    /// Whether a live camera is supplying people shadows.
    pub has_people_camera: bool,
    /// Normalised hand positions `(x, y)` from the live camera.
    pub hands: Vec<[f32; 2]>,
    /// Lamps standing in the room.
    pub lamps: Vec<LampSnapshot>,
    /// Music levels and beat phase (if music is playing).
    pub music: Option<MusicSnapshot>,
    /// Running time and time of day.
    pub time: TimeSnapshot,
    /// Room mood.
    pub mood: MoodSnapshot,
}

impl RoomSnapshot {
    /// Derives [`RoomAvailability`] directly from what this snapshot actually carries.
    #[must_use]
    pub fn availability(&self) -> RoomAvailability {
        RoomAvailability {
            scan: self.has_edges || self.has_depth,
            surface: self.surface_count > 0,
            camera: self.has_people_camera,
            lamp: !self.lamps.is_empty(),
            music: self.music.is_some(),
        }
    }

    /// Returns whether `input` currently has live data in this room.
    #[must_use]
    pub fn has_input(&self, input: RoomInput) -> bool {
        input
            .needs()
            .is_none_or(|need| self.availability().has(need))
    }

    /// Evaluates a smooth radial glow gathered around all known lamps at `(x, y)` in `0.0..=1.0`.
    ///
    /// Returns `0.0` cleanly when no lamps exist or inputs are non-finite. Moving a lamp moves
    /// the returned peak glow identically regardless of which ladder step made the effect.
    #[must_use]
    pub fn sample_lamp_glow(&self, x: f32, y: f32, radius: f32) -> f32 {
        if self.lamps.is_empty() || !x.is_finite() || !y.is_finite() || !radius.is_finite() {
            return 0.0;
        }
        let r = radius.max(0.01);
        let r2 = r * r;
        let mut glow = 0.0_f32;
        for lamp in &self.lamps {
            if !lamp.x.is_finite() || !lamp.y.is_finite() {
                continue;
            }
            let dx = x - lamp.x;
            let dy = y - lamp.y;
            let d2 = dx * dx + dy * dy;
            let strength = (0.55 + 0.35 * unit(lamp.held) + 0.45 * unit(lamp.pulled)).min(1.0);
            let falloff = (-d2 / (0.35 * r2)).exp();
            glow += strength * falloff;
        }
        glow.clamp(0.0, 1.0)
    }

    /// Sanitises numeric fields in place so NaN or Infinity never leak into a made thing.
    pub fn sanitize(&mut self) {
        self.hands.retain(|p| p[0].is_finite() && p[1].is_finite());
        for p in &mut self.hands {
            p[0] = p[0].clamp(0.0, 1.0);
            p[1] = p[1].clamp(0.0, 1.0);
        }
        for lamp in &mut self.lamps {
            lamp.x = unit(lamp.x);
            lamp.y = unit(lamp.y);
            lamp.rgb = lamp.rgb.map(unit);
            lamp.pulled = unit(lamp.pulled);
            lamp.held = unit(lamp.held);
        }
        if let Some(m) = &mut self.music {
            m.loudness = unit(m.loudness);
            m.swell = unit(m.swell);
            m.beat = unit(m.beat);
            m.beat_phase = unit(m.beat_phase);
        }
        self.time.seconds = if self.time.seconds.is_finite() {
            self.time.seconds.max(0.0)
        } else {
            0.0
        };
        self.time.hour = if self.time.hour.is_finite() {
            self.time.hour.clamp(0.0, 24.0)
        } else {
            0.0
        };
        self.mood.energy = unit(self.mood.energy);
        self.mood.cheer = unit(self.mood.cheer);
    }
}

#[inline]
fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made::InputUse;
    use std::collections::BTreeMap;

    fn sample_thing(kind: MadeKind) -> MadeThing {
        let mut inputs = BTreeMap::new();
        inputs.insert(
            RoomInput::Edges,
            InputUse {
                needed: true,
                without: String::new(),
            },
        );
        inputs.insert(
            RoomInput::Lamps,
            InputUse {
                needed: false,
                without: "Draws a calm glow in the middle.".to_owned(),
            },
        );
        MadeThing {
            id: "lamp-halo".to_owned(),
            name: "Lamp halo".to_owned(),
            kind,
            line: String::new(),
            version: 1,
            maker: String::new(),
            licence: None,
            inputs,
            recipe: toml::Table::new(),
        }
    }

    #[test]
    fn ladder_uses_plain_words_and_promotes_remix_to_blocks_to_write() {
        for step in MakeStep::ALL {
            assert!(!step.label().to_ascii_lowercase().contains("shader"));
            assert!(!step.line().to_ascii_lowercase().contains("shader"));
            assert_eq!(MakeStep::parse(step.id()), Some(step));
        }
        assert_eq!(
            MakeStep::Remix.next_for(MadeKind::RoomEffect),
            Some(MakeStep::Blocks)
        );
        assert_eq!(
            MakeStep::Blocks.next_for(MadeKind::RoomEffect),
            Some(MakeStep::Write)
        );
        assert_eq!(MakeStep::Program.next_for(MadeKind::Game), None);
        assert_eq!(ctrl_k_label(MadeKind::RoomEffect), "Make a room effect");
        assert!(!MakeStep::Picture.supports(MadeKind::Game));
        assert!(MakeStep::Picture.supports(MadeKind::Mask));
    }

    #[test]
    fn folder_and_asset_paths_refuse_traversal_and_bad_extensions() {
        let folder = MadeFolder::new("lamp-halo").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(folder.thing_path(), "lamp-halo/thing.toml");
        assert_eq!(folder.tile_image_path(), "lamp-halo/tile.png");
        assert_eq!(
            folder.asset_path("overlays/ring.png"),
            Ok("lamp-halo/assets/overlays/ring.png".to_owned())
        );
        assert!(MadeFolder::new("../escape").is_err());
        for bad in [
            "",
            "/etc/passwd.png",
            "C:/img.png",
            "../secret.png",
            "a\\b.png",
            ".hidden.png",
            "script.exe",
            "noext",
        ] {
            assert!(
                validate_asset_path(bad).is_err(),
                "expected refusal for {bad:?}"
            );
        }
    }

    #[test]
    fn draft_session_keeps_live_show_untouched_until_kept_and_supports_undo() {
        let original = sample_thing(MadeKind::RoomEffect);
        let mut session = DraftSession::open(original.clone(), MakeStep::Remix);
        session.set_preview_on_wall(true);
        session.edit(|t| t.name = "Warm halo".to_owned());
        assert_eq!(session.saved().name, "Lamp halo");
        assert_eq!(session.draft().name, "Warm halo");
        assert!(session.is_dirty());

        let next = session.open_next_step().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(next, MakeStep::Blocks);
        assert_eq!(DraftSession::step_of(session.draft()), MakeStep::Blocks);
        assert_eq!(session.saved().name, "Lamp halo");

        // Round-tripping the promoted draft keeps step origin intact.
        let text = session.draft().to_toml().unwrap_or_else(|e| panic!("{e}"));
        let reread = MadeThing::from_toml(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(DraftSession::step_of(&reread), MakeStep::Blocks);

        // Undo returns to Remix, then to original name.
        assert!(session.undo());
        assert_eq!(session.step(), MakeStep::Remix);
        assert!(session.undo());
        assert_eq!(session.draft().name, "Lamp halo");

        // Invalid edit cannot be kept.
        session.edit(|t| t.name.clear());
        assert!(session.keep().is_err());
        session.revert();
        assert_eq!(session.draft(), &original);
    }

    #[test]
    fn readiness_reports_missing_needs_and_optional_fallback_lines() {
        let thing = sample_thing(MadeKind::RoomEffect);
        let empty = readiness_summary(&thing, RoomAvailability::default());
        assert!(!empty.can_run);
        assert_eq!(empty.badge, "Needs a scan of the room");
        assert_eq!(
            empty.fallback_lines,
            vec!["Draws a calm glow in the middle."]
        );

        let scan_only = readiness_summary(
            &thing,
            RoomAvailability {
                scan: true,
                ..RoomAvailability::default()
            },
        );
        assert!(scan_only.can_run);
        assert_eq!(scan_only.badge, "Better with a lamp");

        let full = readiness_summary(
            &thing,
            RoomAvailability {
                scan: true,
                lamp: true,
                ..RoomAvailability::default()
            },
        );
        assert!(full.can_run);
        assert_eq!(full.badge, "Ready for this room");
        assert!(full.fallback_lines.is_empty());
    }

    #[test]
    fn moving_a_lamp_moves_the_glow_and_sanitizes_bad_inputs() {
        let mut room = RoomSnapshot::default();
        assert!(room.sample_lamp_glow(0.2, 0.2, 0.3).abs() < 1e-6);

        room.lamps.push(LampSnapshot {
            x: 0.2,
            y: 0.5,
            rgb: [1.0, 0.8, 0.5],
            pulled: 0.0,
            held: 0.5,
        });
        assert!(room.sample_lamp_glow(0.2, 0.5, 0.25) > room.sample_lamp_glow(0.8, 0.5, 0.25));

        room.lamps[0].x = 0.8;
        assert!(room.sample_lamp_glow(0.8, 0.5, 0.25) > room.sample_lamp_glow(0.2, 0.5, 0.25));

        room.lamps.push(LampSnapshot {
            x: f32::NAN,
            y: f32::INFINITY,
            rgb: [f32::NAN, 2.0, -1.0],
            pulled: f32::INFINITY,
            held: f32::NEG_INFINITY,
        });
        room.sanitize();
        assert!(room.lamps[1].x.abs() < 1e-6);
        assert!(room.lamps[1].rgb[0].abs() < 1e-6);
        assert!((room.lamps[1].rgb[1] - 1.0).abs() < 1e-6);
        assert!(room.lamps[1].rgb[2].abs() < 1e-6);
        assert!(room.availability().lamp);
    }
}
