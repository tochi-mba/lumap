//! **Make your own, step 2 ("Say what I want")**: say what you want in plain words (typed or
//! spoken) and the Co-Pilot answers with a readable recipe in blocks, shown on the wall before
//! it is kept.
//!
//! Composes the existing shared foundations directly with zero duplication:
//! - [`crate::made::MadeThing`] for the single saved TOML recipe form.
//! - [`crate::made::one_door::DraftSession`] and [`MakeStep::Describe`] for preview-before-keep
//!   and promoting a draft to [`MakeStep::Blocks`] ("Change it by hand").
//! - [`crate::companion_maker`] for maker permissions, refusing raw code, gating shaders behind
//!   **May write shaders** (audit C27), live-show suggest-only behavior, and human-only keeping.
//! - [`crate::copilot_memory`] for first-use setup guidance, plain error translation, and bounded
//!   follow-up memory (`"slower, more blue"` changes the same draft).
//! - [`crate::made::safety`] for the permanently locked 3 Hz flash limit, large-area white cap,
//!   locked eye patches, and frame-rate step-down.

use crate::companion_maker::{
    validate_make_request, KeepActor, MakeOutcome, MakeRequest, MakerPermissions,
};
use crate::copilot_memory::{
    first_use_guide, translate_copilot_error, ChatRole, CopilotHistory, FirstUseGuide,
    FriendlyError,
};
use crate::made::one_door::{DraftSession, MakeStep};
use crate::made::safety::{
    check_white_cap, FlashLimiter, FlashReading, FrameRateGuard, SafetyPolicy, StepLevel,
    WhiteCapResult,
};
use crate::made::{MadeKind, MadeThing};

/// Button label to save the previewed creation into the user's Library.
pub const KEEP_BUTTON: &str = "Keep";

/// Button label to ask for another take on the current description.
pub const TRY_AGAIN_BUTTON: &str = "Try again";

/// Button label to open the draft in step 5 (`MakeStep::Blocks`) and tweak it by hand.
pub const CHANGE_BY_HAND_BUTTON: &str = "Change it by hand";

/// Plain-language first-use cost disclosure shown before the first Co-Pilot request.
pub const FIRST_USE_COST_LINE: &str =
    "Uses your Co-Pilot API key (typically a few cents per request) and stops at your daily spending limit.";

/// Maximum allowed speed multiplier for block recipes.
pub const MAX_BLOCK_SPEED: f64 = 2.5;
/// Minimum allowed speed multiplier for block recipes.
pub const MIN_BLOCK_SPEED: f64 = 0.25;

/// One tappable starter example shown beside the text box on the door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PromptExample {
    /// Short chip label shown in the door.
    pub text: &'static str,
    /// Kind of made thing this example creates.
    pub kind: MadeKind,
}

/// The three tappable examples shown beside the Step 2 text box.
pub const EXAMPLES: [PromptExample; 3] = [
    PromptExample {
        text: "Purple fireflies that follow my hand and burst on the beat",
        kind: MadeKind::RoomEffect,
    },
    PromptExample {
        text: "a fox with glowing eyes",
        kind: MadeKind::Mask,
    },
    PromptExample {
        text: "Slow warm lantern glow drifting up the wall",
        kind: MadeKind::Look,
    },
];

/// How the prompt entered Step 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PromptSource {
    /// Typed into the single text box on the door.
    Typed,
    /// Spoken where the companion listens.
    Voice,
}

/// Cost disclosure shown before the first Co-Pilot request in this session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CostDisclosure {
    /// Estimated cost of one request in US cents.
    pub estimated_cents: u32,
    /// Configured daily spending cap in US cents.
    pub daily_cap_cents: u32,
    /// Plain-English message explaining what the first request will cost.
    pub message: String,
}

/// Plain guidance returned when no API key is configured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoKeyFallback {
    /// Three-step key setup guide from [`crate::copilot_memory`].
    pub guide: FirstUseGuide,
    /// Local steps offered instead (`[MakeStep::Remix, MakeStep::Sentence]`).
    pub offered_steps: [MakeStep; 2],
    /// Plain explanation telling the person how to get a key or use steps 1 and 3 instead.
    pub message: String,
}

