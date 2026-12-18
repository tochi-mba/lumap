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
