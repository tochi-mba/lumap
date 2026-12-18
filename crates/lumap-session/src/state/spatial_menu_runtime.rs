//! Pure deterministic runtime state machine for contextual wall menus and unified wall buttons.

use lumap_core::haptics::RumblePulse;
use lumap_core::rules::RuleAction;
use lumap_core::spatial_menu::{
    actions_for_target, compute_menu_layout, compute_menu_layout_for_actions,
    gamepad_stick_to_screen, hit_test_menu_layout, hit_test_wall_buttons, resolve_modality,
    select_radial_slice_stick, ControllerGlyphStyle, DwellConfig, DwellStepInput, DwellTimer,
    GamepadButtonId, HandSelectMode, InputModality, InputOwner, LayoutInput, MenuActionItem,
    MenuActionKind, MenuAnimState, MenuLayout, MenuTargetKind, SpatialMenuBindings,
    SpatialMenuConfig, WallButton, WallButtonsConfig, DEFAULT_HAND_GRACE_MS,
    POST_CLICK_COOLDOWN_MS,
};
use lumap_core::widget_controls::{WallTransportHud, WidgetActionKind, WidgetControlDeck};
use lumap_sources::live_input::gamepad::{apply_deadzone, GamepadButtons, GamepadState};

const QUICK_PIN_DEFAULT_TEXT: &str = "Quick note";
const SNOOZE_15M_SECS: u64 = 900;

/// Semantic side effect emitted by [`SpatialMenuRuntime`] and applied onto [`super::Editor`].
#[derive(Debug, Clone, PartialEq)]
pub enum SpatialMenuEffect {
    /// Snoozed a spatial memory pin timer by `added_secs`.
    SnoozedPin {
        /// Memory pin id.
        id: String,
        /// Seconds added (`900` for 15 minutes).
        added_secs: u64,
    },
    /// Moved a pin, follower, or ambient piece onto `to_surface`.
    MovedItemToSurface {
        /// Target descriptor.
        target: MenuTargetKind,
        /// Original surface id.
        from_surface: String,
        /// Destination surface id.
        to_surface: String,
    },
    /// Toggled a wake zone gate on a spatial memory pin.
    ToggledPinZone {
        /// Memory pin id.
        id: String,
        /// Resulting optional wake zone id.
        zone: Option<String>,
    },
    /// Marked a spatial memory pin as done / dismissed.
    DismissedPin {
        /// Memory pin id.
        id: String,
    },
    /// Dropped a new quick template memory pin at a wall spot.
    CreatedQuickPin {
        /// Resulting pin id.
        id: String,
        /// Surface id.
        surface_id: String,
        /// Anchor on surface.
        anchor: [f32; 2],
        /// Pin note text.
        text: String,
    },
    /// Pinned or unpinned a follower slot in place.
    ToggledFollowerPin {
        /// Follower slot id.
        id: String,
        /// New pinned state.
        pinned: bool,
    },
    /// Showed or hid an ambient piece.
    ToggledPieceVisibility {
        /// Piece id.
        id: String,
        /// New visible state.
        visible: bool,
    },
    /// Saved current room scene snapshot as an atmosphere note.
    SavedAtmosphere,
    /// Toggled Evening Wind-Down.
    ToggledWindDown {
        /// Resulting wind-down state.
        enabled: bool,
    },
    /// Toggled Focus mode.
    ToggledFocus {
        /// Resulting focus state.
        enabled: bool,
    },
    /// Fired an interactive [`WallButton`]'s automation action.
    FiredWallButton {
        /// Button id.
        id: String,
        /// Button label.
        label: String,
        /// Action executed.
        action: RuleAction,
    },
    /// Requested handing off an item to room grab-and-move.
    StartedGrab {
        /// Target item id.
        target_id: String,
    },
    /// Executed a widget/media-specific semantic control action.
    WidgetAction {
        /// Target item descriptor.
        target: MenuTargetKind,
        /// Semantic widget action kind.
        action: WidgetActionKind,
    },
    /// Closed the contextual menu.
    ClosedMenu,
    /// Emitted a named sound cue (`"menu_open"`, `"menu_hover"`, `"menu_confirm"`, `"menu_cancel"`, `"wall_button_press"`).
    SoundCue {
        /// Sound cue identifier.
        event: &'static str,
    },
    /// Requested a controller haptic pulse.
    HapticPulse(RumblePulse),
}