/// Result of checking API key and first-use cost disclosure before asking the Co-Pilot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AskGate {
    /// No API key: explain how to get one and offer steps 1 and 3 instead.
    NoKey(NoKeyFallback),
    /// First use requires showing what it will cost before sending.
    NeedsCostAck(CostDisclosure),
    /// Ready to send the request.
    Ready,
}

/// Named face mask part picked and tinted by words-to-mask requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MaskPart {
    /// Pointed or rounded ears above the brow.
    Ears,
    /// Outer eye ring (eye cores stay permanently dark via locked eye patches).
    Eyes,
    /// Brow ridge markings.
    Brow,
    /// Nose bridge and snout tip.
    Snout,
    /// Cheek fur or contour markings.
    Cheeks,
    /// Whisker lines beside the snout.
    Whiskers,
    /// Jaw and mouth outline.
    Mouth,
    /// Soft halo behind the silhouette.
    Halo,
}

impl MaskPart {
    /// Stable lowercase identifier stored inside `recipe.mask_parts`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Ears => "ears",
            Self::Eyes => "eyes",
            Self::Brow => "brow",
            Self::Snout => "snout",
            Self::Cheeks => "cheeks",
            Self::Whiskers => "whiskers",
            Self::Mouth => "mouth",
            Self::Halo => "halo",
        }
    }

    /// Parses a saved mask part name.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        match lower.as_str() {
            "ears" => Some(Self::Ears),
            "eyes" => Some(Self::Eyes),
            "brow" => Some(Self::Brow),
            "snout" | "nose" => Some(Self::Snout),
            "cheeks" => Some(Self::Cheeks),
            "whiskers" => Some(Self::Whiskers),
            "mouth" | "jaw" => Some(Self::Mouth),
            "halo" => Some(Self::Halo),
            _ => None,
        }
    }
}

/// One chosen mask part with its safe tint and optional soft glow.
#[derive(Debug, Clone, PartialEq)]
pub struct MaskPartPick {
    /// Which part is worn.
    pub part: MaskPart,
    /// Plain colour word (such as `"amber"` or `"gold"`).
    pub colour: String,
    /// Safe brightness (`0.0..=1.0`, capped for skin and eyes).
    pub glow: f64,
}

/// Mask part selection built from words (such as `"a fox with glowing eyes"`).
#[derive(Debug, Clone, PartialEq)]
pub struct MaskPartSpec {
    /// Short subject word (such as `"fox"`).
    pub subject: String,
    /// Chosen and tinted parts.
    pub parts: Vec<MaskPartPick>,
    /// Eye patches stay permanently locked on (cannot be turned off).
    pub eye_patches_locked: bool,
}

impl MaskPartSpec {
    /// Renders a readable one-line summary for previewing before keeping.
    #[must_use]
    pub fn summary(&self) -> String {
        let joined: Vec<String> = self
            .parts
            .iter()
            .map(|p| format!("{} ({})", p.part.id(), p.colour))
            .collect();
        format!("{}: {}", self.subject, joined.join(", "))
    }
}

/// One readable block inside a Step 2 recipe (promotable to [`MakeStep::Blocks`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeBlock {
    /// What appears (for example `"fireflies"`, `"snow"`, `"glow"`).
    pub what: String,
    /// Where it appears (for example `"from a hand"`, `"everywhere"`).
    pub where_at: String,
    /// How it moves (for example `"follows"`, `"falls"`, `"drifts"`).
    pub how: String,
    /// When it reacts (for example `"on the beat"`, `"always"`).
    pub when: String,
    /// Plain colour word (for example `"purple"`, `"blue"`, `"warm amber"`).
    pub colour: String,
    /// Speed multiplier clamped to `[MIN_BLOCK_SPEED, MAX_BLOCK_SPEED]`.
    pub speed: f64,
    /// Overall strength (`0.0..=1.0`).
    pub intensity: f64,
    /// Glow / afterglow share (`0.0..=1.0`).
    pub glow: f64,
}

impl RecipeBlock {
    /// Sanitises numeric fields into safe finite bounds.
    pub fn sanitize(&mut self) {
        self.speed = clamp_range(self.speed, MIN_BLOCK_SPEED, MAX_BLOCK_SPEED, 1.0);
        self.intensity = clamp_range(self.intensity, 0.0, 1.0, 0.75);
        self.glow = clamp_range(self.glow, 0.0, 1.0, 0.5);
    }

