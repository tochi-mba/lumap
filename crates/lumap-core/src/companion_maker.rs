//! Permission, recipe validation, and owner-approval workflow for companion-made looks, room
//! effects, and masks (`companion-makes-things-when-asked`).
//!
//! Reuses [`crate::made::MadeThing`] directly so there is zero schema duplication. Enforces:
//! - Both **May make looks and effects for me** and **May write shaders** default **off**.
//! - Raw code is always refused; shaders are allowed **only** when `may_write_shaders` is on.
//! - Invalid or unreadable recipes are refused with plain words and never drawn.
//! - During a live show, the companion may only **suggest** (never draw onto the wall).
//! - Nothing enters the Library or a live show until a person in the room approves (`Keep it?`);
//!   programs (MCP, lab, automation) can never approve (Decision D12).
//! - One press removes the last companion-made try ([`UNDO_COMPANION_MADE_LABEL`]).

use crate::made::{MadeError, MadeThing};

/// Name of the MCP/API tool exposed to the companion and developer integrations.
pub const MAKE_TOOL_NAME: &str = "make";

/// Switch label on the companion card (off by default).
pub const MAY_MAKE_LABEL: &str = "May make looks and effects for me";

/// Switch label allowing shader recipes (off by default, audit C27).
pub const MAY_WRITE_SHADERS_LABEL: &str = "May write shaders";

/// Prompt shown beside a companion-made try on the wall/editor.
pub const KEEP_PROMPT: &str = "Keep it?";

/// One-press undo label removing what the companion just made.
pub const UNDO_COMPANION_MADE_LABEL: &str = "Undo what the companion made";

/// Owner-controlled switches for companion creation rights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct MakerPermissions {
    /// Switch enabling the `make` tool (off by default).
    pub may_make_things: bool,
    /// Separate switch permitting shader recipes (off by default).
    pub may_write_shaders: bool,
    /// Whether a spoken "yes" in the room counts as owner approval.
    pub voice_yes_allowed: bool,
}

impl MakerPermissions {
    /// Safe default: every creation switch turned off.
    #[must_use]
    pub const fn off() -> Self {
        Self {
            may_make_things: false,
            may_write_shaders: false,
            voice_yes_allowed: false,
        }
    }
}

/// Incoming creation request from the built-in companion or any connected developer AI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MakeRequest {
    /// Short plain request phrase (such as `"make it snow"` or `"a mask like a fox"`).
    pub prompt: String,
    /// Shared `made` TOML recipe text.
    pub recipe_toml: String,
    /// True when the recipe declares raw executable code (always refused).
    pub contains_raw_code: bool,
    /// True when the recipe contains a shader file (requires `may_write_shaders`).
    pub contains_shader: bool,
    /// True when a live show is currently running.
    pub live_show_running: bool,
}

/// Outcome of validating a [`MakeRequest`].
#[derive(Debug, Clone, PartialEq)]
pub enum MakeOutcome {
    /// Allowed outside a live show: ready to preview as a try with `"Keep it?"`.
    PreviewTry(PendingMadeTry),
    /// Allowed right, but a live show is running: show suggestion only, never touch the wall.
    SuggestOnly {
        /// Validated item suggested for later.
        thing: MadeThing,
        /// Plain explanation shown in the editor.
        message: &'static str,
    },
    /// Refused cleanly with plain words; nothing is drawn.
    Refused(String),
}

/// Validated companion-made try waiting for a human "yes" before being kept.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingMadeTry {
    /// Parsed, validated [`MadeThing`] ready to preview.
    pub thing: MadeThing,
    /// Original request phrase shown beside `"Keep it?"`.
    pub prompt: String,
    /// Marks this item with the companion's face inside "Mine".
    pub made_by_companion: bool,
    /// Prompt text (`"Keep it?"`).
    pub keep_prompt: &'static str,
}

/// Who attempted to answer `"Keep it?"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeepActor {
    /// Owner pressing Keep on the laptop.
    OwnerLaptop,
    /// Owner pressing Keep on their phone.
    OwnerPhone,
    /// Owner saying "yes" out loud (only valid when `voice_yes_allowed` is `true`).
    SpokenYes,
    /// MCP client (program).
    Mcp,
    /// Lab/test harness (program).
    Lab,
    /// Any other automated script (program).
    Automation,
}

impl KeepActor {
    /// True only when this actor is an allowed human approver under `perms`.
    #[must_use]
    pub const fn may_keep(self, perms: MakerPermissions) -> bool {
        match self {
            Self::OwnerLaptop | Self::OwnerPhone => true,
            Self::SpokenYes => perms.voice_yes_allowed,
            Self::Mcp | Self::Lab | Self::Automation => false,
        }
    }
}

/// Validates a [`MakeRequest`] against `perms` and the shared [`MadeThing`] form.
#[must_use]
pub fn validate_make_request(perms: MakerPermissions, req: &MakeRequest) -> MakeOutcome {
    if !perms.may_make_things {
        return MakeOutcome::Refused(
            "The companion is not allowed to make things yet. Turn on 'May make looks and effects for me' in its card."
                .to_owned(),
        );
    }
    if req.contains_raw_code {
        return MakeOutcome::Refused(
            "Raw code is not allowed here. Use the shared blocks or recipe form.".to_owned(),
        );
    }
    if req.contains_shader && !perms.may_write_shaders {
        return MakeOutcome::Refused(
            "Shader files are turned off. Turn on 'May write shaders' to allow them.".to_owned(),
        );
    }
    let thing = match MadeThing::from_toml(&req.recipe_toml) {
        Ok(parsed) => parsed,
        Err(MadeError::TooNew) => {
            return MakeOutcome::Refused(MadeError::TooNew.to_string());
        }
        Err(err) => {
            return MakeOutcome::Refused(err.to_string());
        }
    };
    if req.live_show_running {
        return MakeOutcome::SuggestOnly {
            thing,
            message:
                "A live show is running, so the companion suggested this without changing the wall.",
        };
    }
    MakeOutcome::PreviewTry(PendingMadeTry {
        thing,
        prompt: req.prompt.trim().to_owned(),
        made_by_companion: true,
        keep_prompt: KEEP_PROMPT,
    })
}

