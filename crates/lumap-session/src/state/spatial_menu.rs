//! Session runtime, unified wall-button dwell pipeline, undoable mutations, and haptic/sound
//! cues for contextual wall menus and interactive bedside/doorway wall buttons.

#[path = "spatial_menu_runtime.rs"]
mod runtime;
pub use runtime::*;

use super::Editor;
use lumap_control::webhook::WebhookDispatcher;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::memory_pins::MemoryPinsConfig;
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::rules::RuleAction;
use lumap_core::spatial_menu::{
    resolve_modality, ControllerGlyphStyle, MenuTargetKind, SpatialMenuConfig, WallButton,
    WallButtonsConfig,
};
use lumap_core::undo::Command as UndoCommand;
use lumap_core::widget_controls::{
    read_widget_control_prefs, write_widget_control_prefs, WallTransportHud, WidgetActionKind,
    WidgetControlDeck, WidgetControlPrefs,
};
use lumap_sources::live_input::gamepad::GamepadSource;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Default)]
struct SessionSpatialMenuStore {
    config: SpatialMenuConfig,
    wall_buttons: WallButtonsConfig,
    runtime: SpatialMenuRuntime,
    webhook: Option<WebhookDispatcher>,
    last_effects: Vec<SpatialMenuEffect>,
    last_tick_s: Option<f64>,
}

fn menu_store() -> &'static Mutex<HashMap<u64, SessionSpatialMenuStore>> {
    static STORE: OnceLock<Mutex<HashMap<u64, SessionSpatialMenuStore>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_store<R>(session_id: u64, f: impl FnOnce(&SessionSpatialMenuStore) -> R) -> R {
    match menu_store().lock() {
        Ok(guard) => match guard.get(&session_id) {
            Some(st) => f(st),
            None => f(&SessionSpatialMenuStore::default()),
        },
        Err(_) => f(&SessionSpatialMenuStore::default()),
    }
}

fn with_store_mut<R>(session_id: u64, f: impl FnOnce(&mut SessionSpatialMenuStore) -> R) -> R {
    match menu_store().lock() {
        Ok(mut guard) => f(guard.entry(session_id).or_default()),
        Err(_) => f(&mut SessionSpatialMenuStore::default()),
    }
}

pub(super) fn set_persisted_configs(
    session_id: u64,
    menu: SpatialMenuConfig,
    buttons: WallButtonsConfig,
    _widget_prefs: WidgetControlPrefs,
) {
    with_store_mut(session_id, |st| {
        st.config = menu;
        st.wall_buttons = buttons;
    });
}

impl Editor {
    /// Current per-widget control preferences (primary ring vs `Arrange...` sub-ring).
    #[must_use]
    pub fn widget_control_prefs(&self) -> WidgetControlPrefs {
        read_widget_control_prefs(&self.project)
    }

    /// Updates per-widget control preferences in `project.extra` and `ambient-room.toml` (zero schema bump).
    pub fn edit_widget_control_prefs(&mut self, f: impl FnOnce(&mut WidgetControlPrefs)) {
        let mut prefs = self.widget_control_prefs();
        f(&mut prefs);
        write_widget_control_prefs(&mut self.project, &prefs);
        self.keep_room_ambient();
        self.dirty = true;
    }
}