    /// Plain readable sentence describing this block layer.
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "{} {} {} {} ({})",
            self.what, self.how, self.where_at, self.when, self.colour
        )
    }

    fn from_toml(table: &toml::Table) -> Result<Self, &'static str> {
        let what = required_word(table, "what")?;
        let where_at = optional_word(table, "where", "everywhere");
        let how = optional_word(table, "how", "drifts");
        let when = optional_word(table, "when", "always");
        let colour = optional_word(table, "colour", "warm white");
        let speed = table.get("speed").and_then(value_as_f64).unwrap_or(1.0);
        let intensity = table
            .get("intensity")
            .and_then(value_as_f64)
            .unwrap_or(0.75);
        let glow = table.get("glow").and_then(value_as_f64).unwrap_or(0.5);
        let mut block = Self {
            what,
            where_at,
            how,
            when,
            colour,
            speed,
            intensity,
            glow,
        };
        block.sanitize();
        Ok(block)
    }

    fn to_toml_value(&self) -> toml::Value {
        let mut t = toml::Table::new();
        t.insert("what".into(), toml::Value::String(self.what.clone()));
        t.insert("where".into(), toml::Value::String(self.where_at.clone()));
        t.insert("how".into(), toml::Value::String(self.how.clone()));
        t.insert("when".into(), toml::Value::String(self.when.clone()));
        t.insert("colour".into(), toml::Value::String(self.colour.clone()));
        t.insert("speed".into(), toml::Value::Float(self.speed));
        t.insert("intensity".into(), toml::Value::Float(self.intensity));
        t.insert("glow".into(), toml::Value::Float(self.glow));
        toml::Value::Table(t)
    }
}

/// Answer returned by the Co-Pilot (canned in tests or live from the API).
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeAnswer {
    /// Shared `made` TOML recipe text.
    pub recipe_toml: String,
    /// True when the answer includes raw executable code (always refused).
    pub contains_raw_code: bool,
    /// True when the answer includes a shader file (allowed only with **May write shaders**).
    pub contains_shader: bool,
}

/// Outcome of validating and staging a Co-Pilot answer in Step 2.
#[derive(Debug, Clone, PartialEq)]
pub enum SayOutcome {
    /// Validated recipe staged on the draft for wall preview with **Keep / Try again / Change it by hand**.
    PreviewReady {
        /// Plain summary of the blocks or mask parts.
        summary: String,
        /// Buttons offered beside the preview.
        actions: [&'static str; 3],
    },
    /// Validated recipe, but a live show is running so nothing was drawn on the wall.
    SuggestOnly {
        /// Validated item suggested for later.
        thing: MadeThing,
        /// Plain explanation shown in the editor.
        message: &'static str,
    },
    /// Refused with plain words; nothing was staged or drawn.
    Refused(String),
}

/// Summary of applying a follow-up refinement (such as `"slower, more blue"`).
#[derive(Debug, Clone, PartialEq)]
pub struct FollowUpSummary {
    /// Updated readable description of the draft.
    pub summary: String,
    /// Plain list of adjustments applied to the same draft.
    pub changes: Vec<String>,
}

/// Result of passing one rendered frame of a Step 2 creation through `made::safety`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameSafetyReport {
    /// 3 Hz whole-frame flash check result.
    pub flash: FlashReading,
    /// Large-area white cap check result.
    pub white_cap: WhiteCapResult,
    /// Resolution-then-rate step-down stage.
    pub step_level: StepLevel,
    /// Eye patches are permanently locked on.
    pub eye_patches_on: bool,
}

/// Stateful Step 2 ("Say what I want") session tying together permissions, memory, draft preview,
/// mask part picking, and safety guards.
#[derive(Debug, Clone)]
pub struct SaySession {
    kind: MadeKind,
    perms: MakerPermissions,
    history: CopilotHistory,
    draft: Option<DraftSession>,
    blocks: Vec<RecipeBlock>,
    mask_parts: Option<MaskPartSpec>,
    safety: SafetyPolicy,
    flash_limiter: FlashLimiter,
    frame_guard: FrameRateGuard,
    cost_acknowledged: bool,
}

