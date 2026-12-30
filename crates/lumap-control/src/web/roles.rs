//! Who a phone-remote link is for. Every link carries its own token, the server reads the role
//! from the token, and the role decides what its holder may read and change. The page hides
//! what a role cannot use, but the refusal is made here, on the server.

use super::types::PhonePointerAction;
use super::RemoteCommand;
use lumap_core::command::Command;
use lumap_core::companion::rights::{command_right, CompanionAsker, CompanionRight};
use serde::{Deserialize, Serialize};

/// Room Breaker's difficulty: the one game setting a player's link may change, because the
/// person holding the phone is the one who finds the game too hard or too easy.
const GAME_DIFFICULTY: &str = "/game/difficulty";
/// Pausing the running built-in game from a seated player's link (unseated callers are refused
/// by the routes).
const GAME_PAUSE: &str = "/game/pause";
/// Resuming the running built-in game from a seated player's link (never over Blackout).
const GAME_RESUME: &str = "/game/resume";
/// Turning camera hand tracking on or off from the owner's or room phone.
const CAMERA_HANDS: &str = "/camera/hands";

/// What a phone-remote link may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteRole {
    /// Everything: the default link, and what the pairing PIN gives.
    #[default]
    Full,
    /// The show operator: cues, GO, blackout, master, outputs and surfaces (no recording).
    Show,
    /// The room: ambient scene, room lamp, notices, the companion, and blackout.
    Room,
    /// A visitor: the room lamp's colour, the game pad and its difficulty, nothing else.
    Guest,
    /// A player: the game pad and its difficulty only.
    Game,
}

/// Whether `address` asks a room effect on the wall for its big moment.
fn is_big_moment(address: &str) -> bool {
    address == "/show/moment" || (address.starts_with("/source/") && address.ends_with("/moment"))
}

/// If `address` is a pet interaction (`/source/<id>/pet/<action>`), returns `<action>`.
fn pet_interaction(address: &str) -> Option<&str> {
    let rest = address.strip_prefix("/source/")?;
    let (id, action) = rest.split_once("/pet/")?;
    (!id.is_empty() && !id.contains('/') && !action.contains('/')).then_some(action)
}

impl RemoteRole {
    /// Every role, the full one first.
    pub const ALL: [Self; 5] = [Self::Full, Self::Show, Self::Room, Self::Guest, Self::Game];

    /// The roles a `?role=` link can name (all but the full one).
    pub const SCOPED: [Self; 4] = [Self::Show, Self::Room, Self::Guest, Self::Game];

