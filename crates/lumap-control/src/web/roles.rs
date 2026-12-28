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
    /// The show operator: cues, GO, blackout, master, outputs and surfaces, recording.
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

    /// Whether this role may set the parameter at `address`.
    #[must_use]
    /// No link may set a widget's file, folder or place: no parameter change sets those, from
    /// anywhere (see [`lumap_core::project::owner_only_address`]).
    pub fn may_set(self, address: &str) -> bool {
        if lumap_core::project::owner_only_address(address) {
            return false;
        }
        if address == "/screens/cover" {
            return self == Self::Full;
        }
        let under = |prefixes: &[&str]| prefixes.iter().any(|p| address.starts_with(p));
        match self {
            Self::Full => true,
            Self::Show => under(&[
                "/show/",
                "/output/",
                "/surface/",
                "/source/",
                "/cue/",
                "/record/",
            ]),
            Self::Room => {
                address == "/show/blackout"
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
            | RemoteCommand::AssistantApprove { .. } => RemoteCommand::Asked {
                asker,
                who: phone,
                command: Box::new(command),
            },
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
    const fn rank(self) -> u8 {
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

    /// Cues, GO and recording.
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
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

    fn param(address: &str) -> RemoteCommand {
        RemoteCommand::Param(ParamPatch {
            address: ParamAddress::parse(address).unwrap(),
            value: ParamValue::Number(0.5),
        })
    }

    #[test]
    fn roles_have_words_names_and_summaries() {
        for role in RemoteRole::ALL {
            assert_eq!(RemoteRole::parse(role.slug()), Some(role));
            assert_eq!(
                RemoteRole::parse(&role.slug().to_ascii_uppercase()),
                Some(role)
            );
            assert!(!role.label().is_empty() && !role.summary().is_empty());
        }
        assert_eq!(RemoteRole::parse("admin"), None);
        assert_eq!(RemoteRole::default(), RemoteRole::Full);
        assert!(!RemoteRole::SCOPED.contains(&RemoteRole::Full));
        assert_eq!(
            serde_json::to_string(&RemoteRole::Guest).unwrap(),
            "\"guest\""
        );
    }

    #[test]
    fn each_role_sets_only_its_own_parameters() {
        use RemoteRole::{Full, Game, Guest, Room, Show};
        let table: [(&str, &[RemoteRole]); 16] = [
            ("/show/master", &[Full, Show]),
            ("/show/blackout", &[Full, Show, Room]),
            ("/camera/hands", &[Full, Room]),
            ("/surface/wall/opacity", &[Full, Show]),
            ("/output/left/brightness", &[Full, Show]),
            ("/record/active", &[Full, Show]),
            // It changes nothing of the show, so the room's own link has it; a guest's not.
            ("/source/arcs/moment", &[Full, Show, Room]),
            ("/show/moment", &[Full, Show, Room]),
            ("/source/arcs/speed", &[Full, Show]),
            ("/ambient/level", &[Full, Room]),
            ("/companion/enabled", &[Full, Room]),
            ("/lightbar/rgb", &[Full, Room, Guest]),
            ("/game/vibration", &[Full]),
            ("/game/difficulty", &[Full, Guest, Game]),
            ("/game/pause", &[Full, Guest, Game]),
            ("/game/resume", &[Full, Guest, Game]),
        ];
        for (address, allowed) in table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.may_set(address),
                    allowed.contains(&role),
                    "{role:?} {address}"
                );
                assert_eq!(
                    role.permits(&param(address)),
                    allowed.contains(&role),
                    "{role:?} {address}"
                );
            }
        }
        // Everyone is told about blackout; only some may cause it.
        assert!(Game.may_see("/show/blackout") && !Game.may_set("/show/blackout"));
        assert!(!Guest.may_see("/show/master"));
        // A prefix is a whole segment: `/showcase/x` is not under `/show/`.
        assert!(!Show.may_set("/showcase/x"));
        assert!(!Room.may_set("/camera/hands/x") && !Room.may_set("/camera/enabled"));
        assert!(!Guest.may_see("/camera/hands") && !Game.may_see("/camera/hands"));
        // The difficulty, pause and resume are whole addresses, not prefixes.
        assert!(!Game.may_set("/game/difficulty/x") && !Guest.may_set("/game/vibration"));
        assert!(!Game.may_set("/game/pause/x") && !Guest.may_set("/game/resume/x"));
        assert!(!Game.may_set("/game/enabled") && !Guest.may_set("/game/enabled"));
    }

    #[test]
    fn only_seated_players_and_full_may_pause_or_resume_via_param_route() {
        let state = super::super::RemoteState::default();
        for addr in ["/game/pause", "/game/resume"] {
            let body = format!(r#"{{"address":"{addr}","value":true}}"#);
            // Unseated Guest/Game are refused with 403; Show/Room always refused.
            for role in [
                RemoteRole::Guest,
                RemoteRole::Game,
                RemoteRole::Show,
                RemoteRole::Room,
            ] {
                let got = super::super::routes::parse_request_with_seat(
                    role,
                    None,
                    None,
                    "POST",
                    "/api/param",
                    &body,
                    &state,
                );
                assert_eq!(got.status, 403, "{role:?} unseated {addr}");
                assert!(got.commands.is_empty());
            }
            // Seated Guest/Game succeed and carry their server-verified seat_id (never client value).
            let spoof = format!(r#"{{"address":"{addr}","value":"other-seat"}}"#);
            for role in [RemoteRole::Guest, RemoteRole::Game] {
                let got = super::super::routes::parse_request_with_seat(
                    role,
                    Some("seat-2"),
                    Some(2),
                    "POST",
                    "/api/param",
                    &spoof,
                    &state,
                );
                assert_eq!(got.status, 200, "{role:?} seated {addr}: {}", got.body);
                assert_eq!(
                    got.commands,
                    vec![RemoteCommand::Param(ParamPatch {
                        address: ParamAddress::parse(addr).unwrap(),
                        value: ParamValue::Text("seat-2".into()),
                    })]
                );
            }
            // Full may pause/resume even without a seat.
            let full = super::super::routes::parse_request_with_seat(
                RemoteRole::Full,
                None,
                None,
                "POST",
                "/api/param",
                &body,
                &state,
            );
            assert_eq!(full.status, 200, "full {addr}");
        }
    }

    #[test]
    fn round_controls_are_the_owners_and_the_hosts_between_rounds() {
        let (owner, host, guest) = (
            RoundCaller::of(true, false),
            RoundCaller::of(false, true),
            RoundCaller::of(false, false),
        );
        assert_eq!(owner, RoundCaller::Owner);
        // (who, anyone seated, round running)
        assert!(may_change_round(owner, true, true), "the owner always");
        assert!(may_change_round(guest, false, true), "nobody seated yet");
        assert!(
            may_change_round(host, true, false),
            "the host between rounds"
        );
        assert!(!may_change_round(host, true, true), "not while it runs");
        assert!(!may_change_round(guest, true, false), "not a guest");
    }

    #[test]
    fn each_role_runs_only_its_own_commands() {
        use RemoteRole::{Full, Game, Guest, Room, Show};
        let game = RemoteCommand::GameInput {
            steer: Some(1.0),
            pointer_x: None,
            launch: false,
            restart: false,
            steer_y: None,
            pointer_y: None,
            seat_id: None,
            seq: None,
            heartbeat: false,
            is_full: true,
        };
        let notify = RemoteCommand::Notify {
            topic: "alert".into(),
            title: "Door".into(),
            body: String::new(),
            color: None,
            written: true,
        };
        let table: [(RemoteCommand, &[RemoteRole]); 17] = [
            (RemoteCommand::CueGo(None), &[Full, Show]),
            (
                RemoteCommand::CueExpect {
                    back: true,
                    expect: "c1".into(),
                    skips: false,
                },
                &[Full, Show],
            ),
            (RemoteCommand::CueStop, &[Full, Show]),
            (notify, &[Full, Room]),
            (RemoteCommand::RoomLightLux(300.0), &[Full, Room]),
            (RemoteCommand::AmbientStylePack(None), &[Full, Room]),
            (
                RemoteCommand::MemoryPinAdd {
                    surface: "wall".into(),
                    text: "Keys".into(),
                    zone: None,
                    timer_minutes: None,
                },
                &[Full, Room],
            ),
            (
                RemoteCommand::MemoryPinDismiss { id: "p1".into() },
                &[Full, Room],
            ),
            (
                RemoteCommand::InboundHook {
                    hook_id: "arrived".into(),
                    secret: None,
                    payload_json: "{}".into(),
                },
                &[Full],
            ),
            (
                RemoteCommand::RoomEdge {
                    projector: "left".into(),
                    id: "ledge-1".into(),
                    on: true,
                },
                &[Full, Room],
            ),
            (
                RemoteCommand::Companion(lumap_core::companion::CompanionCommand::ClearDeadZones),
                &[Full, Room],
            ),
            (game, &[Full, Guest, Game]),
            (RemoteCommand::AssistantAsk("hi".into()), &[Full]),
            (
                RemoteCommand::AssistantApprove {
                    id: "a".into(),
                    allow: true,
                },
                &[Full],
            ),
            (RemoteCommand::AssistantStop, &[Full]),
            (RemoteCommand::AssistantUndo, &[Full]),
            (
                RemoteCommand::SaveAtmosphere {
                    name: "Cozy".into(),
                },
                &[Full, Room],
            ),
        ];
        for (command, allowed) in &table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.permits(command),
                    allowed.contains(&role),
                    "{role:?} {command:?}"
                );
            }
        }
    }

    #[test]
    fn phone_pointer_and_cast_role_permissions_hold() {
        use RemoteRole::{Full, Game, Guest, Room};
        let table = [
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 1,
                    mode: crate::web::wire::PhonePointerMode::Gyro,
                    dx: Some(0.01),
                    dy: Some(-0.02),
                    abs_x: None,
                    abs_y: None,
                    active: true,
                    locked_beam: false,
                    grab: None,
                    recenter: false,
                    sleep: false,
                    action: None,
                }),
                &[Full, Room, Guest, Game][..],
            ),
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 3,
                    mode: crate::web::wire::PhonePointerMode::Touchpad,
                    dx: None,
                    dy: None,
                    abs_x: Some(0.3),
                    abs_y: Some(0.4),
                    active: true,
                    locked_beam: false,
                    grab: None,
                    recenter: false,
                    sleep: false,
                    action: Some(PhonePointerAction::Select),
                }),
                &[Full, Room][..],
            ),
            (
                RemoteCommand::PhonePointer(crate::web::wire::PhonePointerInput {
                    owner: "seat:a".into(),
                    client_id: "p1".into(),
                    seq: 2,
                    mode: crate::web::wire::PhonePointerMode::Touchpad,
                    dx: None,
                    dy: None,
                    abs_x: None,
                    abs_y: None,
                    active: true,
                    locked_beam: false,
                    grab: Some(true),
                    recenter: false,
                    sleep: false,
                    action: Some(PhonePointerAction::Menu),
                }),
                &[Full, Room][..],
            ),
            (
                RemoteCommand::Cast(crate::web::cast::CastRouteAction::UndoCast {
                    cast_id: "cast-1".into(),
                }),
                &[Full, Room][..],
            ),
        ];
        for (command, allowed) in &table {
            for role in RemoteRole::ALL {
                assert_eq!(
                    role.permits(command),
                    allowed.contains(&role),
                    "{role:?} {command:?}"
                );
            }
        }
    }

    #[test]
    fn scoped_roles_read_only_what_is_listed() {
        for role in RemoteRole::ALL {
            assert!(role.may_read("/api/state") && role.may_read("/api/v1/events"));
            assert_eq!(
                role.may_read("/api/companion/view.png"),
                role.runs_the_room()
            );
            assert_eq!(role.may_read("/api/companion/zones"), role.runs_the_room());
            assert_eq!(role.may_read("/api/pins"), role.runs_the_room());
            assert_eq!(role.may_read("/remote/assistant"), role == RemoteRole::Full);
            assert_eq!(role.may_read("/api/anything-new"), role == RemoteRole::Full);
        }
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn guest_phones_get_first_group_only_and_wait_twenty_seconds_each() {
        use lumap_core::companion::CompanionMood;
        let mood_cmd = Command::CompanionMood {
            mood: CompanionMood::Happy,
        };
        let stop_cmd = Command::StopShow;
        let scan_cmd = Command::ScanAll;

        assert!(!RemoteRole::Guest.permits_companion_command(&mood_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&stop_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&scan_cmd));
        assert_eq!(
            RemoteRole::Guest.companion_access(),
            CompanionLinkAccess::AnswerOnly
        );
        assert_eq!(
            RemoteRole::Full.companion_access(),
            CompanionLinkAccess::AskAndAct
        );
        assert_eq!(
            RemoteRole::Room.companion_access(),
            CompanionLinkAccess::AskAndAct
        );
        assert_eq!(
            RemoteRole::Show.companion_access(),
            CompanionLinkAccess::Refused
        );
        assert_eq!(
            RemoteRole::Game.companion_access(),
            CompanionLinkAccess::Refused
        );
        // Every Command is refused to Guest (guests are answer-only).
        for cmd in lumap_core::command::command_examples() {
            assert!(
                !RemoteRole::Guest.permits_companion_command(&cmd),
                "Guest must be refused command {cmd:?}"
            );
        }
        assert!(RemoteRole::Room.permits_companion_command(&stop_cmd));
        // Saving writes the show's file, which is never the companion's.
        assert!(!RemoteRole::Room.permits_companion_command(&Command::Save));
        assert!(!RemoteRole::Room.permits_companion_command(&scan_cmd));
        assert!(!RemoteRole::Game.permits_companion_command(&mood_cmd));

        // Guest tells are passed through so the session returns a plain-word Err(why)
        // for anything that changes the room or makes sound (never silently accepted).
        assert!(RemoteRole::Guest.permits(&RemoteCommand::CompanionTell("what time is it".into())));
        assert!(RemoteRole::Guest.permits(&RemoteCommand::CompanionTell(
            "put a globe on the shelf".into()
        )));

        let tell = RemoteCommand::CompanionTell("dimmer".into());
        for (role, asker) in [
            (RemoteRole::Full, CompanionAsker::Phone),
            (RemoteRole::Room, CompanionAsker::Phone),
            (RemoteRole::Guest, CompanionAsker::GuestPhone),
            (RemoteRole::Game, CompanionAsker::GuestPhone),
        ] {
            let wrapped = role.asked(Some("phone-1".into()), tell.clone());
            assert_eq!(
                wrapped,
                RemoteCommand::Asked {
                    asker,
                    who: Some("phone-1".into()),
                    command: Box::new(tell.clone()),
                }
            );
            assert_eq!(role.permits(&wrapped), role.permits(&tell), "{role:?}");
        }
        assert_eq!(
            RemoteRole::Full.asked(None, RemoteCommand::CueStop),
            RemoteCommand::CueStop
        );
        // Without a paired phone a full or room token is an outside AI; a guest stays a guest.
        for (role, asker) in [
            (RemoteRole::Full, CompanionAsker::OutsideAi),
            (RemoteRole::Room, CompanionAsker::OutsideAi),
            (RemoteRole::Guest, CompanionAsker::GuestPhone),
        ] {
            assert_eq!(
                role.asked(None, tell.clone()),
                RemoteCommand::Asked {
                    asker,
                    who: None,
                    command: Box::new(tell.clone()),
                },
                "{role:?}"
            );
        }

        let mut gate = GuestChangeGate;
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-a", &mood_cmd, 100.0)
            .is_err());
        assert!(gate
            .allow_command(RemoteRole::Room, "room-a", &mood_cmd, 100.0)
            .is_ok());

        // /api/keyboard targeting the companion wraps sender identity just like /api/companion/tell.
        let state = super::super::RemoteState::default();
        let kb = r#"{"target_kind":"companion","text":"yes"}"#;
        let unpaired =
            RemoteRole::Room.parse_request_from(None, "POST", "/api/keyboard", kb, &state);
        assert!(matches!(
            unpaired.commands.as_slice(),
            [RemoteCommand::Asked {
                asker: CompanionAsker::OutsideAi,
                who: None,
                ..
            }]
        ));
        let paired = RemoteRole::Room.parse_request_from(
            Some("phone-r"),
            "POST",
            "/api/keyboard",
            kb,
            &state,
        );
        assert!(matches!(
            paired.commands.as_slice(),
            [RemoteCommand::Asked { asker: CompanionAsker::Phone, who: Some(w), .. }] if w == "phone-r"
        ));
    }

    #[test]
    fn a_guest_is_known_by_a_paired_phone_never_by_a_seat_code() {
        let tell = RemoteCommand::CompanionTell("dimmer".into());
        // Through the real route: a guest is known by a paired phone, never by a seat code
        // (a new tab gets a new one), so unpaired guests share one 20 seconds.
        let state = super::super::RemoteState::default();
        let body = r#"{"text":"dimmer"}"#;
        for seat in ["seat-a", "seat-b"] {
            let got = super::super::routes::parse_request_with_seat(
                RemoteRole::Guest,
                Some(seat),
                None,
                "POST",
                "/api/companion/tell",
                body,
                &state,
            );
            assert_eq!(got.status, 200, "{}", got.body);
            assert_eq!(
                got.commands,
                vec![RemoteCommand::Asked {
                    asker: CompanionAsker::GuestPhone,
                    who: None,
                    command: Box::new(tell.clone()),
                }],
                "{seat}"
            );
        }
        let paired = RemoteRole::Guest.parse_request_from(
            Some("phone-g"),
            "POST",
            "/api/companion/tell",
            body,
            &state,
        );
        assert_eq!(
            paired.commands,
            vec![RemoteCommand::Asked {
                asker: CompanionAsker::GuestPhone,
                who: Some("phone-g".into()),
                command: Box::new(tell.clone()),
            }]
        );
    }
}