impl SaySession {
    /// Opens a fresh Step 2 session for `kind` under `perms`.
    #[must_use]
    pub fn new(kind: MadeKind, perms: MakerPermissions) -> Self {
        Self {
            kind,
            perms,
            history: CopilotHistory::default(),
            draft: None,
            blocks: Vec::new(),
            mask_parts: None,
            safety: SafetyPolicy::strict().effective_for_made_thing(),
            flash_limiter: FlashLimiter::new(),
            frame_guard: FrameRateGuard::default(),
            cost_acknowledged: false,
        }
    }

    /// Active kind of made thing (`Look`, `RoomEffect`, `Mask`, `Game`, or `WallApp`).
    #[must_use]
    pub const fn kind(&self) -> MadeKind {
        self.kind
    }

    /// Current readable blocks parsed from the last accepted answer.
    #[must_use]
    pub fn blocks(&self) -> &[RecipeBlock] {
        &self.blocks
    }

    /// Current mask part selection when making a face mask.
    #[must_use]
    pub const fn mask_parts(&self) -> Option<&MaskPartSpec> {
        self.mask_parts.as_ref()
    }

    /// Active draft session (previewed before keeping), if any.
    #[must_use]
    pub const fn draft(&self) -> Option<&DraftSession> {
        self.draft.as_ref()
    }

    /// Follow-up conversation memory (shared with Co-Pilot rules).
    #[must_use]
    pub const fn history(&self) -> &CopilotHistory {
        &self.history
    }

    /// Checks API key presence and first-use cost disclosure before sending a request.
    #[must_use]
    pub fn check_before_ask(
        &self,
        has_api_key: bool,
        estimated_cents: u32,
        daily_cap_cents: u32,
    ) -> AskGate {
        if !has_api_key {
            let guide = first_use_guide();
            let message = format!(
                "No API key is saved yet. Add one in Settings, or use step 1 ({}) or step 3 ({}) instead.",
                MakeStep::Remix.label(),
                MakeStep::Sentence.label()
            );
            return AskGate::NoKey(NoKeyFallback {
                guide,
                offered_steps: [MakeStep::Remix, MakeStep::Sentence],
                message,
            });
        }
        if !self.cost_acknowledged {
            let message = format!(
                "{FIRST_USE_COST_LINE} Estimated cost: about {estimated_cents} cents (daily limit: {daily_cap_cents} cents)."
            );
            return AskGate::NeedsCostAck(CostDisclosure {
                estimated_cents,
                daily_cap_cents,
                message,
            });
        }
        AskGate::Ready
    }

    /// Records that the user saw and accepted the first-use cost disclosure.
    pub fn acknowledge_cost(&mut self) {
        self.cost_acknowledged = true;
    }

    /// Translates a raw provider or transport error into plain words with a next step.
    #[must_use]
    pub fn translate_error(&self, raw: &str) -> FriendlyError {
        let _ = self;
        translate_copilot_error(raw)
    }

    /// Validates a Co-Pilot answer and stages it on the draft for wall preview without keeping it.
    ///
    /// Invalid recipes, raw code, unpermitted shaders, and blockless non-shader answers are
    /// refused with plain words and never stored or drawn.
    pub fn accept_answer(
        &mut self,
        prompt: &str,
        source: PromptSource,
        answer: &RecipeAnswer,
        live_show_running: bool,
    ) -> SayOutcome {
        let req = MakeRequest {
            prompt: prompt.to_owned(),
            recipe_toml: answer.recipe_toml.clone(),
            contains_raw_code: answer.contains_raw_code,
            contains_shader: answer.contains_shader,
            live_show_running,
        };
        let thing = match validate_make_request(self.perms, &req) {
            MakeOutcome::PreviewTry(pending) => pending.thing,
            MakeOutcome::SuggestOnly { thing, message } => {
                self.record_turn(source, prompt, message);
                return SayOutcome::SuggestOnly { thing, message };
            }
            MakeOutcome::Refused(why) => return SayOutcome::Refused(why),
        };
        let (blocks, mask_parts) =
            match extract_readable_recipe(&thing, prompt, answer.contains_shader) {
                Ok(parsed) => parsed,
                Err(why) => return SayOutcome::Refused(why),
            };
        let summary = describe_recipe(&thing, &blocks, mask_parts.as_ref());
        let mut session = DraftSession::open(thing, MakeStep::Describe);
        session.set_preview_on_wall(true);
        self.blocks = blocks;
        self.mask_parts = mask_parts;
        self.draft = Some(session);
        self.record_turn(source, prompt, &summary);
        SayOutcome::PreviewReady {
            summary,
            actions: [KEEP_BUTTON, TRY_AGAIN_BUTTON, CHANGE_BY_HAND_BUTTON],
        }
    }