/// Per-frame hardware/bridge inputs fed into [`SpatialMenuRuntime::step`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpatialMenuTickInput {
    /// Elapsed milliseconds since the previous tick.
    pub dt_ms: u32,
    /// Current session clock in seconds.
    pub now_s: f64,
    /// Hand tracking cursor `(room_xy, pinch_or_fist, hand_present)`.
    pub hand: Option<([f64; 2], bool, bool)>,
    /// Gyroscope pointer `(room_xy, trigger_down, recenter_pressed)`.
    pub gyro: Option<([f64; 2], bool, bool)>,
    /// Primary connected gamepad state.
    pub gamepad: Option<GamepadState>,
    /// Normalised `[0..1]` laser/torch spot on the wall.
    pub laser_spot: Option<[f64; 2]>,
    /// Inbound `/lumap/bridge/touch/<id>` tap identifier.
    pub bridge_touch_id: Option<String>,
    /// Explicit contextual target to open on this tick.
    pub open_target: Option<MenuTargetKind>,
    /// Explicit request to close any open contextual menu.
    pub request_close: bool,
}

/// Live UI & renderer snapshot of the contextual wall menu and wall buttons.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpatialMenuSnapshot {
    /// Whether **"Wall controls & menus"** is enabled.
    pub enabled: bool,
    /// True when auto-paused because a live Cue show or wall game has the room.
    pub paused_for_show: bool,
    /// True while a contextual menu is open on the wall.
    pub menu_open: bool,
    /// Plain-English status pill text.
    pub pill_text: String,
    /// Active input modality driving the layout.
    pub active_modality: InputModality,
    /// Active target item, if open.
    pub target: Option<MenuTargetKind>,
    /// Computed menu layout, if open.
    pub layout: Option<MenuLayout>,
    /// Deterministic animation state.
    pub anim: MenuAnimState,
    /// Currently hovered slice/tile index.
    pub hovered_index: Option<usize>,
    /// Circular dwell ring progress (`0.0..=1.0`).
    pub dwell_progress: f32,
    /// True when active dwell target is destructive (`1.5x` safety hold).
    pub dwell_destructive: bool,
    /// Currently dwelling interactive wall button `(id, progress 0..=1)`.
    pub wall_button_dwell: Option<(String, f32)>,
    /// True when Focus mode was toggled on from the wall menu.
    pub focus_active: bool,
    /// Detected hardware controller glyph family.
    pub detected_glyph_style: ControllerGlyphStyle,
    /// Active item-specific control deck, if menu is open.
    pub active_deck: Option<WidgetControlDeck>,
    /// True while viewing the `Arrange...` sub-ring.
    pub arrange_submenu: bool,
    /// Active 1.5 s calm on-wall transport status pill, if any.
    pub transport_hud: Option<WallTransportHud>,
}

/// Pure deterministic runtime controller for contextual menus and unified wall button dwell.
#[derive(Debug, Clone, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct SpatialMenuRuntime {
    /// True while a contextual wall menu is open.
    pub menu_open: bool,
    /// Selected menu target when open.
    pub target: Option<MenuTargetKind>,
    /// Most recently active hardware modality.
    pub last_modality: Option<InputModality>,
    /// Currently highlighted tile index.
    pub hovered_index: Option<usize>,
    /// Menu dwell & anti-double-click state machine.
    pub dwell: DwellTimer,
    /// Latest menu dwell ring progress (`0.0..=1.0`).
    pub dwell_progress: f32,
    /// Wall button dwell & anti-bounce cooldown state machine.
    pub wall_dwell: DwellTimer,
    /// Currently hovered wall button index.
    pub wall_hover_idx: Option<usize>,
    /// Latest wall button dwell progress (`0.0..=1.0`).
    pub wall_dwell_progress: f32,
    /// Deterministic animation state.
    pub anim: MenuAnimState,
    /// Previous gyro menu center for smooth `FollowPointer` gliding.
    pub prev_menu_center: Option<[f32; 2]>,
    /// Latest pointer `[x, y]` in `[0..1]`.
    pub last_pointer: Option<[f32; 2]>,
    /// True when Focus mode is active.
    pub focus_active: bool,
    /// True while paused for a show or wall game.
    pub paused_for_show: bool,
    /// Item-specific semantic control deck for the active menu target.
    pub active_deck: Option<WidgetControlDeck>,
    /// True when browsing the `Arrange...` sub-ring.
    pub arrange_submenu: bool,
    /// Active 1.5 s on-wall transport HUD status pill.
    pub transport_hud: Option<WallTransportHud>,
    prev_buttons: GamepadButtons,
    prev_stick_active: bool,
    prev_gyro_trigger: bool,
    prev_hand_pinch: bool,
    prev_recenter: bool,
    last_target_cursor: usize,
}