    /// The word used in `?role=` and in the state the page reads.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Show => "show",
            Self::Room => "room",
            Self::Guest => "guest",
            Self::Game => "game",
        }
    }

    /// Reads a role's word, whatever its case.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let wanted = text.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|r| r.slug() == wanted)
    }

    /// The name shown beside the QR code.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Full => "Full remote",
            Self::Show => "Show operator",
            Self::Room => "Room remote",
            Self::Guest => "Guest remote",
            Self::Game => "Game pad",
        }
    }

    /// One line on what the link's holder can do.
    #[must_use]
    pub const fn summary(self) -> &'static str {
        match self {
            Self::Full => "Everything: show, room, companion, game and Ask.",
            Self::Show => "Cues, GO, blackout, master, outputs and surfaces. No room or Ask.",
            Self::Room => "Ambient, room lamp, notices, companion and blackout. No cues.",
            Self::Guest => "Room lamp colour, the game pad and its difficulty. Nothing else.",
            Self::Game => "The game pad and its difficulty only.",
        }
    }

    /// Converts this phone link role into [`lumap_core::recording_consent::PhoneLinkRole`].
    #[must_use]
    pub const fn phone_link_role(self) -> lumap_core::recording_consent::PhoneLinkRole {
        use lumap_core::recording_consent::PhoneLinkRole;
        match self {
            Self::Full => PhoneLinkRole::Full,
            Self::Show => PhoneLinkRole::Show,
            Self::Room => PhoneLinkRole::Room,
            Self::Guest => PhoneLinkRole::Guest,
            Self::Game => PhoneLinkRole::Game,
        }
    }

    /// True only when this link may start, stop, or toggle a recording (and show the button).
    #[must_use]
    pub const fn may_record(self) -> bool {
        self.phone_link_role().may_record()
    }

    /// Whether this role may set the parameter at `address`.
    /// No link may set a widget's file, folder or place: no parameter change sets those, from
    /// anywhere (see [`lumap_core::project::owner_only_address`]).
    #[must_use]
    pub fn may_set(self, address: &str) -> bool {
        if lumap_core::project::owner_only_address(address) {
            return false;
        }
        if lumap_core::recording_consent::is_recording_address(address) {
            return self.may_record();
        }
        if address == "/screens/cover" {
            return self == Self::Full;
        }
        if let Some(action) = pet_interaction(address) {
            return match self {
                Self::Full | Self::Room => {
                    matches!(action, "stroke" | "throw_ball" | "feed" | "call")
                }
                Self::Guest => action == "stroke",
                Self::Show | Self::Game => false,
            };
        }
        let under = |prefixes: &[&str]| prefixes.iter().any(|p| address.starts_with(p));
        match self {
            Self::Full => true,
            Self::Show => under(&["/show/", "/output/", "/surface/", "/source/", "/cue/"]),
            Self::Room => {
                address == "/show/blackout"
                    || address == super::wire::TAKE_OFF_TOOL_PARAM
                    || address == CAMERA_HANDS
                    || is_big_moment(address)
                    || under(&["/ambient/", "/lightbar/", "/companion/"])
            }
            Self::Guest => {
                matches!(address, GAME_DIFFICULTY | GAME_PAUSE | GAME_RESUME)
                    || under(&["/lightbar/"])
            }
            Self::Game => matches!(address, GAME_DIFFICULTY | GAME_PAUSE | GAME_RESUME),
        }
    }

    /// Whether this role is told the value at `address`. Blackout is told to everyone, because
    /// every page explains why its controls went quiet.
    #[must_use]
    pub fn may_see(self, address: &str) -> bool {
        address == "/show/blackout" || self.may_set(address)
    }

    /// Whether this role may do what `command` asks.
    #[must_use]
    pub fn permits(self, command: &RemoteCommand) -> bool {
        match command {
            RemoteCommand::Param(patch) => self.may_set(&patch.address.to_string()),
            RemoteCommand::CueGo(_)
            | RemoteCommand::CueExpect { .. }
            | RemoteCommand::CueStop
            | RemoteCommand::PutBack => self.runs_the_show(),
            RemoteCommand::Notify { .. }
            | RemoteCommand::Companion(_)
            | RemoteCommand::CompanionAmbient(_)
            | RemoteCommand::CompanionHush
            | RemoteCommand::SetFocus(_)
            | RemoteCommand::RecallAtmosphere(_)
            | RemoteCommand::MemoryPinAdd { .. }
            | RemoteCommand::MemoryPinDismiss { .. }
            | RemoteCommand::RoomLightLux(_)
            | RemoteCommand::RoomEdge { .. }
            | RemoteCommand::AmbientStylePack(_)
            | RemoteCommand::WallItemAction(_)
            | RemoteCommand::SaveAtmosphere { .. }
            | RemoteCommand::Cast(_)
            | RemoteCommand::Dock(_)
            | RemoteCommand::RoomPalette(_)
            | RemoteCommand::Soundboard(_)
            | RemoteCommand::SetKeepPersonalOnPhone(_)
            | RemoteCommand::ClearPrivateInbox
            | RemoteCommand::RoomWalk(_) => self.runs_the_room(),
            // Guests may send a question through `/api/companion/tell`; the session enforces
            // answer-only, no sound, and per-phone / per-link rate limits for every command.
            RemoteCommand::CompanionTell(_) | RemoteCommand::CompanionAnswer { .. } => {
                self.runs_the_room() || self == Self::Guest
            }
            RemoteCommand::Sketch(act) => match act {
                super::sketchpad::SketchRouteAction::SetGuestAccess { .. }
                | super::sketchpad::SketchRouteAction::ClearWall { .. } => self.runs_the_room(),
                super::sketchpad::SketchRouteAction::DrawStroke { .. }
                | super::sketchpad::SketchRouteAction::UndoStroke { .. } => {
                    self.runs_the_room() || self == Self::Guest
                }
            },
            RemoteCommand::Shortcut(act) => match act {
                super::soundboard::ShortcutRouteAction::Trigger { .. } => true,
                _ => self.runs_the_room(),
            },
            RemoteCommand::GameJoin { .. }
            | RemoteCommand::GameInput { .. }
            | RemoteCommand::Crowd(_) => self.plays(),
            RemoteCommand::TrackpadKeyboard(cmd) => match cmd {
                super::trackpad_keyboard::TrackpadKeyboardCommand::ScreenCover { .. }
                | super::trackpad_keyboard::TrackpadKeyboardCommand::SetRemoteScreenPreview(_)
                | super::trackpad_keyboard::TrackpadKeyboardCommand::Trackpad(_) => {
                    self == Self::Full
                }
                super::trackpad_keyboard::TrackpadKeyboardCommand::Keyboard { .. } => {
                    self.runs_the_room()
                }
            },
            // A player aims and recentres; pressing what is on the wall (a wall button can run
            // Blackout, a cue or any parameter) stays with the room's links.
            RemoteCommand::PhonePointer(p) => {
                self.runs_the_room()
                    || (self.plays()
                        && p.grab.is_none()
                        && matches!(p.action, None | Some(PhonePointerAction::Recenter)))
            }
            RemoteCommand::InboundHook { .. }
            | RemoteCommand::AssistantAsk(_)
            | RemoteCommand::AssistantApprove { .. }
            | RemoteCommand::AssistantStop
            | RemoteCommand::AssistantUndo
            | RemoteCommand::Bus(_)
            | RemoteCommand::BusCall(_)
            | RemoteCommand::Window(_)
            | RemoteCommand::Preview(_) => self == Self::Full,
            RemoteCommand::Tracked { command, .. }
            | RemoteCommand::Asked { command, .. }
            | RemoteCommand::OfParty { command, .. } => self.permits(command),
        }
    }

    /// Wraps a companion request, or an answer to a Co-Pilot card, this role sent in
    /// [`RemoteCommand::Asked`], naming who asked so the companion's rights apply to them;
    /// anything else is returned as it is. `phone` is the
    /// remembered (paired) phone the request came from, and only that: never a seat code, which
    /// anyone can get again by opening a new tab. A full or room link with no paired phone is
    /// read as an outside AI, which may never say yes; a role that cannot ask the companion is
    /// named as a guest's phone ([`Self::companion_asker_for`]).
    #[must_use]
    pub fn asked(self, phone: Option<String>, command: RemoteCommand) -> RemoteCommand {
        let asker = self.companion_asker_for(phone.is_some());
        match command {
            // An answer to a Co-Pilot card carries who gave it too: only the owner's counts.
            RemoteCommand::Companion(_)
            | RemoteCommand::CompanionTell(_)
            | RemoteCommand::CompanionAnswer { .. }
            | RemoteCommand::AssistantApprove { .. }
            | RemoteCommand::Notify { .. } => RemoteCommand::Asked {
                asker,
                who: phone,
                command: Box::new(command),
            },
            // Ending *Friends are here* requires a paired Full or Room phone (D12).
            RemoteCommand::Param(ref p) if p.address.to_string() == "/ambient/friends" => {
                RemoteCommand::Asked {
                    asker,
                    who: phone,
                    command: Box::new(command),
                }
            }
            // Words typed to the companion through the phone's keyboard carry who typed them too.
            RemoteCommand::TrackpadKeyboard(
                super::trackpad_keyboard::TrackpadKeyboardCommand::Keyboard { ref input, .. },
            ) if matches!(
                input.target,
                lumap_core::couch_input::KeyboardTarget::CompanionOneBox
            ) =>
            {
                RemoteCommand::Asked {
                    asker,
                    who: phone,
                    command: Box::new(command),
                }
            }
            // An ambient change left bare is an outside AI's, so only a phone's is wrapped.
            RemoteCommand::CompanionAmbient(_) if asker != CompanionAsker::OutsideAi => {
                RemoteCommand::Asked {
                    asker,
                    who: phone,
                    command: Box::new(command),
                }
            }
            other => other,
        }
    }

    /// Enforces D12 for `/ambient/friends`: any Full or Room link may turn it on, while ending
    /// it requires a paired Full or Room phone. Returns the refusal message when denied.
    pub fn check_friends_command(
        self,
        phone_id: Option<&str>,
        command: &RemoteCommand,
    ) -> Result<(), &'static str> {
        let RemoteCommand::Param(patch) = command else {
            return Ok(());
        };
        if patch.address.to_string() != "/ambient/friends" {
            return Ok(());
        }
        let val = if patch.value.as_bool() == Some(true) {
            1.0
        } else {
            0.0
        };
        let proof = if phone_id.is_some() {
            lumap_core::friends_guard::PhoneProof::PairedPhone
        } else {
            lumap_core::friends_guard::PhoneProof::OneTapLink
        };
        let caller = lumap_core::friends_guard::CallerContext::phone(self.phone_link_role(), proof);
        match lumap_core::friends_guard::check_friends_param(
            val,
            &caller,
            lumap_core::friends_guard::HumanCheckPolicy::PairedPhoneOrLocal,
        ) {
            lumap_core::friends_guard::GuardDecision::Allow => Ok(()),
            lumap_core::friends_guard::GuardDecision::Deny { message, .. } => Err(message),
            lumap_core::friends_guard::GuardDecision::AskAtComputer { prompt } => Err(prompt),
        }
    }

    /// Checks D12 and role permissions for a parsed request and wraps sensitive commands with
    /// [`Self::asked`] so the session knows whether a paired phone sent them.
    pub(super) fn finish_parsed(
        self,
        phone_id: Option<&str>,
        parsed: super::routes::ParsedWebRequest,
    ) -> super::routes::ParsedWebRequest {
        if parsed.status != 200 {
            return parsed;
        }
        for c in &parsed.commands {
            if let Err(msg) = self.check_friends_command(phone_id, c) {
                return super::routes::ParsedWebRequest {
                    status: 403,
                    mime: "application/json",
                    body: serde_json::json!({ "error": msg }).to_string(),
                    commands: Vec::new(),
                };
            }
        }
        if !parsed.commands.iter().all(|c| self.permits(c)) {
            let is_record = parsed.commands.iter().any(|c| {
                matches!(
                    c,
                    RemoteCommand::Param(p)
                        if lumap_core::recording_consent::is_recording_address(
                            &p.address.to_string(),
                        )
                )
            });
            let err_body = if is_record {
                serde_json::json!({
                    "error": lumap_core::recording_consent::REFUSE_SCOPED_PHONE
                })
                .to_string()
            } else {
                super::FORBIDDEN.into()
            };
            return super::routes::ParsedWebRequest {
                status: 403,
                mime: "application/json",
                body: err_body,
                commands: Vec::new(),
            };
        }
        // Only a remembered phone names who; a seat code is new in every tab, so it never does.
        let who = phone_id.map(str::to_string);
        super::routes::ParsedWebRequest {
            commands: parsed
                .commands
                .into_iter()
                .map(|c| self.asked(who.clone(), c))
                .collect(),
            ..parsed
        }
    }

    /// Parses a request this role's token sent, from the remembered phone `phone_id` when there
    /// is one: what the server does with every request, and what tests drive to see who a
    /// companion request is said to come from.
    #[must_use]
    pub fn parse_request_from(
        self,
        phone_id: Option<&str>,
        method: &str,
        url: &str,
        body: &str,
        state: &super::RemoteState,
    ) -> super::ParsedWebRequest {
        super::routes::parse_request_with_context(
            self, None, None, phone_id, None, method, url, body, state,
        )
    }

    /// Whether this role may `GET` `path`. Anything not listed is refused to scoped roles, so
    /// a read added later is closed to them until someone decides otherwise.
    #[must_use]
    pub fn may_read(self, path: &str) -> bool {
        match path {
            "/api/state" | "/api/v1/events" | "/api/phones/me" => true,
            "/api/companion"
            | "/api/companion/zones"
            | "/api/companion/events"
            | "/api/companion/ambient"
            | "/api/companion/view.png"
            | "/api/pins"
            | "/api/cast/rules"
            | "/api/dock"
            | "/api/soundboard"
            | "/api/shortcuts"
            | "/api/pocket/pull"
            | "/api/second-screen/inbox"
            | "/api/room-walk" => self.runs_the_room(),
            "/api/game/crowd" => self.plays(),
            "/api/phones" => self == Self::Full,
            "/api/sketch" => super::sketchpad::role_may_read_sketch(self),
            p if super::second_screen::parse_player_private_path(p).is_some() => self.plays(),
            _ => self == Self::Full,
        }
    }

    /// How much a role's link is worth when a phone that holds one opens another: the owner's
    /// above the show's and the room's, those above a visitor's, and a visitor's (who has the
    /// game pad too) above a player's.
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Full => 3,
            Self::Show | Self::Room => 2,
            Self::Guest => 1,
            Self::Game => 0,
        }
    }

    /// True when a phone that already holds this role keeps it on opening a link for `link`:
    /// the same role, or a lesser one. The wall's guest code never makes the owner a guest.
    /// The show's and the room's links are worth the same and replace each other, as a person
    /// who opens the other one means them to.
    #[must_use]
    pub const fn kept_over(self, link: Self) -> bool {
        self as u8 == link as u8 || self.rank() > link.rank()
    }

    /// Cues and GO (recording stays on the Full owner link only).
    #[must_use]
    pub const fn runs_the_show(self) -> bool {
        matches!(self, Self::Full | Self::Show)
    }

    /// Ambient, lamp, notices and the companion.
    #[must_use]
    pub const fn runs_the_room(self) -> bool {
        matches!(self, Self::Full | Self::Room)
    }

    /// A link handed out at a party, to visitors and players: **Party's over** makes its token
    /// new, so whoever came in by it (a QR code, a copied link) is let in no more.
    #[must_use]
    pub const fn ends_at_party(self) -> bool {
        matches!(self, Self::Guest | Self::Game)
    }

    /// The game pad.
    #[must_use]
    pub const fn plays(self) -> bool {
        matches!(self, Self::Full | Self::Guest | Self::Game)
    }

    /// Who a companion request sent with this role's token is from. A full or room link is an
    /// owner or room phone only when it is a remembered (paired) phone; without one it may be
    /// any program holding the token, so it is an outside AI. A guest's link, and a role that
    /// may not ask the companion at all, is a guest's phone, the least trusted.
    #[must_use]
    pub const fn companion_asker_for(self, remembered_phone: bool) -> CompanionAsker {
        match self {
            Self::Full | Self::Room if remembered_phone => CompanionAsker::Phone,
            Self::Full | Self::Room => CompanionAsker::OutsideAi,
            Self::Guest | Self::Show | Self::Game => CompanionAsker::GuestPhone,
        }
    }

    /// What this link role may ask the AI Companion (the single table beside [`RemoteRole`]).
    #[must_use]
    pub const fn companion_access(self) -> CompanionLinkAccess {
        match self {
            Self::Full | Self::Room => CompanionLinkAccess::AskAndAct,
            Self::Guest => CompanionLinkAccess::AnswerOnly,
            Self::Show | Self::Game => CompanionLinkAccess::Refused,
        }
    }

    /// Whether `self` may ask the companion to execute `cmd` under the shared rights table.
    ///
    /// Only `Full` and `Room` may ask the companion to run a command; `Guest` is answer-only, and
    /// `Show` and `Game` may not use the companion at all.
    #[must_use]
    pub fn permits_companion_command(self, cmd: &Command) -> bool {
        let right = command_right(cmd);
        match self.companion_access() {
            CompanionLinkAccess::AskAndAct => right != CompanionRight::Never,
            CompanionLinkAccess::AnswerOnly | CompanionLinkAccess::Refused => false,
        }
    }
}