/// Holds the active companion-made try and the last kept companion item for one-press undo.
#[derive(Debug, Clone, Default)]
pub struct CompanionTrySlot {
    pending: Option<PendingMadeTry>,
    last_kept: Option<MadeThing>,
}

impl CompanionTrySlot {
    /// Creates an empty slot.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current unapproved try shown on the wall, if any.
    #[must_use]
    pub const fn pending(&self) -> Option<&PendingMadeTry> {
        self.pending.as_ref()
    }

    /// Submits `req`, storing the try only if accepted outside a live show.
    pub fn submit(&mut self, perms: MakerPermissions, req: &MakeRequest) -> MakeOutcome {
        let outcome = validate_make_request(perms, req);
        if let MakeOutcome::PreviewTry(ref pending) = outcome {
            self.pending = Some(pending.clone());
        }
        outcome
    }

    /// Approves the pending try for keeping in the Library (human-only under Decision D12).
    pub fn keep(
        &mut self,
        actor: KeepActor,
        perms: MakerPermissions,
    ) -> Result<MadeThing, &'static str> {
        if !actor.may_keep(perms) {
            return Err("Only a person in the room can keep what the companion made.");
        }
        let Some(pending) = self.pending.take() else {
            return Err("There is nothing waiting to be kept.");
        };
        self.last_kept = Some(pending.thing.clone());
        Ok(pending.thing)
    }

    /// One-press `"Undo what the companion made"`: discards the active try or returns the last
    /// kept companion-made item id to remove from the Library.
    pub fn undo_companion_made(&mut self) -> Option<String> {
        if let Some(pending) = self.pending.take() {
            return Some(pending.thing.id);
        }
        self.last_kept.take().map(|t| t.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_SNOW_TOML: &str = r#"
form = 1
id = "soft-snow"
name = "Soft snow"
kind = "room_effect"
version = 1
"#;

    fn req(recipe_toml: &str) -> MakeRequest {
        MakeRequest {
            prompt: "make it snow".to_owned(),
            recipe_toml: recipe_toml.to_owned(),
            contains_raw_code: false,
            contains_shader: false,
            live_show_running: false,
        }
    }

    #[test]
    fn default_off_profile_refuses_with_plain_words() {
        let mut slot = CompanionTrySlot::new();
        let out = slot.submit(MakerPermissions::off(), &req(VALID_SNOW_TOML));
        assert!(matches!(out, MakeOutcome::Refused(msg) if msg.contains(MAY_MAKE_LABEL)));
        assert!(slot.pending().is_none());
    }

    #[test]
    fn raw_code_and_unpermitted_shaders_and_bad_recipes_are_refused() {
        let perms = MakerPermissions {
            may_make_things: true,
            ..MakerPermissions::off()
        };
        let mut raw = req(VALID_SNOW_TOML);
        raw.contains_raw_code = true;
        assert!(matches!(
            validate_make_request(perms, &raw),
            MakeOutcome::Refused(_)
        ));

        let mut shader = req(VALID_SNOW_TOML);
        shader.contains_shader = true;
        assert!(matches!(
            validate_make_request(perms, &shader),
            MakeOutcome::Refused(_)
        ));

        let shader_ok = MakerPermissions {
            may_write_shaders: true,
            ..perms
        };
        assert!(matches!(
            validate_make_request(shader_ok, &shader),
            MakeOutcome::PreviewTry(_)
        ));

        let bad = req("form = 1\nid = \"bad id\"\nname = \"\"\nkind = \"room_effect\"\n");
        assert!(matches!(
            validate_make_request(perms, &bad),
            MakeOutcome::Refused(_)
        ));
    }

    #[test]
    fn live_show_only_suggests_and_only_human_in_room_can_keep_with_one_press_undo() {
        let perms = MakerPermissions {
            may_make_things: true,
            ..MakerPermissions::off()
        };
        let mut slot = CompanionTrySlot::new();
        let mut live = req(VALID_SNOW_TOML);
        live.live_show_running = true;
        assert!(matches!(
            slot.submit(perms, &live),
            MakeOutcome::SuggestOnly { .. }
        ));
        assert!(slot.pending().is_none());

        assert!(
            matches!(slot.submit(perms, &req(VALID_SNOW_TOML)), MakeOutcome::PreviewTry(p) if p.made_by_companion)
        );
        assert!(slot.keep(KeepActor::Mcp, perms).is_err());
        assert!(slot.keep(KeepActor::SpokenYes, perms).is_err());
        assert!(slot.keep(KeepActor::OwnerPhone, perms).is_ok());
        assert_eq!(slot.undo_companion_made().as_deref(), Some("soft-snow"));

        // Spoken yes works once the owner allows voice approval.
        let voice_perms = MakerPermissions {
            voice_yes_allowed: true,
            ..perms
        };
        let _ = slot.submit(voice_perms, &req(VALID_SNOW_TOML));
        assert!(slot.keep(KeepActor::SpokenYes, voice_perms).is_ok());
    }
}
