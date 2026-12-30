//! Card definitions for [`super::suggest`].

use super::{
    act_opt, end_choice, trig_opt, BlankOption, BlankSpec, RoomCapabilities, SuggestionCard,
};
use crate::haptics::LampMode;
use crate::rules::presets::PresetNeed;
use crate::rules::remap::RuleTargets;
use crate::rules::{
    RuleAction, RuleEnd, RuleEndEvent, RuleTrigger, DEFAULT_FLASH_MS, DEFAULT_FLASH_RGB,
    DEFAULT_TOAST_MS,
};

pub(super) fn all_cards(caps: &RoomCapabilities, targets: &RuleTargets) -> Vec<SuggestionCard> {
    let mut cards = vec![
        sun_scene_card(caps),
        night_schedule_card(caps),
        night_standup_card(caps, targets),
        notify_wall_card(caps, targets),
        hide_surface_card(caps, targets),
        welcome_back_card(caps),
        empty_room_card(caps),
        battery_low_card(caps, targets),
        controller_button_card(caps),
        zone_cue_card(caps, targets),
        music_look_card(caps),
        wifi_lost_card(caps),
    ];
    if !targets.surfaces.is_empty() || !caps.has_smart_home {
        cards.push(smart_home_card(caps));
    }
    cards
}

fn sun_scene_card(caps: &RoomCapabilities) -> SuggestionCard {
    let mut evening_actions = vec![RuleAction::Ambient { on: true }];
    if caps.has_controller {
        evening_actions.push(RuleAction::LampMode {
            mode: LampMode::Ambient,
        });
    }
    SuggestionCard {
        id: "sun_evening".into(),
        segments: vec!["When ".into(), ", put up ".into(), String::new()],
        blanks: vec![
            BlankSpec {
                accessible_label: "When".into(),
                options: vec![
                    trig_opt(
                        "the sun sets",
                        RuleTrigger::SunEvent {
                            event: "sunset".into(),
                        },
                        60.0,
                    ),
                    trig_opt(
                        "the sun rises",
                        RuleTrigger::SunEvent {
                            event: "sunrise".into(),
                        },
                        60.0,
                    ),
                    trig_opt(
                        "evening starts",
                        RuleTrigger::DayPart {
                            part: "evening".into(),
                        },
                        60.0,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Scene to put up".into(),
                options: vec![
                    act_opt("the evening scene", evening_actions),
                    act_opt(
                        "the Calm night look",
                        vec![RuleAction::AmbientPreset {
                            preset: "Calm night".into(),
                        }],
                    ),
                    act_opt(
                        "the Warm room look",
                        vec![RuleAction::AmbientPreset {
                            preset: "Warm room".into(),
                        }],
                    ),
                ],
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "At sunrise",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::SunEvent {
                        event: "sunrise".into(),
                    },
                },
            ),
            end_choice(
                "When a show starts",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::ShowStarts,
                },
            ),
            end_choice("After 2 hours", RuleEnd::ForMinutes { minutes: 120 }),
            end_choice("Keep it until I turn it off", RuleEnd::Never),
        ],
        missing: Vec::new(),
    }
}

fn night_schedule_card(caps: &RoomCapabilities) -> SuggestionCard {
    let mut actions = vec![
        act_opt(
            "black out the room",
            vec![RuleAction::Blackout { on: true }],
        ),
        act_opt(
            "send the ambient scene away",
            vec![RuleAction::Ambient { on: false }],
        ),
    ];
    if caps.has_controller {
        actions.push(act_opt(
            "turn the controller lamp off",
            vec![RuleAction::LampMode {
                mode: LampMode::Off,
            }],
        ));
    }
    SuggestionCard {
        id: "night_schedule".into(),
        segments: vec!["Every night at ".into(), ", ".into(), String::new()],
        blanks: vec![
            BlankSpec {
                accessible_label: "Time".into(),
                options: vec![
                    trig_opt(
                        "23:00",
                        RuleTrigger::Schedule {
                            weekday: None,
                            hour: 23,
                            minute: 0,
                        },
                        60.0,
                    ),
                    trig_opt(
                        "22:00",
                        RuleTrigger::Schedule {
                            weekday: None,
                            hour: 22,
                            minute: 0,
                        },
                        60.0,
                    ),
                    trig_opt(
                        "midnight",
                        RuleTrigger::Schedule {
                            weekday: None,
                            hour: 0,
                            minute: 0,
                        },
                        60.0,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Action".into(),
                options: actions,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "At sunrise",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::SunEvent {
                        event: "sunrise".into(),
                    },
                },
            ),
            end_choice(
                "When morning starts",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::DayPart {
                        part: "morning".into(),
                    },
                },
            ),
            end_choice("After 8 hours", RuleEnd::ForMinutes { minutes: 480 }),
            end_choice("Keep it until I change it", RuleEnd::Never),
        ],
        missing: Vec::new(),
    }
}

