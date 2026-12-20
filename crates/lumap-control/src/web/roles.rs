//! Who a phone-remote link is for. Every link carries its own token, the server reads the role
//! from the token, and the role decides what its holder may read and change. The page hides
//! what a role cannot use, but the refusal is made here, on the server.

use super::types::PhonePointerAction;
use super::RemoteCommand;
use lumap_core::command::Command;
use lumap_core::companion::rights::{
    command_right, guest_phrase_permitted, CompanionAsker, CompanionRight, GuestCooldown,
};
use serde::{Deserialize, Serialize};

/// Room Breaker's difficulty: the one game setting a player's link may change, because the
/// person holding the phone is the one who finds the game too hard or too easy.
const GAME_DIFFICULTY: &str = "/game/difficulty";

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
    pub fn may_set(self, address: &str) -> bool {
        if address == "/screens/cover" {
            return true;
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
                address == "/show/blackout" || under(&["/ambient/", "/lightbar/", "/companion/"])
            }
            Self::Guest => address == GAME_DIFFICULTY || under(&["/lightbar/"]),
            Self::Game => address == GAME_DIFFICULTY,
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
            RemoteCommand::CueGo(_) | RemoteCommand::CueStop | RemoteCommand::PutBack => {
                self.runs_the_show()
            }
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
            RemoteCommand::CompanionTell(text) => {
                self.runs_the_room() || (self == Self::Guest && guest_phrase_permitted(text))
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
                super::trackpad_keyboard::TrackpadKeyboardCommand::ScreenCover {
                    cover: true,
                    ..
                } => true,
                super::trackpad_keyboard::TrackpadKeyboardCommand::ScreenCover {
                    cover: false,
                    ..
                }
                | super::trackpad_keyboard::TrackpadKeyboardCommand::SetRemoteScreenPreview(_)
                | super::trackpad_keyboard::TrackpadKeyboardCommand::Trackpad(_) => {
                    self == Self::Full
                }
                super::trackpad_keyboard::TrackpadKeyboardCommand::Keyboard { .. } => {
                    self.runs_the_room()
                }
            },
            RemoteCommand::PhonePointer(p) => {
                self.runs_the_room()
                    || (self.plays()
                        && p.grab.is_none()
                        && matches!(
                            p.action,
                            None | Some(PhonePointerAction::Select | PhonePointerAction::Recenter)
                        ))
            }
            RemoteCommand::InboundHook { .. }
            | RemoteCommand::AssistantAsk(_)
            | RemoteCommand::AssistantApprove { .. }
            | RemoteCommand::AssistantStop
            | RemoteCommand::AssistantUndo
            | RemoteCommand::Bus(_)
            | RemoteCommand::BusCall(_)
            | RemoteCommand::Preview(_) => self == Self::Full,
            RemoteCommand::Tracked { command, .. } | RemoteCommand::Asked { command, .. } => {
                self.permits(command)
            }
        }
    }

    /// Wraps a companion request this role sent in [`RemoteCommand::Asked`], naming who asked so
    /// the companion's rights apply to them; anything else is returned as it is. A role that
    /// cannot ask the companion is named as a guest's phone, the least trusted asker.
    #[must_use]
    pub fn asked(self, who: Option<String>, command: RemoteCommand) -> RemoteCommand {
        match command {
            RemoteCommand::Companion(_) | RemoteCommand::CompanionTell(_) => RemoteCommand::Asked {
                asker: self.companion_asker().unwrap_or(CompanionAsker::GuestPhone),
                who,
                command: Box::new(command),
            },
            other => other,
        }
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

    /// The game pad.
    #[must_use]
    pub const fn plays(self) -> bool {
        matches!(self, Self::Full | Self::Guest | Self::Game)
    }

    /// Attribution used when this phone role sends a request to the companion.
    #[must_use]
    pub const fn companion_asker(self) -> Option<CompanionAsker> {
        match self {
            Self::Full | Self::Room => Some(CompanionAsker::Phone),
            Self::Guest => Some(CompanionAsker::GuestPhone),
            Self::Show | Self::Game => None,
        }
    }

    /// Whether `self` may ask the companion to execute `cmd` under the shared rights table.
    ///
    /// Guests may ask for the first group (`DoesIt`) only; `Show` and `Game` may not ask the
    /// companion at all.
    #[must_use]
    pub fn permits_companion_command(self, cmd: &Command) -> bool {
        let right = command_right(cmd);
        match self {
            Self::Full | Self::Room => right != CompanionRight::Never,
            Self::Guest => right.guest_allowed(),
            Self::Show | Self::Game => false,
        }
    }
}

