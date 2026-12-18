use super::{
    LampMode, Rule, RuleAction, RuleCondition, RuleEnd, RuleEndEvent, RuleTrigger,
    DEFAULT_FLASH_MS, DEFAULT_FLASH_RGB, DEFAULT_TOAST_MS,
};

fn notify_preset(
    id: &str,
    name: &str,
    topic: &str,
    spec: &str,
    rgb: [u8; 3],
    flash_ms: u32,
    toast_ms: u32,
    cooldown_seconds: f64,
) -> Rule {
    Rule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        trigger: RuleTrigger::Notification {
            topic: topic.into(),
        },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![
            RuleAction::Rumble { spec: spec.into() },
            RuleAction::LightbarFlash {
                rgb,
                duration_ms: flash_ms,
                blink: true,
            },
            RuleAction::WallToast {
                text: String::new(),
                duration_ms: toast_ms,
            },
        ],
        cooldown_seconds,
    }
}

fn starter(
    id: &str,
    name: &str,
    trigger: RuleTrigger,
    actions: Vec<RuleAction>,
    cooldown: f64,
) -> Rule {
    Rule {
        id: id.into(),
        name: name.into(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        run_during_show: false,
        actions,
        cooldown_seconds: cooldown,
    }
}

fn room_starters() -> Vec<Rule> {
    vec![
        starter(
            "sunset_evening",
            "Sunset -> Evening scene",
            RuleTrigger::SunEvent {
                event: "sunset".into(),
            },
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::LampMode {
                    mode: LampMode::Ambient,
                },
            ],
            60.0,
        ),
        starter(
            "messages_hallway",
            "Messages -> Flash hallway",
            RuleTrigger::Notification {
                topic: "messages".into(),
            },
            vec![
                RuleAction::FlashSurface {
                    surface: "hallway".into(),
                    rgb: DEFAULT_FLASH_RGB,
                    duration_ms: DEFAULT_FLASH_MS,
                },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            2.0,
        ),
        starter(
            "battery_low_status",
            "Battery low -> Status panel",
            RuleTrigger::BatteryLow { threshold_pct: 20 },
            vec![RuleAction::ShowSurface {
                surface: "status".into(),
                visible: true,
            }],
            60.0,
        ),
        Rule {
            id: "nobody_home_blackout".into(),
            name: "Nobody home 1h -> Blackout".into(),
            enabled: true,
            trigger: RuleTrigger::RoomEmpty { minutes: 60 },
            conditions: vec![RuleCondition::Until {
                end: RuleEnd::UntilEvent {
                    event: RuleEndEvent::RoomActive,
                },
            }],
            run_during_show: false,
            actions: vec![RuleAction::Blackout { on: true }],
            cooldown_seconds: 60.0,
        },
        starter(
            "friday_night_mix",
            "Friday 9 pm -> Start mix",
            RuleTrigger::Schedule {
                weekday: Some("Friday".into()),
                hour: 21,
                minute: 0,
            },
            vec![RuleAction::CueGo { cue: "mix".into() }],
            60.0,
        ),
        starter(
            "welcome_back",
            "Someone comes in -> Welcome",
            RuleTrigger::RoomActive,
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::CreatureAct {
                    creature: String::new(),
                    pose: "greet".into(),
                },
            ],
            60.0,
        ),
        starter(
            "wifi_lost_toast",
            "Wi-Fi lost -> Wall notice",
            RuleTrigger::WifiLost,
            vec![RuleAction::WallToast {
                text: "Wi-Fi is down".into(),
                duration_ms: DEFAULT_TOAST_MS,
            }],
            30.0,
        ),
        crate::bedside_dock::night_standup_path_light_preset(None).rule,
    ]
}

fn control_starters() -> Vec<Rule> {
    vec![
        notify_preset(
            "notification_rumble",
            "Notification -> Rumble & Glow",
            "*",
            "heartbeat",
            DEFAULT_FLASH_RGB,
            DEFAULT_FLASH_MS,
            DEFAULT_TOAST_MS,
            1.5,
        ),
        notify_preset(
            "urgent_alert",
            "Urgent Alert -> Loud Buzz",
            "alert",
            "1.0,1.0,900,12",
            [239, 68, 68],
            3500,
            5000,
            1.0,
        ),
        notify_preset(
            "doorbell",
            "Doorbell -> Double Tap & Gold",
            "doorbell",
            "door",
            [250, 204, 21],
            3000,
            4500,
            2.0,
        ),
        starter(
            "evening_lamp",
            "Evening -> Ambient Lamp",
            RuleTrigger::DayPart {
                part: "evening".into(),
            },
            vec![
                RuleAction::LampMode {
                    mode: LampMode::Ambient,
                },
                RuleAction::Ambient { on: true },
            ],
            5.0,
        ),
        starter(
            "pad_ambient",
            "Triangle -> Ambient + Tap",
            RuleTrigger::GamepadButton {
                button: "north".into(),
            },
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            0.5,
        ),
        starter(
            "zone_cue",
            "Camera Zone -> Cue GO + Tap",
            RuleTrigger::CameraZone {
                zone: "zone-1".into(),
            },
            vec![
                RuleAction::CueGo { cue: String::new() },
                RuleAction::Rumble { spec: "tap".into() },
            ],
            3.0,
        ),
    ]
}