fn night_standup_card(caps: &RoomCapabilities, targets: &RuleTargets) -> SuggestionCard {
    let mut options = vec![trig_opt(
        "",
        RuleTrigger::Presence {
            state: "greeting".into(),
        },
        15.0,
    )];
    for zone in &targets.zones {
        options.push(trig_opt(
            &format!(" in {zone}"),
            RuleTrigger::CameraZone { zone: zone.clone() },
            15.0,
        ));
    }
    SuggestionCard {
        id: crate::bedside_dock::NIGHT_STANDUP_PRESET_ID.into(),
        segments: vec![
            "When someone gets up at night".into(),
            ", light the way softly".into(),
        ],
        blanks: vec![BlankSpec {
            accessible_label: "Camera zone".into(),
            options,
        }],
        base_trigger: None,
        base_actions: Some(
            crate::bedside_dock::night_standup_path_light_preset(None)
                .rule
                .actions,
        ),
        end_choices: Vec::new(),
        missing: caps.missing_for(&[PresetNeed::Camera]),
    }
}

fn notify_wall_card(caps: &RoomCapabilities, targets: &RuleTargets) -> SuggestionCard {
    let mut actions = vec![act_opt(
        "show a notice on the wall",
        vec![RuleAction::WallToast {
            text: String::new(),
            duration_ms: DEFAULT_TOAST_MS,
        }],
    )];
    if let Some(surf) = targets.surfaces.first() {
        actions.push(act_opt(
            &format!("flash {surf}"),
            vec![RuleAction::FlashSurface {
                surface: surf.clone(),
                rgb: DEFAULT_FLASH_RGB,
                duration_ms: DEFAULT_FLASH_MS,
            }],
        ));
    }
    if caps.has_controller {
        actions.push(act_opt(
            "buzz and flash the controller",
            vec![
                RuleAction::Rumble {
                    spec: "heartbeat".into(),
                },
                RuleAction::LightbarFlash {
                    rgb: DEFAULT_FLASH_RGB,
                    duration_ms: DEFAULT_FLASH_MS,
                    blink: true,
                },
                RuleAction::WallToast {
                    text: String::new(),
                    duration_ms: DEFAULT_TOAST_MS,
                },
            ],
        ));
    }
    SuggestionCard {
        id: "notify_wall".into(),
        segments: vec!["When ".into(), " arrives, ".into(), String::new()],
        blanks: vec![
            BlankSpec {
                accessible_label: "Alert kind".into(),
                options: vec![
                    trig_opt(
                        "any alert",
                        RuleTrigger::Notification {
                            topic: String::new(),
                        },
                        1.5,
                    ),
                    trig_opt(
                        "a doorbell alert",
                        RuleTrigger::Notification {
                            topic: "doorbell".into(),
                        },
                        2.0,
                    ),
                    trig_opt(
                        "an urgent alert",
                        RuleTrigger::Notification {
                            topic: "alert".into(),
                        },
                        1.0,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Response".into(),
                options: actions,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: Vec::new(),
        missing: Vec::new(),
    }
}

fn hide_surface_card(caps: &RoomCapabilities, targets: &RuleTargets) -> SuggestionCard {
    let mut surface_opts: Vec<BlankOption> = targets
        .surfaces
        .iter()
        .take(4)
        .map(|s| {
            act_opt(
                s,
                vec![RuleAction::ShowSurface {
                    surface: s.clone(),
                    visible: false,
                }],
            )
        })
        .collect();
    if surface_opts.is_empty() {
        surface_opts.push(act_opt(
            "a surface",
            vec![RuleAction::ShowSurface {
                surface: "wall".into(),
                visible: false,
            }],
        ));
    }
    SuggestionCard {
        id: "hide_surface".into(),
        segments: vec!["When ".into(), ", hide ".into(), String::new()],
        blanks: vec![
            BlankSpec {
                accessible_label: "When".into(),
                options: vec![
                    trig_opt(
                        "the sun sets",
                        RuleTrigger::SunEvent {
                            event: "sunset".into(),
                        },
                        60.0,
                    ),
                    trig_opt(
                        "night starts",
                        RuleTrigger::DayPart {
                            part: "night".into(),
                        },
                        60.0,
                    ),
                    trig_opt(
                        "the ambient scene turns on",
                        RuleTrigger::AmbientChanged { on: true },
                        5.0,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Surface to hide".into(),
                options: surface_opts,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "At sunrise",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::SunEvent {
                        event: "sunrise".into(),
                    },
                },
            ),
            end_choice(
                "When ambient turns off",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::AmbientChanged { on: false },
                },
            ),
            end_choice("After 1 hour", RuleEnd::ForMinutes { minutes: 60 }),
            end_choice("Keep it hidden", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Surface]),
    }
}

fn welcome_back_card(caps: &RoomCapabilities) -> SuggestionCard {
    let mut scene_actions = vec![RuleAction::Ambient { on: true }];
    if caps.has_pet {
        scene_actions.push(RuleAction::CreatureAct {
            creature: String::new(),
            pose: "greet".into(),
        });
    }
    SuggestionCard {
        id: "welcome_back".into(),
        segments: vec!["When someone comes in, put up ".into(), String::new()],
        blanks: vec![BlankSpec {
            accessible_label: "What to put up".into(),
            options: vec![
                act_opt("the ambient scene", scene_actions),
                act_opt(
                    "the Warm room look",
                    vec![RuleAction::AmbientPreset {
                        preset: "Warm room".into(),
                    }],
                ),
                act_opt(
                    "a welcome wall notice",
                    vec![RuleAction::WallToast {
                        text: "Welcome home".into(),
                        duration_ms: DEFAULT_TOAST_MS,
                    }],
                ),
            ],
        }],
        base_trigger: Some((RuleTrigger::RoomActive, 60.0)),
        base_actions: None,
        end_choices: vec![
            end_choice(
                "When a show starts",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::ShowStarts,
                },
            ),
            end_choice("After 30 minutes", RuleEnd::ForMinutes { minutes: 30 }),
            end_choice("Keep it on", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Camera]),
    }
}

fn empty_room_card(caps: &RoomCapabilities) -> SuggestionCard {
    SuggestionCard {
        id: "nobody_home_blackout".into(),
        segments: vec![
            "When the room is empty for ".into(),
            ", ".into(),
            String::new(),
        ],
        blanks: vec![
            BlankSpec {
                accessible_label: "Empty duration".into(),
                options: vec![
                    trig_opt("1 hour", RuleTrigger::RoomEmpty { minutes: 60 }, 60.0),
                    trig_opt("30 minutes", RuleTrigger::RoomEmpty { minutes: 30 }, 60.0),
                    trig_opt("2 hours", RuleTrigger::RoomEmpty { minutes: 120 }, 60.0),
                ],
            },
            BlankSpec {
                accessible_label: "Action".into(),
                options: vec![
                    act_opt(
                        "black out the room",
                        vec![RuleAction::Blackout { on: true }],
                    ),
                    act_opt(
                        "send the ambient scene away",
                        vec![RuleAction::Ambient { on: false }],
                    ),
                ],
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "When someone comes in",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::RoomActive,
                },
            ),
            end_choice("After 1 hour", RuleEnd::ForMinutes { minutes: 60 }),
            end_choice("Keep it until I change it", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Camera]),
    }
}

fn battery_low_card(caps: &RoomCapabilities, targets: &RuleTargets) -> SuggestionCard {
    let mut actions = vec![act_opt(
        "show a battery warning on the wall",
        vec![RuleAction::WallToast {
            text: "Battery is getting low".into(),
            duration_ms: 5000,
        }],
    )];
    if !targets.pieces.is_empty() || !targets.surfaces.is_empty() {
        actions.push(act_opt(
            "show the status panel",
            vec![RuleAction::ShowSurface {
                surface: "status".into(),
                visible: true,
            }],
        ));
    }
    SuggestionCard {
        id: "battery_low".into(),
        segments: vec![
            "When the battery drops below ".into(),
            ", ".into(),
            String::new(),
        ],
        blanks: vec![
            BlankSpec {
                accessible_label: "Battery level".into(),
                options: vec![
                    trig_opt("20 %", RuleTrigger::BatteryLow { threshold_pct: 20 }, 60.0),
                    trig_opt("15 %", RuleTrigger::BatteryLow { threshold_pct: 15 }, 60.0),
                    trig_opt("10 %", RuleTrigger::BatteryLow { threshold_pct: 10 }, 60.0),
                ],
            },
            BlankSpec {
                accessible_label: "Action".into(),
                options: actions,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "When the battery recovers",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::BatteryOk,
                },
            ),
            end_choice("Keep it shown", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Battery]),
    }
}

fn controller_button_card(caps: &RoomCapabilities) -> SuggestionCard {
    let mut actions = vec![
        act_opt(
            "put up the ambient scene",
            vec![
                RuleAction::Ambient { on: true },
                RuleAction::Rumble { spec: "tap".into() },
            ],
        ),
        act_opt(
            "black out the room",
            vec![RuleAction::Blackout { on: true }],
        ),
    ];
    if caps.has_cues {
        actions.push(act_opt(
            "start the next cue",
            vec![RuleAction::CueGo { cue: String::new() }],
        ));
    }
    SuggestionCard {
        id: "pad_ambient".into(),
        segments: vec![
            "When you press ".into(),
            " on the controller, ".into(),
            String::new(),
        ],
        blanks: vec![
            BlankSpec {
                accessible_label: "Controller button".into(),
                options: vec![
                    trig_opt(
                        "Triangle",
                        RuleTrigger::GamepadButton {
                            button: "north".into(),
                        },
                        0.5,
                    ),
                    trig_opt(
                        "Circle",
                        RuleTrigger::GamepadButton {
                            button: "east".into(),
                        },
                        0.5,
                    ),
                    trig_opt(
                        "Square",
                        RuleTrigger::GamepadButton {
                            button: "west".into(),
                        },
                        0.5,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Action".into(),
                options: actions,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice("After 15 minutes", RuleEnd::ForMinutes { minutes: 15 }),
            end_choice("Keep it until I change it", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Controller]),
    }
}

fn zone_cue_card(caps: &RoomCapabilities, targets: &RuleTargets) -> SuggestionCard {
    let mut zone_opts: Vec<BlankOption> = targets
        .zones
        .iter()
        .take(4)
        .map(|z| trig_opt(z, RuleTrigger::CameraZone { zone: z.clone() }, 3.0))
        .collect();
    if zone_opts.is_empty() {
        zone_opts.push(trig_opt(
            "a camera zone",
            RuleTrigger::CameraZone {
                zone: "zone-1".into(),
            },
            3.0,
        ));
    }
    let mut cue_opts = vec![act_opt(
        "the next cue",
        vec![RuleAction::CueGo { cue: String::new() }],
    )];
    for (cid, cname) in targets.cues.iter().take(3) {
        let label = if cname.trim().is_empty() {
            cid.clone()
        } else {
            cname.clone()
        };
        cue_opts.push(act_opt(
            &label,
            vec![RuleAction::CueGo { cue: cid.clone() }],
        ));
    }
    SuggestionCard {
        id: "zone_cue".into(),
        segments: vec![
            "When someone walks into ".into(),
            ", start ".into(),
            String::new(),
        ],
        blanks: vec![
            BlankSpec {
                accessible_label: "Camera zone".into(),
                options: zone_opts,
            },
            BlankSpec {
                accessible_label: "Cue".into(),
                options: cue_opts,
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: Vec::new(),
        missing: caps.missing_for(&[PresetNeed::CameraZone, PresetNeed::Cue]),
    }
}

fn music_look_card(caps: &RoomCapabilities) -> SuggestionCard {
    SuggestionCard {
        id: "music_look".into(),
        segments: vec!["When music ".into(), ", put up ".into(), String::new()],
        blanks: vec![
            BlankSpec {
                accessible_label: "Music state".into(),
                options: vec![
                    trig_opt(
                        "starts",
                        RuleTrigger::MusicChanged {
                            playing: Some(true),
                            song: String::new(),
                        },
                        5.0,
                    ),
                    trig_opt(
                        "stops",
                        RuleTrigger::MusicChanged {
                            playing: Some(false),
                            song: String::new(),
                        },
                        5.0,
                    ),
                ],
            },
            BlankSpec {
                accessible_label: "Look".into(),
                options: vec![
                    act_opt(
                        "the Warm room look",
                        vec![RuleAction::AmbientPreset {
                            preset: "Warm room".into(),
                        }],
                    ),
                    act_opt(
                        "the Calm night look",
                        vec![RuleAction::AmbientPreset {
                            preset: "Calm night".into(),
                        }],
                    ),
                    act_opt("the ambient scene", vec![RuleAction::Ambient { on: true }]),
                ],
            },
        ],
        base_trigger: None,
        base_actions: None,
        end_choices: vec![
            end_choice(
                "When music stops",
                RuleEnd::UntilEvent {
                    event: RuleEndEvent::MusicStops,
                },
            ),
            end_choice("Keep it on", RuleEnd::Never),
        ],
        missing: caps.missing_for(&[PresetNeed::Music]),
    }
}

fn wifi_lost_card(caps: &RoomCapabilities) -> SuggestionCard {
    let mut actions = vec![act_opt(
        "show a wall notice",
        vec![RuleAction::WallToast {
            text: "Wi-Fi is down".into(),
            duration_ms: DEFAULT_TOAST_MS,
        }],
    )];
    if caps.has_controller {
        actions.push(act_opt(
            "blink the controller light",
            vec![RuleAction::LightbarFlash {
                rgb: [245, 158, 11],
                duration_ms: 3000,
                blink: true,
            }],
        ));
    }
    SuggestionCard {
        id: "wifi_lost".into(),
        segments: vec!["When Wi-Fi drops, ".into(), String::new()],
        blanks: vec![BlankSpec {
            accessible_label: "Response".into(),
            options: actions,
        }],
        base_trigger: Some((RuleTrigger::WifiLost, 30.0)),
        base_actions: None,
        end_choices: Vec::new(),
        missing: caps.missing_for(&[PresetNeed::Wifi]),
    }
}

fn smart_home_card(caps: &RoomCapabilities) -> SuggestionCard {
    SuggestionCard {
        id: "smart_home_sunset".into(),
        segments: vec!["When ".into(), ", tell your smart home".into()],
        blanks: vec![BlankSpec {
            accessible_label: "When".into(),
            options: vec![
                trig_opt(
                    "the sun sets",
                    RuleTrigger::SunEvent {
                        event: "sunset".into(),
                    },
                    60.0,
                ),
                trig_opt(
                    "a show starts",
                    RuleTrigger::CueGo { cue: String::new() },
                    10.0,
                ),
            ],
        }],
        base_trigger: None,
        base_actions: Some(vec![RuleAction::CallWebhook {
            target_id: String::new(),
            service: "light.turn_off".into(),
            payload_json: "{}".into(),
        }]),
        end_choices: Vec::new(),
        missing: caps.missing_for(&[PresetNeed::SmartHome]),
    }
}