/// What a link role may ask the AI Companion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompanionLinkAccess {
    /// May ask questions and request companion/room commands (subject to the rights table).
    AskAndAct,
    /// May ask read-only questions and read written answers; never changes the room or makes sound.
    AnswerOnly,
    /// May not use the AI Companion.
    Refused,
}

/// Enforces link-level companion command rights (guests are answer-only and never run commands).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestChangeGate;

impl GuestChangeGate {
    /// Checks whether `role` may perform `cmd`.
    pub fn allow_command(
        &mut self,
        role: RemoteRole,
        _guest_id: &str,
        cmd: &Command,
        _now_secs: f64,
    ) -> Result<(), String> {
        if !role.permits_companion_command(cmd) {
            return Err("This phone link can only ask questions and read written answers.".into());
        }
        Ok(())
    }
}

/// Who asks to change a game's round controls from a phone ([`may_change_round`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundCaller {
    /// The owner's own link.
    Owner,
    /// A guest's or player's phone in the host's seat.
    Host,
    /// Any other guest's or player's phone.
    Guest,
}

impl RoundCaller {
    /// The caller for the owner's link (`is_full`), else the host's seat or another.
    #[must_use]
    pub const fn of(is_full: bool, is_host: bool) -> Self {
        match (is_full, is_host) {
            (true, _) => Self::Owner,
            (false, true) => Self::Host,
            (false, false) => Self::Guest,
        }
    }
}