    /// Applies a plain follow-up (such as `"slower, more blue"`) to the SAME active draft.
    pub fn apply_follow_up(
        &mut self,
        follow_up: &str,
        source: PromptSource,
    ) -> Result<FollowUpSummary, &'static str> {
        if self.draft.is_none() {
            return Err("Describe what you want first, then ask for changes.");
        }
        let tweaks = parse_follow_up_tweaks(follow_up)?;
        for block in &mut self.blocks {
            block.speed *= tweaks.speed_mult;
            block.intensity += tweaks.intensity_delta;
            if let Some(c) = tweaks.colour {
                c.clone_into(&mut block.colour);
            }
            if let Some(w) = tweaks.when {
                w.clone_into(&mut block.when);
            }
            if let Some(wh) = tweaks.where_at {
                wh.clone_into(&mut block.where_at);
            }
            block.sanitize();
        }
        if let (Some(mask), Some(c)) = (&mut self.mask_parts, tweaks.colour) {
            for part in &mut mask.parts {
                c.clone_into(&mut part.colour);
            }
        }
        let blocks_val = (!self.blocks.is_empty()).then(|| {
            toml::Value::Array(self.blocks.iter().map(RecipeBlock::to_toml_value).collect())
        });
        let Some(draft) = &mut self.draft else {
            return Err("Describe what you want first, then ask for changes.");
        };
        if let Some(val) = blocks_val {
            draft.edit(|t| {
                t.recipe.insert("blocks".into(), val);
            });
        } else if let Some(mask) = &self.mask_parts {
            let val = mask_parts_to_toml(mask);
            draft.edit(|t| {
                t.recipe.insert("mask_parts".into(), val);
            });
        }
        let summary = describe_recipe(draft.draft(), &self.blocks, self.mask_parts.as_ref());
        self.record_turn(source, follow_up, &summary);
        Ok(FollowUpSummary {
            summary,
            changes: tweaks.changes,
        })
    }

    /// Saves the active draft into the Library (human-only approval under Decision D12).
    pub fn keep(&mut self, actor: KeepActor) -> Result<MadeThing, &'static str> {
        if !actor.may_keep(self.perms) {
            return Err("Only a person in the room can keep what the Co-Pilot made.");
        }
        let Some(draft) = &mut self.draft else {
            return Err("There is nothing waiting to be kept.");
        };
        draft
            .keep()
            .cloned()
            .map_err(|_| "That draft cannot be kept yet.")
    }

    /// Discards the unkept preview so the person can try again with new wording.
    pub fn try_again(&mut self) {
        if let Some(draft) = &mut self.draft {
            draft.set_preview_on_wall(false);
            draft.revert();
        }
        self.draft = None;
        self.blocks.clear();
        self.mask_parts = None;
    }

    /// Opens the current draft in step 5 (`MakeStep::Blocks`) so the person can change it by hand.
    pub fn change_by_hand(&mut self) -> Result<MakeStep, &'static str> {
        let Some(draft) = &mut self.draft else {
            return Err("There is nothing to edit by hand yet.");
        };
        draft.open_next_step()
    }

    /// Passes one rendered frame through the locked `made::safety` guards.
    pub fn check_frame_safety(
        &mut self,
        time_s: f64,
        luma_pixels: &[f64],
        frame_ms: f64,
    ) -> FrameSafetyReport {
        let mean_luma = if luma_pixels.is_empty() {
            0.0
        } else {
            luma_pixels
                .iter()
                .map(|v| {
                    if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                })
                .sum::<f64>()
                / luma_pixels.len() as f64
        };
        let flash = self.flash_limiter.limit_brightness(time_s, mean_luma);
        let white_cap = check_white_cap(luma_pixels, &self.safety);
        let step_level = self.frame_guard.record(frame_ms);
        FrameSafetyReport {
            flash,
            white_cap,
            step_level,
            eye_patches_on: self.safety.eye_patches_on(),
        }
    }

    fn record_turn(&mut self, source: PromptSource, prompt: &str, reply: &str) {
        let prefixed = match source {
            PromptSource::Typed => prompt.trim().to_owned(),
            PromptSource::Voice => format!("[voice] {}", prompt.trim()),
        };
        self.history.push(ChatRole::User, &prefixed);
        self.history.push(ChatRole::Assistant, reply);
    }
}