impl SpatialMenuRuntime {
    /// Creates an idle [`SpatialMenuRuntime`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances contextual menus and unified wall buttons by one tick.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub fn step(
        &mut self,
        cfg: &SpatialMenuConfig,
        buttons_cfg: &WallButtonsConfig,
        surface_rects: &[(String, [f32; 4])],
        targets: &[MenuTargetKind],
        paused_for_show: bool,
        night_calm: bool,
        _detected_glyph: ControllerGlyphStyle,
        input: &SpatialMenuTickInput,
    ) -> Vec<SpatialMenuEffect> {
        let cfg = cfg.sanitised();
        let buttons_cfg = buttons_cfg.sanitised();
        let mut effects = Vec::new();
        self.paused_for_show = paused_for_show;
        let dt_s = input.dt_ms as f32 / 1000.0;
        if let Some(hud) = &mut self.transport_hud {
            if !hud.step(dt_s) {
                self.transport_hud = None;
            }
        }

        if !cfg.enabled || paused_for_show {
            if self.menu_open {
                self.close_menu(&cfg, false, &mut effects);
            }
            self.dwell.clear_hover();
            self.dwell_progress = 0.0;
            self.wall_dwell.clear_hover();
            self.wall_hover_idx = None;
            self.wall_dwell_progress = 0.0;
            self.anim.open = false;
            self.anim.advance(
                input.dt_ms as f32 / 1000.0,
                lumap_core::spatial_menu::MenuAnimInput {
                    style: cfg.animation,
                    calm: cfg.reduced_motion || night_calm,
                    hovered: false,
                    clicked: false,
                },
            );
            return effects;
        }

        self.step_wall_buttons(&cfg, &buttons_cfg, surface_rects, input, &mut effects);

        let pad = input.gamepad.unwrap_or_default();
        let pad_edges = PadEdges::sample(pad, self.prev_buttons, &cfg.bindings);
        self.prev_buttons = if pad.connected {
            pad.buttons
        } else {
            GamepadButtons::default()
        };

        let gyro_trig = input.gyro.is_some_and(|(_, t, _)| t);
        let gyro_trig_rising = gyro_trig && !self.prev_gyro_trigger;
        self.prev_gyro_trigger = gyro_trig;

        let hand_pinch = input.hand.is_some_and(|(_, p, pres)| pres && p);
        let hand_pinch_rising = hand_pinch && !self.prev_hand_pinch;
        self.prev_hand_pinch = hand_pinch;

        let recenter = input.gyro.is_some_and(|(_, _, r)| r);
        let recenter_rising = recenter && !self.prev_recenter;
        self.prev_recenter = recenter;

        if let Some((_, _, true)) = input.hand {
            self.last_modality = Some(InputModality::Hand);
        } else if input.gyro.is_some() {
            self.last_modality = Some(InputModality::GyroPointer);
        } else if pad.connected
            && (pad_edges.any_pressed() || pad.left_x.hypot(pad.left_y) >= cfg.stick_deadzone)
        {
            self.last_modality = Some(InputModality::Controller);
        }

        let modality = resolve_modality(cfg.preferred_modality, self.last_modality);

        if input.request_close && self.menu_open {
            self.close_menu(&cfg, true, &mut effects);
        } else if let Some(explicit) = &input.open_target {
            self.open_menu_on(explicit.clone(), &cfg, &mut effects);
        } else if pad_edges.open && !targets.is_empty() {
            if self.menu_open {
                self.close_menu(&cfg, true, &mut effects);
            } else {
                let idx = self.last_target_cursor.min(targets.len() - 1);
                self.open_menu_on(targets[idx].clone(), &cfg, &mut effects);
            }
        }

        if self.menu_open && !targets.is_empty() && (pad_edges.prev_item || pad_edges.next_item) {
            self.last_target_cursor = if pad_edges.prev_item {
                self.last_target_cursor
                    .checked_sub(1)
                    .unwrap_or(targets.len() - 1)
            } else {
                (self.last_target_cursor + 1) % targets.len()
            };
            self.open_menu_on(targets[self.last_target_cursor].clone(), &cfg, &mut effects);
        }

        if recenter_rising && self.menu_open {
            if let Some(target) = &self.target {
                self.prev_menu_center = Some(target.anchor());
                self.dwell.clear_hover();
            }
        }

        if !self.menu_open {
            self.anim.open = false;
            self.anim.advance(
                input.dt_ms as f32 / 1000.0,
                lumap_core::spatial_menu::MenuAnimInput {
                    style: cfg.animation,
                    calm: cfg.reduced_motion || night_calm,
                    hovered: false,
                    clicked: false,
                },
            );
            return effects;
        }
        let Some(target) = self.target.clone() else {
            self.menu_open = false;
            return effects;
        };
        if pad_edges.cancel {
            self.close_menu(&cfg, true, &mut effects);
            return effects;
        }

        let pointer_pos = match modality {
            InputModality::Hand => input
                .hand
                .filter(|(_, _, p)| *p)
                .map(|(p, _, _)| [p[0] as f32, p[1] as f32]),
            InputModality::GyroPointer => input.gyro.map(|(p, _, _)| [p[0] as f32, p[1] as f32]),
            InputModality::Controller => None,
        };
        self.last_pointer = pointer_pos;

        let layout = self.layout_for_target(&target, modality, &cfg, pointer_pos);
        self.prev_menu_center = Some(layout.menu_center);

        let prev_hover = self.hovered_index;
        let (hovered_index, instant_confirm, hand_present, owner) = match modality {
            InputModality::Controller => {
                let lx = apply_deadzone(pad.left_x, cfg.stick_deadzone);
                let ly = apply_deadzone(pad.left_y, cfg.stick_deadzone);
                let stick_slice = select_radial_slice_stick(
                    gamepad_stick_to_screen(lx, ly),
                    cfg.stick_deadzone,
                    layout.tiles.len(),
                    self.hovered_index,
                );
                let stick_active = stick_slice.is_some();
                let stick_released =
                    cfg.confirm_on_stick_release && self.prev_stick_active && !stick_active;
                self.prev_stick_active = stick_active;
                let next_hover = stick_slice.or_else(|| {
                    pad_edges
                        .dpad_dir
                        .and_then(|d| select_radial_slice_stick(d, 0.1, layout.tiles.len(), None))
                        .or(self.hovered_index)
                });
                (
                    next_hover,
                    pad_edges.confirm || stick_released,
                    true,
                    Some(InputOwner {
                        modality,
                        device_id: 0,
                    }),
                )
            }
            InputModality::GyroPointer => (
                pointer_pos.and_then(|pt| hit_test_menu_layout(&layout, pt, self.hovered_index)),
                gyro_trig_rising,
                true,
                Some(InputOwner {
                    modality,
                    device_id: 0,
                }),
            ),
            InputModality::Hand => {
                let present = input.hand.is_some_and(|(_, _, p)| p);
                let hover = pointer_pos
                    .and_then(|pt| hit_test_menu_layout(&layout, pt, self.hovered_index));
                let pinch = cfg.hand_select_mode != HandSelectMode::HoverDwell && hand_pinch_rising;
                (
                    hover,
                    pinch,
                    present,
                    Some(InputOwner {
                        modality,
                        device_id: 0,
                    }),
                )
            }
        };

        if pad_edges.grab {
            self.trigger_action_by_kind(
                &target,
                MenuActionKind::MoveGrab,
                surface_rects,
                &cfg,
                &mut effects,
            );
        } else if pad_edges.quick_pin {
            self.trigger_action_by_kind(
                &target,
                MenuActionKind::DropQuickPin,
                surface_rects,
                &cfg,
                &mut effects,
            );
        }

        if hovered_index != prev_hover && hovered_index.is_some() {
            if cfg.haptics {
                effects.push(SpatialMenuEffect::HapticPulse(RumblePulse {
                    left: 0.12,
                    right: 0.25,
                    duration_ms: 28,
                    rate_hz: 0.0,
                }));
            }
            if cfg.sound_cues {
                effects.push(SpatialMenuEffect::SoundCue {
                    event: "menu_hover",
                });
            }
        }
        self.hovered_index = hovered_index;

        let hovered_destructive = hovered_index
            .and_then(|i| layout.tiles.get(i))
            .is_some_and(|t| t.action.destructive);
        let dwell_ms = match (modality, cfg.hand_select_mode) {
            (InputModality::Hand, HandSelectMode::HoverDwell | HandSelectMode::DwellOrPinch) => {
                cfg.hand_dwell_ms
            }
            _ => u32::MAX / 4,
        };
        let dwell_cfg = DwellConfig {
            dwell_ms,
            grace_ms: cfg.hand_grace_ms,
            cooldown_ms: POST_CLICK_COOLDOWN_MS,
            auto_dismiss_secs: cfg.hand_auto_dismiss_secs,
            destructive_multiplier: 1.5,
        };
        let out = self.dwell.step(
            DwellStepInput {
                dt_ms: input.dt_ms,
                hovered_index,
                hovered_destructive,
                instant_confirm,
                hand_present,
                owner,
            },
            &dwell_cfg,
        );
        self.dwell_progress = out.progress;

        let mut clicked = false;
        if let Some(idx) = out.triggered_index {
            if let Some(tile) = layout.tiles.get(idx) {
                clicked = true;
                self.fire_menu_action(&target, &tile.action, surface_rects, &cfg, &mut effects);
            }
        } else if out.auto_dismissed {
            self.close_menu(&cfg, false, &mut effects);
        }

        self.anim.open = self.menu_open;
        self.anim.advance(
            input.dt_ms as f32 / 1000.0,
            lumap_core::spatial_menu::MenuAnimInput {
                style: cfg.animation,
                calm: cfg.reduced_motion || night_calm,
                hovered: self.hovered_index.is_some(),
                clicked,
            },
        );
        effects
    }

    fn step_wall_buttons(
        &mut self,
        cfg: &SpatialMenuConfig,
        buttons_cfg: &WallButtonsConfig,
        surface_rects: &[(String, [f32; 4])],
        input: &SpatialMenuTickInput,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        if buttons_cfg.buttons.is_empty() {
            self.wall_dwell.clear_hover();
            self.wall_hover_idx = None;
            self.wall_dwell_progress = 0.0;
            return;
        }
        if let Some(touch_id) = input.bridge_touch_id.as_deref() {
            if let Some(idx) = buttons_cfg
                .buttons
                .iter()
                .position(|b| b.enabled && b.id == touch_id)
            {
                let dcfg = DwellConfig {
                    dwell_ms: buttons_cfg.buttons[idx].dwell_ms,
                    grace_ms: DEFAULT_HAND_GRACE_MS,
                    cooldown_ms: buttons_cfg.cooldown_ms,
                    auto_dismiss_secs: 60.0,
                    destructive_multiplier: 1.0,
                };
                let out = self.wall_dwell.step(
                    DwellStepInput {
                        dt_ms: input.dt_ms,
                        hovered_index: Some(idx),
                        hovered_destructive: false,
                        instant_confirm: true,
                        hand_present: true,
                        owner: Some(InputOwner {
                            modality: InputModality::Hand,
                            device_id: 255,
                        }),
                    },
                    &dcfg,
                );
                if let Some(fi) = out.triggered_index {
                    Self::emit_wall_button_fire(&buttons_cfg.buttons[fi], cfg, effects);
                }
                self.wall_hover_idx = out.active_index;
                self.wall_dwell_progress = out.progress;
                return;
            }
        }
        let (pointer, instant_confirm, owner) = if let Some((pos, pinch, true)) = input.hand {
            (
                Some([pos[0] as f32, pos[1] as f32]),
                pinch && !self.prev_hand_pinch,
                Some(InputOwner {
                    modality: InputModality::Hand,
                    device_id: 0,
                }),
            )
        } else if let Some((pos, trig, _)) = input.gyro {
            (
                Some([pos[0] as f32, pos[1] as f32]),
                trig && !self.prev_gyro_trigger,
                Some(InputOwner {
                    modality: InputModality::GyroPointer,
                    device_id: 0,
                }),
            )
        } else if let Some(pos) = input.laser_spot {
            (
                Some([pos[0] as f32, pos[1] as f32]),
                false,
                Some(InputOwner {
                    modality: InputModality::Hand,
                    device_id: 1,
                }),
            )
        } else {
            (None, false, None)
        };
        let hit_idx = pointer
            .and_then(|pt| hit_test_wall_buttons(&buttons_cfg.buttons, surface_rects, pt, 0.085));
        let dcfg = DwellConfig {
            dwell_ms: hit_idx.map_or(350, |i| buttons_cfg.buttons[i].dwell_ms),
            grace_ms: cfg.hand_grace_ms,
            cooldown_ms: buttons_cfg.cooldown_ms,
            auto_dismiss_secs: 60.0,
            destructive_multiplier: 1.0,
        };
        let out = self.wall_dwell.step(
            DwellStepInput {
                dt_ms: input.dt_ms,
                hovered_index: hit_idx,
                hovered_destructive: false,
                instant_confirm,
                hand_present: pointer.is_some(),
                owner,
            },
            &dcfg,
        );
        self.wall_hover_idx = out.active_index;
        self.wall_dwell_progress = out.progress;
        if let Some(fi) = out.triggered_index {
            if let Some(btn) = buttons_cfg.buttons.get(fi) {
                Self::emit_wall_button_fire(btn, cfg, effects);
            }
        }
    }

    fn emit_wall_button_fire(
        btn: &WallButton,
        cfg: &SpatialMenuConfig,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        effects.push(SpatialMenuEffect::FiredWallButton {
            id: btn.id.clone(),
            label: btn.label.clone(),
            action: btn.action.clone(),
        });
        if cfg.haptics {
            effects.push(SpatialMenuEffect::HapticPulse(RumblePulse {
                left: 0.25,
                right: 0.55,
                duration_ms: 55,
                rate_hz: 0.0,
            }));
        }
        if cfg.sound_cues {
            effects.push(SpatialMenuEffect::SoundCue {
                event: "wall_button_press",
            });
        }
    }

    /// Computes modality-adapted layout using the active [`WidgetControlDeck`] if matching.
    #[must_use]
    pub fn layout_for_target(
        &self,
        target: &MenuTargetKind,
        modality: InputModality,
        cfg: &SpatialMenuConfig,
        pointer_pos: Option<[f32; 2]>,
    ) -> MenuLayout {
        let input = LayoutInput {
            target,
            modality,
            config: cfg,
            pointer_pos,
            prev_menu_center: self.prev_menu_center,
            follow_lerp: 0.35,
        };
        if let Some(deck) = self
            .active_deck
            .as_ref()
            .filter(|d| target.item_id().is_some_and(|id| id == d.item_id))
        {
            let slices = if self.arrange_submenu {
                deck.arrange_slices(&cfg.bindings)
            } else if modality == InputModality::Hand {
                deck.hand_big_tiles(&cfg.bindings)
            } else {
                deck.radial_primary_slices(&cfg.bindings)
            };
            return compute_menu_layout_for_actions(&input, slices);
        }
        compute_menu_layout(&input)
    }

    fn open_menu_on(
        &mut self,
        target: MenuTargetKind,
        cfg: &SpatialMenuConfig,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        self.prev_menu_center = Some(target.anchor());
        self.target = Some(target);
        self.menu_open = true;
        self.arrange_submenu = false;
        self.hovered_index = None;
        self.dwell.clear_hover();
        self.dwell_progress = 0.0;
        self.anim.open = true;
        if cfg.haptics {
            effects.push(SpatialMenuEffect::HapticPulse(RumblePulse {
                left: 0.16,
                right: 0.30,
                duration_ms: 35,
                rate_hz: 0.0,
            }));
        }
        if cfg.sound_cues {
            effects.push(SpatialMenuEffect::SoundCue { event: "menu_open" });
        }
    }

    fn close_menu(
        &mut self,
        cfg: &SpatialMenuConfig,
        emit_cancel: bool,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        self.menu_open = false;
        self.arrange_submenu = false;
        self.active_deck = None;
        self.hovered_index = None;
        self.dwell.clear_hover();
        self.dwell_progress = 0.0;
        self.anim.open = false;
        effects.push(SpatialMenuEffect::ClosedMenu);
        if emit_cancel && cfg.sound_cues {
            effects.push(SpatialMenuEffect::SoundCue {
                event: "menu_cancel",
            });
        }
    }

    fn trigger_action_by_kind(
        &mut self,
        target: &MenuTargetKind,
        kind: MenuActionKind,
        surface_rects: &[(String, [f32; 4])],
        cfg: &SpatialMenuConfig,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        if let Some(action) = actions_for_target(target, &cfg.bindings)
            .iter()
            .find(|a| a.kind == kind)
        {
            self.fire_menu_action(target, action, surface_rects, cfg, effects);
        }
    }

    fn fire_menu_action(
        &mut self,
        target: &MenuTargetKind,
        action: &MenuActionItem,
        surface_rects: &[(String, [f32; 4])],
        cfg: &SpatialMenuConfig,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        match action.kind {
            MenuActionKind::Back => {
                if self.arrange_submenu {
                    self.arrange_submenu = false;
                    self.hovered_index = None;
                } else {
                    self.close_menu(cfg, true, effects);
                }
            }
            MenuActionKind::OpenArrange => {
                self.arrange_submenu = true;
                self.hovered_index = None;
            }
            MenuActionKind::Widget(wa) => {
                self.fire_widget_action(target, wa, cfg, effects);
            }
            _ => {
                self.push_menu_action_effect(target, action.kind, surface_rects, effects);
                push_confirm_cues(cfg, effects);
                self.close_menu(cfg, false, effects);
            }
        }
    }

    fn fire_widget_action(
        &mut self,
        target: &MenuTargetKind,
        wa: WidgetActionKind,
        cfg: &SpatialMenuConfig,
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        effects.push(SpatialMenuEffect::WidgetAction {
            target: target.clone(),
            action: wa,
        });
        push_confirm_cues(cfg, effects);
        if matches!(wa, WidgetActionKind::Remove | WidgetActionKind::GrabMove) {
            self.close_menu(cfg, false, effects);
        }
    }

    fn push_menu_action_effect(
        &mut self,
        target: &MenuTargetKind,
        kind: MenuActionKind,
        surface_rects: &[(String, [f32; 4])],
        effects: &mut Vec<SpatialMenuEffect>,
    ) {
        match kind {
            MenuActionKind::SnoozePin15m => {
                if let MenuTargetKind::MemoryPin { id, .. } = target {
                    effects.push(SpatialMenuEffect::SnoozedPin {
                        id: id.clone(),
                        added_secs: SNOOZE_15M_SECS,
                    });
                }
            }
            MenuActionKind::MoveGrab => {
                if let Some(item_id) = target.item_id() {
                    effects.push(SpatialMenuEffect::StartedGrab {
                        target_id: item_id.to_string(),
                    });
                }
            }
            MenuActionKind::TogglePinWakeZone => {
                if let MenuTargetKind::MemoryPin { id, .. } = target {
                    effects.push(SpatialMenuEffect::ToggledPinZone {
                        id: id.clone(),
                        zone: None,
                    });
                }
            }
            MenuActionKind::DismissPin => {
                if let MenuTargetKind::MemoryPin { id, .. } = target {
                    effects.push(SpatialMenuEffect::DismissedPin { id: id.clone() });
                }
            }
            MenuActionKind::ToggleFollowerPin => {
                if let MenuTargetKind::Follower { id, pinned, .. } = target {
                    effects.push(SpatialMenuEffect::ToggledFollowerPin {
                        id: id.clone(),
                        pinned: !pinned,
                    });
                }
            }
            MenuActionKind::NextSurface => {
                let current_sid = target.surface_id();
                if let Some(next_sid) = next_surface_id(surface_rects, current_sid) {
                    effects.push(SpatialMenuEffect::MovedItemToSurface {
                        target: target.clone(),
                        from_surface: current_sid.to_string(),
                        to_surface: next_sid,
                    });
                }
            }
            MenuActionKind::TogglePieceVisibility => {
                if let MenuTargetKind::AmbientPiece { id, visible, .. } = target {
                    effects.push(SpatialMenuEffect::ToggledPieceVisibility {
                        id: id.clone(),
                        visible: !visible,
                    });
                }
            }
            MenuActionKind::SaveAtmosphere => effects.push(SpatialMenuEffect::SavedAtmosphere),
            MenuActionKind::TriggerWallButton => {
                if let MenuTargetKind::WallButton { id, label, .. } = target {
                    effects.push(SpatialMenuEffect::FiredWallButton {
                        id: id.clone(),
                        label: label.clone(),
                        action: RuleAction::Ambient { on: true },
                    });
                }
            }
            MenuActionKind::DropQuickPin => effects.push(SpatialMenuEffect::CreatedQuickPin {
                id: String::new(),
                surface_id: target.surface_id().to_string(),
                anchor: target.anchor(),
                text: QUICK_PIN_DEFAULT_TEXT.to_string(),
            }),
            MenuActionKind::ToggleWindDown => {
                effects.push(SpatialMenuEffect::ToggledWindDown { enabled: true });
            }
            MenuActionKind::ToggleFocus => {
                self.focus_active = !self.focus_active;
                effects.push(SpatialMenuEffect::ToggledFocus {
                    enabled: self.focus_active,
                });
            }
            MenuActionKind::Back | MenuActionKind::OpenArrange | MenuActionKind::Widget(_) => {}
        }
    }
}