impl Rule {
    /// Built-in starter recipes covering the room automations (sun, clock, battery, Wi-Fi,
    /// the empty and the returning room) plus notifications, pad, and camera.
    #[must_use]
    pub fn presets() -> Vec<Self> {
        let mut out = room_starters();
        out.extend(control_starters());
        out
    }

    /// Looks up one built-in recipe by id (case-insensitive).
    #[must_use]
    pub fn preset(id: &str) -> Option<Self> {
        let key = id.trim();
        Self::presets()
            .into_iter()
            .find(|r| r.id.eq_ignore_ascii_case(key))
    }
}

/// Hardware or show feature a starter recipe needs before it can run in this room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PresetNeed {
    /// A camera set up or reporting movement.
    Camera,
    /// At least one drawn camera motion zone.
    CameraZone,
    /// A laptop or linked phone battery reading.
    Battery,
    /// Wi-Fi status reporting.
    Wifi,
    /// A connected or assigned game controller.
    Controller,
    /// At least one mapped wall surface.
    Surface,
    /// At least one show cue.
    Cue,
    /// Music playback or a show soundtrack.
    Music,
    /// At least one smart home target or webhook.
    SmartHome,
}

impl PresetNeed {
    /// Plain-English description of what is lacking when this need is unmet.
    #[must_use]
    pub const fn lacking_label(self) -> &'static str {
        match self {
            Self::Camera => "a camera",
            Self::CameraZone => "a camera motion zone",
            Self::Battery => "a laptop or phone battery",
            Self::Wifi => "Wi-Fi status",
            Self::Controller => "a game controller",
            Self::Surface => "a mapped surface",
            Self::Cue => "at least one cue",
            Self::Music => "music or a soundtrack",
            Self::SmartHome => "a smart home target",
        }
    }
}

/// Plain-English metadata and room requirements for a starter recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PresetMeta {
    /// Preset id matching [`Rule::preset`].
    pub id: &'static str,
    /// Plain-English sentence without arrows or technical jargon.
    pub sentence: &'static str,
    /// Room features needed for this recipe to work here.
    pub needs: &'static [PresetNeed],
    /// True when the recipe's effect stays on and should ask when it ends.
    pub lasts: bool,
}

/// Plain-English sentences and capability needs for built-in starter recipes.
pub const PRESET_META: &[PresetMeta] = &[
    PresetMeta {
        id: "sunset_evening",
        sentence: "When the sun sets, put up the evening scene",
        needs: &[],
        lasts: true,
    },
    PresetMeta {
        id: "evening_lamp",
        sentence: "When evening starts, set the controller lamp to ambient",
        needs: &[PresetNeed::Controller],
        lasts: true,
    },
    PresetMeta {
        id: "friday_night_mix",
        sentence: "Every Friday at 21:00, start the mix cue",
        needs: &[PresetNeed::Cue],
        lasts: false,
    },
    PresetMeta {
        id: "nobody_home_blackout",
        sentence: "When the room is empty for 1 hour, black out the room",
        needs: &[PresetNeed::Camera],
        lasts: true,
    },
    PresetMeta {
        id: "welcome_back",
        sentence: "When someone comes in, put up the ambient scene",
        needs: &[PresetNeed::Camera],
        lasts: true,
    },
    PresetMeta {
        id: "zone_cue",
        sentence: "When someone walks into a camera zone, start a cue",
        needs: &[PresetNeed::CameraZone, PresetNeed::Cue],
        lasts: false,
    },
    PresetMeta {
        id: "notification_rumble",
        sentence: "When any alert arrives, buzz and flash the controller",
        needs: &[PresetNeed::Controller],
        lasts: false,
    },
    PresetMeta {
        id: "urgent_alert",
        sentence: "When an urgent alert arrives, buzz the controller strongly",
        needs: &[PresetNeed::Controller],
        lasts: false,
    },
    PresetMeta {
        id: "doorbell",
        sentence: "When a doorbell alert arrives, double-tap the controller in gold",
        needs: &[PresetNeed::Controller],
        lasts: false,
    },
    PresetMeta {
        id: "messages_hallway",
        sentence: "When a message arrives, flash the hallway surface",
        needs: &[PresetNeed::Surface],
        lasts: false,
    },
    PresetMeta {
        id: "battery_low_status",
        sentence: "When the battery drops below 20 %, show a warning on the wall",
        needs: &[PresetNeed::Battery],
        lasts: false,
    },
    PresetMeta {
        id: "wifi_lost_toast",
        sentence: "When Wi-Fi drops, show a wall notice",
        needs: &[PresetNeed::Wifi],
        lasts: false,
    },
    PresetMeta {
        id: "pad_ambient",
        sentence: "When you press Triangle on the controller, put up the ambient scene",
        needs: &[PresetNeed::Controller],
        lasts: true,
    },
    PresetMeta {
        id: "night_standup_path_light",
        sentence: "When someone stands up at night, gently light the floor path",
        needs: &[PresetNeed::Camera],
        lasts: false,
    },
];

/// Looks up the plain-English metadata for preset `id`.
#[must_use]
pub fn preset_meta(id: &str) -> Option<&'static PresetMeta> {
    let key = id.trim();
    PRESET_META.iter().find(|m| m.id.eq_ignore_ascii_case(key))
}