/// Builds a safe, locked-eye-patch mask part selection from plain words (for example
/// `"a fox with glowing eyes"`).
#[must_use]
pub fn parse_mask_prompt(prompt: &str) -> Option<MaskPartSpec> {
    let lower = prompt.to_ascii_lowercase();
    let glowing_eyes = lower.contains("glowing") && lower.contains("eye");
    let eye_glow = if glowing_eyes { 0.8 } else { 0.4 };
    if lower.contains("fox") {
        return Some(MaskPartSpec {
            subject: "fox".into(),
            parts: vec![
                MaskPartPick {
                    part: MaskPart::Ears,
                    colour: "amber".into(),
                    glow: 0.4,
                },
                MaskPartPick {
                    part: MaskPart::Snout,
                    colour: "amber".into(),
                    glow: 0.35,
                },
                MaskPartPick {
                    part: MaskPart::Cheeks,
                    colour: "warm white".into(),
                    glow: 0.3,
                },
                MaskPartPick {
                    part: MaskPart::Eyes,
                    colour: "gold".into(),
                    glow: eye_glow,
                },
            ],
            eye_patches_locked: SafetyPolicy::strict().eye_patches_on(),
        });
    }
    if lower.contains("cat") || lower.contains("owl") {
        let subject = if lower.contains("owl") { "owl" } else { "cat" };
        return Some(MaskPartSpec {
            subject: subject.into(),
            parts: vec![
                MaskPartPick {
                    part: MaskPart::Ears,
                    colour: "silver".into(),
                    glow: 0.35,
                },
                MaskPartPick {
                    part: MaskPart::Eyes,
                    colour: "gold".into(),
                    glow: eye_glow,
                },
                MaskPartPick {
                    part: MaskPart::Whiskers,
                    colour: "warm white".into(),
                    glow: 0.3,
                },
            ],
            eye_patches_locked: SafetyPolicy::strict().eye_patches_on(),
        });
    }
    None
}

fn extract_readable_recipe(
    thing: &MadeThing,
    prompt: &str,
    contains_shader: bool,
) -> Result<(Vec<RecipeBlock>, Option<MaskPartSpec>), String> {
    let mut blocks = Vec::new();
    if let Some(arr) = thing.recipe.get("blocks").and_then(toml::Value::as_array) {
        for item in arr {
            let Some(table) = item.as_table() else {
                return Err(
                    "Each recipe block must be a readable table of what, where, how, and when."
                        .into(),
                );
            };
            blocks.push(RecipeBlock::from_toml(table).map_err(str::to_owned)?);
        }
    }
    let mask_parts = extract_mask_parts(thing, prompt);
    let has_shader_body = contains_shader
        && thing
            .recipe
            .get("shader")
            .and_then(toml::Value::as_str)
            .is_some_and(|s| !s.trim().is_empty());
    if blocks.is_empty() && mask_parts.is_none() && !has_shader_body {
        return Err(
            "The answer had no readable blocks, so nothing was drawn. Try describing what should appear."
                .into(),
        );
    }
    Ok((blocks, mask_parts))
}

fn extract_mask_parts(thing: &MadeThing, prompt: &str) -> Option<MaskPartSpec> {
    if thing.kind != MadeKind::Mask {
        return None;
    }
    if let Some(arr) = thing
        .recipe
        .get("mask_parts")
        .and_then(toml::Value::as_array)
    {
        let mut parts = Vec::new();
        for item in arr {
            let Some(t) = item.as_table() else {
                continue;
            };
            let Some(part) = t
                .get("part")
                .and_then(toml::Value::as_str)
                .and_then(MaskPart::parse)
            else {
                continue;
            };
            let colour = optional_word(t, "colour", "warm white");
            let glow = clamp_range(
                t.get("glow").and_then(value_as_f64).unwrap_or(0.4),
                0.0,
                1.0,
                0.4,
            );
            parts.push(MaskPartPick { part, colour, glow });
        }
        if !parts.is_empty() {
            return Some(MaskPartSpec {
                subject: thing.name.clone(),
                parts,
                eye_patches_locked: SafetyPolicy::strict().eye_patches_on(),
            });
        }
    }
    parse_mask_prompt(prompt)
}