/// The host-only rule for a game's round controls from a phone (its difficulty, a restart):
/// the owner's own link always may; a guest's or player's phone may while nobody holds a
/// seat, or from the host's seat between rounds. The web routes ask it of the state they
/// were sent, the session of its own seats, so the two never disagree.
#[must_use]
pub const fn may_change_round(who: RoundCaller, anyone_seated: bool, round_running: bool) -> bool {
    matches!(who, RoundCaller::Owner)
        || !anyone_seated
        || (matches!(who, RoundCaller::Host) && !round_running)
}

/// [`may_change_round`] asked of a game as a phone's state shows it: the caller's seat (if any)
/// is the host's when that seat says so, somebody is seated when any seat is listed, and the
/// round runs while the game is active and not over. No game: nothing to guard.
#[must_use]
pub fn may_change_round_in(
    game: Option<&super::RemoteGame>,
    caller_seat: Option<u8>,
    is_full: bool,
) -> bool {
    let Some(game) = game else {
        return true;
    };
    let is_host = caller_seat
        .and_then(|s| game.seats.iter().find(|info| info.seat == s))
        .is_some_and(|info| info.is_host);
    may_change_round(
        RoundCaller::of(is_full, is_host),
        !game.seats.is_empty(),
        game.active && !game.game_over,
    )
}

#[cfg(test)]
#[path = "roles_tests.rs"]
mod tests;