/// Enforces guest phone companion rights (first group only, at most one change per 20 s each).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GuestChangeGate {
    cooldown: GuestCooldown,
}

impl GuestChangeGate {
    /// Checks whether `role` (identified by `guest_id`) may perform `cmd` at `now_secs`.
    pub fn allow_command(
        &mut self,
        role: RemoteRole,
        guest_id: &str,
        cmd: &Command,
        now_secs: f64,
    ) -> Result<(), String> {
        if !role.permits_companion_command(cmd) {
            return Err("This phone link is not allowed to do that.".into());
        }
        if role == RemoteRole::Guest {
            self.cooldown
                .check_and_record(guest_id, now_secs)
                .map_err(|wait| {
                    format!(
                        "Guests may ask for one change every 20 seconds (wait {:.0} s).",
                        wait.ceil()
                    )
                })?;
        }
        Ok(())
    }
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
        let table: [(&str, &[RemoteRole]); 10] = [
            ("/show/master", &[Full, Show]),
            ("/show/blackout", &[Full, Show, Room]),
            ("/surface/wall/opacity", &[Full, Show]),
            ("/output/left/brightness", &[Full, Show]),
            ("/record/active", &[Full, Show]),
            ("/ambient/level", &[Full, Room]),
            ("/companion/enabled", &[Full, Room]),
            ("/lightbar/rgb", &[Full, Room, Guest]),
            ("/game/vibration", &[Full]),
            ("/game/difficulty", &[Full, Guest, Game]),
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
        // The difficulty is the whole address, not a prefix.
        assert!(!Game.may_set("/game/difficulty/x") && !Guest.may_set("/game/vibration"));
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
        };
        let table: [(RemoteCommand, &[RemoteRole]); 16] = [
            (RemoteCommand::CueGo(None), &[Full, Show]),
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
                RemoteCommand::Cast(crate::web::cast::CastRouteAction::UndoCast),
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
    fn guest_phones_get_first_group_only_and_wait_twenty_seconds_each() {
        use lumap_core::companion::CompanionMood;
        let mood_cmd = Command::CompanionMood {
            mood: CompanionMood::Happy,
        };
        let save_cmd = Command::Save;
        let scan_cmd = Command::ScanAll;

        assert!(RemoteRole::Guest.permits_companion_command(&mood_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&save_cmd));
        assert!(!RemoteRole::Guest.permits_companion_command(&scan_cmd));
        assert!(RemoteRole::Room.permits_companion_command(&save_cmd));
        assert!(!RemoteRole::Room.permits_companion_command(&scan_cmd));
        assert!(!RemoteRole::Game.permits_companion_command(&mood_cmd));

        assert!(RemoteRole::Guest.permits(&RemoteCommand::CompanionTell(
            "put a globe on the shelf".into()
        )));
        assert!(!RemoteRole::Guest.permits(&RemoteCommand::CompanionTell("save the show".into())));
        assert!(!RemoteRole::Guest.permits(&RemoteCommand::CompanionTell("scan the room".into())));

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

        let mut gate = GuestChangeGate::default();
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-a", &mood_cmd, 100.0)
            .is_ok());
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-b", &mood_cmd, 105.0)
            .is_ok());
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-a", &mood_cmd, 115.0)
            .is_err());
        assert!(gate
            .allow_command(RemoteRole::Guest, "guest-a", &mood_cmd, 120.0)
            .is_ok());
    }
}