fn describe_recipe(
    thing: &MadeThing,
    blocks: &[RecipeBlock],
    mask_parts: Option<&MaskPartSpec>,
) -> String {
    if let Some(mask) = mask_parts {
        return mask.summary();
    }
    if !blocks.is_empty() {
        let lines: Vec<String> = blocks.iter().map(RecipeBlock::sentence).collect();
        return lines.join("; ");
    }
    format!("{} (shader)", thing.name)
}

fn required_word(table: &toml::Table, key: &str) -> Result<String, &'static str> {
    let Some(val) = table.get(key).and_then(toml::Value::as_str) else {
        return Err("Every recipe block needs a plain 'what' word.");
    };
    let trimmed = val.trim();
    if trimmed.is_empty() {
        return Err("Every recipe block needs a plain 'what' word.");
    }
    Ok(trimmed.to_owned())
}

fn optional_word(table: &toml::Table, key: &str, fallback: &str) -> String {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(fallback)
        .to_owned()
}

fn value_as_f64(value: &toml::Value) -> Option<f64> {
    value
        .as_float()
        .or_else(|| value.as_integer().map(|n| n as f64))
}

struct FollowUpTweaks {
    speed_mult: f64,
    intensity_delta: f64,
    colour: Option<&'static str>,
    when: Option<&'static str>,
    where_at: Option<&'static str>,
    changes: Vec<String>,
}

fn parse_follow_up_tweaks(follow_up: &str) -> Result<FollowUpTweaks, &'static str> {
    let lower = follow_up.trim().to_ascii_lowercase();
    let mut changes = Vec::new();
    let mut speed_mult = 1.0_f64;
    let mut intensity_delta = 0.0_f64;
    let mut colour = None;
    let mut when = None;
    let mut where_at = None;
    if lower.contains("slower") || lower.contains("slow") {
        speed_mult *= 0.7;
        changes.push("slower".into());
    }
    if lower.contains("faster") || lower.contains("fast") {
        speed_mult *= 1.35;
        changes.push("faster".into());
    }
    for (word, label) in [
        ("blue", "blue"),
        ("purple", "purple"),
        ("red", "red"),
        ("green", "green"),
        ("gold", "gold"),
        ("amber", "amber"),
        ("warm", "warm amber"),
    ] {
        if lower.contains(word) {
            colour = Some(label);
            changes.push(format!("more {label}"));
            break;
        }
    }
    if lower.contains("brighter") {
        intensity_delta += 0.15;
        changes.push("brighter".into());
    }
    if lower.contains("dimmer") || lower.contains("softer") {
        intensity_delta -= 0.15;
        changes.push("softer".into());
    }
    if lower.contains("beat") {
        when = Some("on the beat");
        changes.push("on the beat".into());
    }
    if lower.contains("hand") {
        where_at = Some("from a hand");
        changes.push("from a hand".into());
    }
    if changes.is_empty() {
        return Err("Say a tweak like slower, faster, softer, brighter, or a colour.");
    }
    Ok(FollowUpTweaks {
        speed_mult,
        intensity_delta,
        colour,
        when,
        where_at,
        changes,
    })
}

fn mask_parts_to_toml(spec: &MaskPartSpec) -> toml::Value {
    let items: Vec<toml::Value> = spec
        .parts
        .iter()
        .map(|p| {
            let mut t = toml::Table::new();
            t.insert("part".into(), toml::Value::String(p.part.id().into()));
            t.insert("colour".into(), toml::Value::String(p.colour.clone()));
            t.insert("glow".into(), toml::Value::Float(p.glow));
            toml::Value::Table(t)
        })
        .collect();
    toml::Value::Array(items)
}

fn clamp_range(raw: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if raw.is_finite() {
        raw.clamp(min, max)
    } else {
        fallback
    }
}

#[cfg(test)]
#[path = "make_by_saying_tests.rs"]
mod tests;