#[derive(Debug, Clone)]
struct SetMenuPins {
    before: MemoryPinsConfig,
    after: MemoryPinsConfig,
}
impl UndoCommand<Project> for SetMenuPins {
    fn apply(&self, p: &mut Project) {
        p.memory_pins.clone_from(&self.after);
    }
    fn revert(&self, p: &mut Project) {
        p.memory_pins.clone_from(&self.before);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

macro_rules! menu_undo_cmd {
    ($name:ident, $ty:ty, $field:ident, $write:path, $key:expr) => {
        #[derive(Debug, Clone)]
        struct $name {
            session_id: u64,
            before: $ty,
            after: $ty,
        }
        impl UndoCommand<Project> for $name {
            fn apply(&self, p: &mut Project) {
                with_store_mut(self.session_id, |st| st.$field = self.after.clone());
                $write(p, &self.after);
            }
            fn revert(&self, p: &mut Project) {
                with_store_mut(self.session_id, |st| st.$field = self.before.clone());
                $write(p, &self.before);
            }
            fn coalesce_key(&self) -> Option<String> {
                Some($key.into())
            }
            fn merge(&mut self, later: &dyn UndoCommand<Project>) -> bool {
                match later.as_any().downcast_ref::<Self>() {
                    Some(l) if l.session_id == self.session_id => {
                        self.after = l.after.clone();
                        true
                    }
                    _ => false,
                }
            }
            fn as_any(&self) -> &dyn std::any::Any {
                self
            }
        }
    };
}

menu_undo_cmd!(
    SetSpatialMenuConfigCmd,
    SpatialMenuConfig,
    config,
    lumap_core::spatial_menu::write_spatial_menu_config,
    "spatial-menu-config"
);
menu_undo_cmd!(
    SetWallButtonsCmd,
    WallButtonsConfig,
    wall_buttons,
    lumap_core::spatial_menu::write_wall_buttons_config,
    "wall-buttons-config"
);

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Editor {
    /// Current sanitised contextual menu configuration.
    #[must_use]
    pub fn spatial_menu_config(&self) -> SpatialMenuConfig {
        with_store(self.session_id, |st| st.config.sanitised())
    }

    /// Edits contextual menu configuration in one undoable step.
    pub fn edit_spatial_menu_config(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut SpatialMenuConfig),
    ) -> bool {
        self.edit_spatial_menu_config_as(true, label, f)
    }

    /// Edits contextual menu configuration, coalescing slider drags until `commit`.
    pub fn edit_spatial_menu_config_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut SpatialMenuConfig),
    ) -> bool {
        self.edit_spatial_menu_config_as(commit, "Edit wall menu settings", f)
    }

    fn finish_menu_edit(
        &mut self,
        commit: bool,
        label: &str,
        cmd: Box<dyn UndoCommand<Project>>,
    ) -> bool {
        self.history.push_applied(Some(label.into()), cmd);
        if commit {
            self.history.commit();
            self.keep_room_ambient();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    fn edit_spatial_menu_config_as(
        &mut self,
        commit: bool,
        label: &str,
        f: impl FnOnce(&mut SpatialMenuConfig),
    ) -> bool {
        let before = self.spatial_menu_config();
        let mut after = before.clone();
        f(&mut after);
        let after = after.sanitised();
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        with_store_mut(self.session_id, |st| st.config = after.clone());
        lumap_core::spatial_menu::write_spatial_menu_config(&mut self.project, &after);
        let sid = self.session_id;
        let cmd = Box::new(SetSpatialMenuConfigCmd {
            session_id: sid,
            before,
            after,
        });
        self.finish_menu_edit(commit, label, cmd)
    }

    /// Enables or disables **"Wall controls & menus"** (undoable).
    pub fn set_spatial_menu_enabled(&mut self, enabled: bool) -> bool {
        let label = if enabled {
            "Enable wall controls & menus"
        } else {
            "Disable wall controls & menus"
        };
        self.edit_spatial_menu_config(label, |c| c.enabled = enabled)
    }

    /// Resets contextual menu skin, animation, timing, and bindings to defaults (undoable).
    pub fn reset_spatial_menu_defaults(&mut self) -> bool {
        self.edit_spatial_menu_config(
            "Reset wall menu defaults",
            SpatialMenuConfig::reset_defaults,
        )
    }

    /// Current sanitised interactive wall buttons configuration.
    #[must_use]
    pub fn wall_buttons_config(&self) -> WallButtonsConfig {
        with_store(self.session_id, |st| st.wall_buttons.sanitised())
    }

    /// Edits interactive wall buttons in one undoable step.
    pub fn edit_wall_buttons(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut WallButtonsConfig),
    ) -> bool {
        self.edit_wall_buttons_as(true, label, f)
    }

    /// Edits interactive wall buttons, coalescing `DragValue` drags until `commit`.
    pub fn edit_wall_buttons_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut WallButtonsConfig),
    ) -> bool {
        self.edit_wall_buttons_as(commit, "Edit wall buttons", f)
    }

    fn edit_wall_buttons_as(
        &mut self,
        commit: bool,
        label: &str,
        f: impl FnOnce(&mut WallButtonsConfig),
    ) -> bool {
        let before = self.wall_buttons_config();
        let mut after = before.clone();
        f(&mut after);
        let after = after.sanitised();
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        with_store_mut(self.session_id, |st| st.wall_buttons = after.clone());
        lumap_core::spatial_menu::write_wall_buttons_config(&mut self.project, &after);
        let sid = self.session_id;
        let cmd = Box::new(SetWallButtonsCmd {
            session_id: sid,
            before,
            after,
        });
        self.finish_menu_edit(commit, label, cmd)
    }

    /// Adds a new [`WallButton`] with a unique id (undoable) and returns its id.
    pub fn add_wall_button(&mut self, mut btn: WallButton) -> String {
        let current = self.wall_buttons_config();
        let hint = if btn.id.trim().is_empty() {
            btn.label.as_str()
        } else {
            btn.id.as_str()
        };
        let id = current.fresh_id(hint);
        btn.id.clone_from(&id);
        if btn.surface_id.trim().is_empty() {
            if let Some(first) = self.project.surfaces.first() {
                btn.surface_id.clone_from(&first.id);
            }
        }
        self.edit_wall_buttons(&format!("Add wall button {id}"), |cfg| {
            cfg.buttons.push(btn);
        });
        id
    }

    /// Removes a [`WallButton`] by `id` (undoable).
    pub fn remove_wall_button(&mut self, id: &str) -> bool {
        let target = id.to_string();
        self.edit_wall_buttons(&format!("Remove wall button {id}"), |cfg| {
            cfg.buttons.retain(|b| b.id != target);
        })
    }

    /// Fires a [`WallButton`] immediately (e.g. UI **Test** button) and applies its action.
    pub fn trigger_wall_button(&mut self, id: &str, now_s: f64) -> bool {
        let Some(btn) = self
            .wall_buttons_config()
            .buttons
            .into_iter()
            .find(|b| b.id == id)
        else {
            return false;
        };
        let eff = SpatialMenuEffect::FiredWallButton {
            id: btn.id,
            label: btn.label,
            action: btn.action,
        };
        self.apply_spatial_menu_effect(&eff, now_s);
        true
    }

    /// Handles `/lumap/bridge/touch/<id>` wall taps through the unified anti-bounce cooldown.
    pub fn dispatch_bridge_wall_touch(&mut self, id: &str, now_s: f64) -> bool {
        let input = SpatialMenuTickInput {
            dt_ms: 16,
            now_s,
            bridge_touch_id: Some(id.trim().to_string()),
            ..Default::default()
        };
        self.tick_spatial_menu_with(&input)
            .iter()
            .any(|e| matches!(e, SpatialMenuEffect::FiredWallButton { .. }))
    }

    /// Advances the contextual menu and wall buttons from frame timestamp `now_s`.
    pub fn tick_spatial_menu_frame(&mut self, now_s: f64) -> Vec<SpatialMenuEffect> {
        let dt_ms = with_store_mut(self.session_id, |st| {
            let ms = st.last_tick_s.map_or(0, |prev| {
                ((now_s - prev).clamp(0.0, 0.25) * 1000.0).round() as u32
            });
            st.last_tick_s = Some(now_s);
            ms
        });
        self.tick_spatial_menu(dt_ms, now_s)
    }

    /// Advances the contextual menu and wall buttons using current live hardware/room inputs.
    pub fn tick_spatial_menu(&mut self, dt_ms: u32, now_s: f64) -> Vec<SpatialMenuEffect> {
        let hand = self.sample_hand_menu_cursor();
        let gyro = self
            .controller_pointers()
            .into_iter()
            .next()
            .map(|v| (v.pos, v.trigger_down, false));
        let gamepad = self
            .game
            .pads
            .pads
            .iter()
            .find(|p| p.state.connected)
            .map_or(Some(self.game.gamepad_state), |p| Some(p.state));
        self.tick_spatial_menu_with(&SpatialMenuTickInput {
            dt_ms,
            now_s,
            hand,
            gyro,
            gamepad,
            ..Default::default()
        })
    }

    /// Advances the contextual menu and wall buttons with explicit deterministic `input`.
    pub fn tick_spatial_menu_with(
        &mut self,
        input: &SpatialMenuTickInput,
    ) -> Vec<SpatialMenuEffect> {
        let cfg = self.spatial_menu_config();
        let buttons_cfg = self.wall_buttons_config();
        let surface_rects = self.room_surface_rects();
        let targets = self.collect_menu_targets();
        let paused = self.show_mode
            || self.show_has_the_room()
            || self.builtin_game_active()
            || self.project.game.enabled;
        let night_calm = self.night_status().active;
        let detected_glyph = self.detect_controller_glyph_style();
        let open_deck = input
            .open_target
            .as_ref()
            .and_then(|t| self.deck_for_menu_target(t))
            .or_else(|| {
                with_store(self.session_id, |st| st.runtime.target.clone())
                    .and_then(|t| self.deck_for_menu_target(&t))
            });

        let effects = with_store_mut(self.session_id, |st| {
            if let Some(deck) = open_deck {
                st.runtime.active_deck = Some(deck);
            }
            let eff = st.runtime.step(
                &cfg,
                &buttons_cfg,
                &surface_rects,
                &targets,
                paused,
                night_calm,
                detected_glyph,
                input,
            );
            st.last_effects.clone_from(&eff);
            eff
        });
        for eff in &effects {
            self.apply_spatial_menu_effect(eff, input.now_s);
        }
        if let Some(updated) = with_store(self.session_id, |st| st.runtime.target.clone())
            .and_then(|t| self.deck_for_menu_target(&t))
        {
            with_store_mut(self.session_id, |st| st.runtime.active_deck = Some(updated));
        }
        effects
    }

    /// Live status snapshot for the Ambient card pill, renderer, and tests.
    #[must_use]
    pub fn spatial_menu_snapshot(&self) -> SpatialMenuSnapshot {
        let cfg = self.spatial_menu_config();
        let buttons_cfg = self.wall_buttons_config();
        let detected_glyph_style = self.detect_controller_glyph_style();
        let paused = self.show_mode
            || self.show_has_the_room()
            || self.builtin_game_active()
            || self.project.game.enabled;

        with_store(self.session_id, |st| {
            let rt = &st.runtime;
            let modality = resolve_modality(cfg.preferred_modality, rt.last_modality);
            let layout = if rt.menu_open {
                rt.target
                    .as_ref()
                    .map(|t| rt.layout_for_target(t, modality, &cfg, rt.last_pointer))
            } else {
                None
            };
            let dwell_destructive = layout
                .as_ref()
                .and_then(|l| rt.hovered_index.and_then(|i| l.tiles.get(i)))
                .is_some_and(|t| t.action.destructive);

            let pill_text = if paused {
                "Menus: Paused during show".to_string()
            } else if !cfg.enabled {
                "Menus: Off".to_string()
            } else if rt.menu_open {
                format!("Menus: {} open", modality.label())
            } else if !buttons_cfg.buttons.is_empty() {
                format!(
                    "Menus: {} ({} wall btn)",
                    modality.label(),
                    buttons_cfg.buttons.len()
                )
            } else {
                format!("Menus: Ready ({})", modality.label())
            };

            let wall_button_dwell = rt.wall_hover_idx.and_then(|idx| {
                buttons_cfg
                    .buttons
                    .get(idx)
                    .map(|b| (b.id.clone(), rt.wall_dwell_progress))
            });

            SpatialMenuSnapshot {
                enabled: cfg.enabled,
                paused_for_show: paused,
                menu_open: rt.menu_open,
                pill_text,
                active_modality: modality,
                target: rt.target.clone(),
                layout,
                anim: rt.anim,
                hovered_index: rt.hovered_index,
                dwell_progress: rt.dwell_progress,
                dwell_destructive,
                wall_button_dwell,
                focus_active: rt.focus_active,
                detected_glyph_style,
                active_deck: rt.active_deck.clone(),
                arrange_submenu: rt.arrange_submenu,
                transport_hud: rt.transport_hud.clone(),
            }
        })
    }

    fn detect_controller_glyph_style(&self) -> ControllerGlyphStyle {
        let src = self
            .game
            .pads
            .pads
            .iter()
            .find(|p| p.state.connected)
            .map_or(self.game.gamepad_state.source, |p| p.state.source);
        match src {
            GamepadSource::Ds4Udp | GamepadSource::SonyHid => ControllerGlyphStyle::PlayStation,
            GamepadSource::XInput => ControllerGlyphStyle::Xbox,
            GamepadSource::None => ControllerGlyphStyle::Generic,
        }
    }

    fn sample_hand_menu_cursor(&self) -> Option<([f64; 2], bool, bool)> {
        let mut entries: Vec<_> = self.hand_cursor.iter().collect();
        entries.sort_by(|a, b| a.0.cmp(b.0));
        let (out_id, (pos, pinch)) = entries.into_iter().next()?;
        if !pos.x.is_finite() || !pos.y.is_finite() {
            return None;
        }
        let n_out = self.project.outputs.len().max(1);
        let out_idx = self
            .project
            .outputs
            .iter()
            .position(|o| &o.id == out_id)
            .unwrap_or(0);
        let rx = ((out_idx as f64 + pos.x.clamp(0.0, 1.0)) / n_out as f64).clamp(0.0, 1.0);
        Some(([rx, pos.y.clamp(0.0, 1.0)], *pinch, true))
    }

    pub(super) fn room_surface_rects(&self) -> Vec<(String, [f32; 4])> {
        let n_out = self.project.outputs.len().max(1) as f32;
        self.project
            .surfaces
            .iter()
            .map(|s| {
                let out_idx = self
                    .project
                    .outputs
                    .iter()
                    .position(|o| o.id == s.output)
                    .unwrap_or(0) as f32;
                let (mut min_x, mut min_y, mut max_x, mut max_y) =
                    (1.0_f32, 1.0_f32, 0.0_f32, 0.0_f32);
                for p in &s.warp.points() {
                    if p.x.is_finite() && p.y.is_finite() {
                        min_x = min_x.min(p.x as f32);
                        min_y = min_y.min(p.y as f32);
                        max_x = max_x.max(p.x as f32);
                        max_y = max_y.max(p.y as f32);
                    }
                }
                if min_x > max_x || min_y > max_y {
                    (s.id.clone(), [out_idx / n_out, 0.0, 1.0 / n_out, 1.0])
                } else {
                    (
                        s.id.clone(),
                        [
                            ((out_idx + min_x.clamp(0.0, 1.0)) / n_out).clamp(0.0, 1.0),
                            min_y.clamp(0.0, 1.0),
                            ((max_x - min_x).clamp(0.05, 1.0) / n_out).clamp(0.01, 1.0),
                            (max_y - min_y).clamp(0.05, 1.0),
                        ],
                    )
                }
            })
            .collect()
    }

    fn collect_menu_targets(&self) -> Vec<MenuTargetKind> {
        let mut out = Vec::new();
        for pin in &self.project.memory_pins.pins {
            if !pin.dismissed {
                out.push(MenuTargetKind::MemoryPin {
                    id: pin.id.clone(),
                    title: pin.text.clone(),
                    surface_id: pin.surface_id.clone(),
                    anchor: pin.anchor,
                    has_timer: pin.timer_due_unix.is_some(),
                });
            }
        }
        for slot in &self.project.followers.slots {
            let sid = self
                .follower_current_surface(&slot.id)
                .or_else(|| slot.pinned_surface.clone())
                .unwrap_or_default();
            if !sid.is_empty() {
                out.push(MenuTargetKind::Follower {
                    id: slot.id.clone(),
                    name: if slot.name.trim().is_empty() {
                        slot.id.clone()
                    } else {
                        slot.name.clone()
                    },
                    surface_id: sid,
                    anchor: [0.5, 0.5],
                    pinned: slot.pinned_surface.is_some(),
                });
            }
        }
        for piece in &self.project.ambient.pieces {
            out.push(MenuTargetKind::AmbientPiece {
                id: piece.id.clone(),
                label: piece.id.clone(),
                surface_id: piece.surface.clone(),
                anchor: [0.5, 0.5],
                visible: piece.visible,
            });
        }
        for btn in self.wall_buttons_config().buttons {
            if btn.enabled {
                out.push(MenuTargetKind::WallButton {
                    id: btn.id,
                    label: btn.label,
                    surface_id: btn.surface_id,
                    anchor: btn.anchor,
                });
            }
        }
        out
    }

    fn edit_pins_undoable(&mut self, label: &str, f: impl FnOnce(&mut MemoryPinsConfig)) -> bool {
        let before = self.project.memory_pins.clone();
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            return false;
        }
        self.history.push_named(
            &mut self.project,
            label,
            Box::new(SetMenuPins { before, after }),
        );
        self.history.commit();
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        self.sync_memory_pin_sources();
        true
    }

    /// Applies one [`SpatialMenuEffect`] onto [`Editor`] with undo support.
    pub fn apply_spatial_menu_effect(&mut self, effect: &SpatialMenuEffect, now_s: f64) {
        match effect {
            SpatialMenuEffect::SnoozedPin { id, added_secs } => {
                let (now_unix, pid, add) = (current_unix_secs(), id.clone(), *added_secs);
                if self.edit_pins_undoable(&format!("Snooze pin {id}"), |cfg| {
                    if let Some(pin) = cfg.get_mut(&pid) {
                        pin.timer_due_unix = Some(
                            pin.timer_due_unix
                                .unwrap_or(now_unix)
                                .max(now_unix)
                                .saturating_add(add),
                        );
                    }
                }) {
                    self.status = format!("Snoozed memory pin {id} for {}m.", add / 60);
                }
            }
            SpatialMenuEffect::DismissedPin { id } => {
                let _ = self.dismiss_memory_pin(id);
            }
            SpatialMenuEffect::ToggledPinZone { id, zone } => {
                let (pid, next_zone) = (id.clone(), zone.clone());
                self.edit_pins_undoable(&format!("Toggle pin zone {id}"), |cfg| {
                    if let Some(pin) = cfg.get_mut(&pid) {
                        pin.zone = if pin.zone.is_some() && next_zone.is_none() {
                            None
                        } else {
                            next_zone.or_else(|| Some("desk".into()))
                        };
                    }
                });
            }
            SpatialMenuEffect::CreatedQuickPin {
                surface_id,
                anchor,
                text,
                ..
            } => {
                let _ = self.add_memory_pin(surface_id, *anchor, text, None, None, None);
            }
            SpatialMenuEffect::ToggledFollowerPin { id, pinned } => {
                let _ = if *pinned {
                    self.pin_follower_slot(id, None)
                } else {
                    self.unpin_follower_slot(id)
                };
            }
            SpatialMenuEffect::ToggledPieceVisibility { id, visible } => {
                let (pid, vis) = (id.clone(), *visible);
                self.edit_ambient_named("Toggle piece visibility", move |p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
                        piece.visible = vis;
                    }
                });
            }
            SpatialMenuEffect::MovedItemToSurface {
                target, to_surface, ..
            } => {
                self.move_menu_target_to_surface(target, to_surface);
            }
            SpatialMenuEffect::SavedAtmosphere => {
                self.keep_room_ambient();
                self.status = "Saved room atmosphere.".into();
            }
            SpatialMenuEffect::ToggledWindDown { .. } => {
                let _ = self.toggle_night_mode();
            }
            SpatialMenuEffect::ToggledFocus { enabled } => {
                self.status = if *enabled {
                    "Focus mode enabled from wall menu."
                } else {
                    "Focus mode cleared."
                }
                .into();
            }
            SpatialMenuEffect::FiredWallButton { action, label, .. } => {
                let _ = self.execute_wall_rule_action(action, now_s);
                self.status = format!("Wall button: {label}");
            }
            SpatialMenuEffect::HapticPulse(pulse) => self.trigger_rumble(*pulse),
            SpatialMenuEffect::SoundCue { event } => self.play_menu_sound_cue(event),
            SpatialMenuEffect::WidgetAction { target, action } => {
                self.execute_widget_control_action(target, *action, now_s);
            }
            SpatialMenuEffect::StartedGrab { .. } | SpatialMenuEffect::ClosedMenu => {}
        }
    }

    /// Builds a [`WidgetControlDeck`] for `target`, reflecting live playback/timer/chime state.
    #[must_use]
    pub fn deck_for_menu_target(&self, target: &MenuTargetKind) -> Option<WidgetControlDeck> {
        lumap_core::widget_controls::deck_for_menu_target(
            &self.project,
            target,
            &self.widget_control_prefs(),
        )
    }

    /// Executes a semantic [`WidgetActionKind`] on `target` with calm 1.5 s HUD and live spatial audio.
    pub fn execute_widget_control_action(
        &mut self,
        target: &MenuTargetKind,
        action: WidgetActionKind,
        _now_s: f64,
    ) {
        let surf = target.surface_id().to_string();
        let lbl = if action == WidgetActionKind::MoveToWall {
            let rects = self.room_surface_rects();
            (rects.len() >= 2).then(|| {
                let idx = rects.iter().position(|(s, _)| s == &surf).unwrap_or(0);
                let dest = rects[(idx + 1) % rects.len()].0.clone();
                self.move_menu_target_to_surface(target, &dest);
                let _ = self.play_widget_event_sfx(
                    Some(&dest),
                    None,
                    lumap_core::spatial_grab::SpatialSoundEvent::Snap,
                );
                format!("Moved to {dest}")
            })
        } else if let Some(l) = lumap_core::widget_controls::apply_project_widget_action(
            &mut self.project,
            target.item_id(),
            action,
        ) {
            (self.dirty, self.remote_dirty) = (true, true);
            self.invalidate_frame_scenes();
            Some(l)
        } else if let Some(id) = target.item_id() {
            match action {
                WidgetActionKind::SeekRelative(secs) => {
                    if let Some(sid) = self.project.ambient.piece(id).map(|p| p.source.clone()) {
                        let cur = self.sources.playhead(&sid).map_or(0.0, |(p, _)| p);
                        let _ = self.sources.seek(&sid, (cur + f64::from(secs)).max(0.0));
                    }
                    Some(if secs >= 0 {
                        format!("Seek +{secs}s")
                    } else {
                        format!("Seek {secs}s")
                    })
                }
                WidgetActionKind::TestChimeOnWall => {
                    if let Some(p) = self.project.ambient.piece(id).cloned() {
                        let _ = self.preview_piece_audio(
                            Some(&surf),
                            &p.audio,
                            super::room_audio::PiecePreviewKind::Chime,
                        );
                    }
                    Some("Test chime".into())
                }
                WidgetActionKind::PinToggle => {
                    let _ = self.pin_follower_slot(id, None);
                    Some("Pinned".into())
                }
                _ => Some("Updated".into()),
            }
        } else {
            None
        };
        if let Some(text) = lbl {
            let hud = WallTransportHud::trigger(
                surf,
                text,
                Some(target.title().into()),
                self.night_status().active,
                self.is_focus_active(),
            );
            with_store_mut(self.session_id, |st| st.runtime.transport_hud = Some(hud));
        }
    }

    fn play_menu_sound_cue(&mut self, event: &str) {
        use lumap_core::spatial_grab::SpatialSoundEvent;
        let mapped = match event {
            "menu_open" => Some(SpatialSoundEvent::MenuOpen),
            "menu_hover" => Some(SpatialSoundEvent::MenuHover),
            "menu_confirm" => Some(SpatialSoundEvent::MenuSelect),
            "menu_cancel" => Some(SpatialSoundEvent::Cancel),
            "wall_button_press" => Some(SpatialSoundEvent::WallButton),
            _ => None,
        };
        if let Some(ev) = mapped {
            let (surf, uv) = with_store(self.session_id, |st| {
                st.runtime.target.as_ref().map_or((None, None), |t| {
                    let a = t.anchor();
                    (
                        Some(t.surface_id().to_string()),
                        Some([f64::from(a[0]), f64::from(a[1])]),
                    )
                })
            });
            let _ = self.play_widget_event_sfx(surf.as_deref(), uv, ev);
        }
    }

    fn move_menu_target_to_surface(&mut self, target: &MenuTargetKind, to_surface: &str) {
        match target {
            MenuTargetKind::Follower { id, .. } => {
                let _ = self.pin_follower_slot(id, Some(to_surface));
            }
            MenuTargetKind::AmbientPiece { id, .. } => {
                let (pid, dest) = (id.clone(), to_surface.to_string());
                self.edit_ambient_named(&format!("Move {id} to {to_surface}"), move |p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|x| x.id == pid) {
                        piece.surface = dest;
                    }
                });
            }
            MenuTargetKind::MemoryPin { id, .. } => {
                let (pid, dest) = (id.clone(), to_surface.to_string());
                self.edit_pins_undoable(&format!("Move pin {id} to {to_surface}"), |cfg| {
                    if let Some(pin) = cfg.get_mut(&pid) {
                        pin.surface_id = dest;
                    }
                });
            }
            MenuTargetKind::WallButton { id, .. } => {
                let (bid, dest) = (id.clone(), to_surface.to_string());
                self.edit_wall_buttons(&format!("Move wall button {id}"), |cfg| {
                    if let Some(b) = cfg.get_mut(&bid) {
                        b.surface_id = dest;
                    }
                });
            }
            MenuTargetKind::EmptyWall { .. } => {}
        }
    }

    fn dispatch_person(&mut self, cmd: Command, now_s: f64) -> Result<(), String> {
        self.dispatch(CommandEnvelope::new(Actor::Person, cmd), now_s)
            .map(|_| ())
    }

    fn dispatch_menu_param(
        &mut self,
        address: String,
        value: ParamValue,
        now_s: f64,
    ) -> Result<(), String> {
        self.dispatch_person(Command::SetParam { address, value }, now_s)
    }

    /// Executes a [`RuleAction`] triggered by an interactive [`WallButton`].
    pub fn execute_wall_rule_action(
        &mut self,
        action: &RuleAction,
        now_s: f64,
    ) -> Result<(), String> {
        match action {
            RuleAction::Rumble { spec } => {
                self.game_rumble_control(&ParamValue::Text(spec.clone()));
                Ok(())
            }
            RuleAction::LightbarFlash { rgb, blink, .. } => {
                let (on, off) = if *blink { (22, 22) } else { (0, 0) };
                self.set_lightbar(*rgb, on, off);
                Ok(())
            }
            RuleAction::LampMode { mode } => {
                let target = *mode;
                self.game_settings(|g| g.lightbar.lamp_mode = target);
                Ok(())
            }
            RuleAction::CueGo { cue } => {
                let id = (!cue.trim().is_empty()).then(|| cue.trim().to_string());
                self.dispatch_person(Command::GoCue { id }, now_s)
            }
            RuleAction::Ambient { on } => {
                self.dispatch_person(Command::ShowAmbient { on: *on }, now_s)
            }
            RuleAction::AmbientPreset { preset } => self.dispatch_person(
                Command::ApplyAtmosphere {
                    preset: preset.clone(),
                },
                now_s,
            ),
            RuleAction::Param { address, value } => {
                self.dispatch_menu_param(address.clone(), value.clone(), now_s)
            }
            RuleAction::Blackout { on } => {
                self.dispatch_menu_param("/show/blackout".into(), ParamValue::Bool(*on), now_s)
            }
            RuleAction::StylePack { pack } => self.dispatch_menu_param(
                "/ambient/style_pack".into(),
                ParamValue::Text(pack.name().into()),
                now_s,
            ),
            RuleAction::AmbientPieceVisible { piece, visible } => {
                let addr = format!("/ambient/piece/{}/visible", piece.trim());
                self.dispatch_menu_param(addr, ParamValue::Bool(*visible), now_s)
            }
            RuleAction::ShowSurface { surface, visible } => {
                let addr = format!("/surface/{}/visible", surface.trim());
                self.dispatch_menu_param(addr, ParamValue::Bool(*visible), now_s)
            }
            RuleAction::CallWebhook {
                target_id,
                service,
                payload_json,
            } => {
                let tid = target_id.trim();
                let target = self
                    .project
                    .smart_home
                    .target(tid)
                    .cloned()
                    .ok_or_else(|| format!("Unknown smart home target \"{tid}\""))?;
                let lan = self.project.smart_home.allow_non_lan;
                with_store_mut(self.session_id, |st| {
                    st.webhook
                        .get_or_insert_with(WebhookDispatcher::new)
                        .enqueue(target, service.clone(), payload_json.clone(), lan)
                })
            }
            RuleAction::WallToast { text, .. } => {
                self.status = if text.trim().is_empty() {
                    "Wall button triggered".into()
                } else {
                    text.clone()
                };
                Ok(())
            }
            RuleAction::FlashSurface { .. } | RuleAction::CreatureAct { .. } => Ok(()),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "spatial_menu_tests.rs"]
mod tests;