fn push_confirm_cues(cfg: &SpatialMenuConfig, effects: &mut Vec<SpatialMenuEffect>) {
    if cfg.haptics {
        effects.push(SpatialMenuEffect::HapticPulse(RumblePulse {
            left: 0.30,
            right: 0.50,
            duration_ms: 60,
            rate_hz: 0.0,
        }));
    }
    if cfg.sound_cues {
        effects.push(SpatialMenuEffect::SoundCue {
            event: "menu_confirm",
        });
    }
}

fn next_surface_id(surface_rects: &[(String, [f32; 4])], current: &str) -> Option<String> {
    if surface_rects.len() < 2 {
        return None;
    }
    let idx = surface_rects
        .iter()
        .position(|(sid, _)| sid == current)
        .unwrap_or(0);
    Some(surface_rects[(idx + 1) % surface_rects.len()].0.clone())
}

#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)]
struct PadEdges {
    open: bool,
    confirm: bool,
    cancel: bool,
    grab: bool,
    quick_pin: bool,
    prev_item: bool,
    next_item: bool,
    dpad_dir: Option<[f32; 2]>,
}

impl PadEdges {
    fn sample(state: GamepadState, prev: GamepadButtons, b: &SpatialMenuBindings) -> Self {
        if !state.connected {
            return Self::default();
        }
        let cur = state.buttons;
        let rising = |id: GamepadButtonId| {
            let m = id.mask();
            m != 0 && cur.has(m) && !prev.has(m)
        };
        let dpad_dir = [
            (GamepadButtons::DPAD_UP, [0.0, -1.0]),
            (GamepadButtons::DPAD_RIGHT, [1.0, 0.0]),
            (GamepadButtons::DPAD_DOWN, [0.0, 1.0]),
            (GamepadButtons::DPAD_LEFT, [-1.0, 0.0]),
        ]
        .into_iter()
        .find_map(|(m, dir)| (cur.has(m) && !prev.has(m)).then_some(dir));
        Self {
            open: rising(b.open),
            confirm: rising(b.confirm),
            cancel: rising(b.cancel),
            grab: rising(b.grab),
            quick_pin: rising(b.quick_pin),
            prev_item: rising(b.prev_item),
            next_item: rising(b.next_item),
            dpad_dir,
        }
    }

    const fn any_pressed(self) -> bool {
        self.open
            || self.confirm
            || self.cancel
            || self.grab
            || self.quick_pin
            || self.prev_item
            || self.next_item
            || self.dpad_dir.is_some()
    }
}
