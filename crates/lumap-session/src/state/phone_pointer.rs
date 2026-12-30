//! Phone remote gyroscope / dark-room touchpad pointer hub and "On the Wall" item menu
//! executor.
//!
//! Supports up to 4 simultaneous phones (`slot 0..4`) with monotonic sequence-number replay
//! protection (`seq <= last_seq`), EMA smoothing & velocity clamping, `GrabLock` mutual
//! exclusion so two phones cannot rip the same item mid-drag, auto-sleep grab settlement onto
//! the last valid snapped wall, and Vision OSC `/lumap/pad/<slot>/point` packet formatting.

#[path = "phone_wall_actions.rs"]
mod wall_actions;

use super::spatial_menu::SpatialMenuTickInput;
use super::Editor;
use lumap_control::web::wire::{
    PhonePointerAction, PhonePointerInput, PhonePointerMode, RemotePhonePointer, RemoteRoomSurface,
    RemoteWallItem, WallItemKind,
};
use lumap_core::arcade::player_rgb;
use lumap_core::project::SourceKind;
use lumap_core::spatial_grab::{GrabTarget, SpatialSoundEvent};
use lumap_core::spatial_menu::MenuTargetKind;
use lumap_core::widget_controls::{deck_for_menu_target, WidgetControlPrefs};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};
use wall_actions::{edit_piece, now_unix_secs};

/// Maximum simultaneous connected phone pointers.
pub const MAX_PHONE_POINTERS: usize = 4;
const EMA_ALPHA: f64 = 0.45;
const MAX_STEP_DELTA: f64 = 0.25;
const SURFACE_SNAP_MARGIN: f64 = 0.04;
const POINTER_IDLE_SECS: f64 = 10.0;

#[derive(Debug, Clone)]
struct PhoneGrabState {
    target: GrabTarget,
    origin_surface: String,
    last_valid_surface: String,
}

#[derive(Debug, Clone)]
struct PhonePointerEntry {
    slot: u8,
    client_id: String,
    label: String,
    mode: PhonePointerMode,
    last_seq: u64,
    pos: [f64; 2],
    vel: [f64; 2],
    active: bool,
    locked_beam: bool,
    aim_surface_id: Option<String>,
    aim_piece_id: Option<String>,
    grabbing: Option<PhoneGrabState>,
    last_seen_s: f64,
}

#[derive(Debug, Default)]
struct PhonePointerHub {
    entries: BTreeMap<String, PhonePointerEntry>,
    grab_locks: BTreeMap<String, String>,
}

struct PointerStep {
    slot: u8,
    pos: [f64; 2],
    prev_pos: [f64; 2],
    prev_surface: Option<String>,
    active: bool,
}

struct GrabOutcome {
    drop_commit: Option<(GrabTarget, String)>,
    sfx_events: Vec<(String, SpatialSoundEvent)>,
}

fn store() -> &'static Mutex<HashMap<u64, PhonePointerHub>> {
    static STORE: OnceLock<Mutex<HashMap<u64, PhonePointerHub>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = store().lock() {
        guard.remove(&session_id);
    }
}

fn with_hub<R>(session_id: u64, f: impl FnOnce(&PhonePointerHub) -> R) -> R {
    if let Ok(guard) = store().lock() {
        if let Some(hub) = guard.get(&session_id) {
            return f(hub);
        }
    }
    f(&PhonePointerHub::default())
}

fn with_hub_mut<R>(session_id: u64, f: impl FnOnce(&mut PhonePointerHub) -> R) -> R {
    match store().lock() {
        Ok(mut guard) => f(guard.entry(session_id).or_default()),
        Err(_) => f(&mut PhonePointerHub::default()),
    }
}

fn target_lock_key(target: &GrabTarget) -> String {
    match target {
        GrabTarget::Follower(id) => format!("follower:{id}"),
        GrabTarget::AmbientPiece(id) => format!("piece:{id}"),
    }
}

fn rect_contains_margin(rect: [f64; 4], pt: [f64; 2], margin: f64) -> bool {
    pt[0] >= rect[0] - margin
        && pt[0] <= rect[0] + rect[2].max(0.01) + margin
        && pt[1] >= rect[1] - margin
        && pt[1] <= rect[1] + rect[3].max(0.01) + margin
}

fn local_uv_in_rect(rect: [f64; 4], pt: [f64; 2]) -> [f64; 2] {
    [
        ((pt[0] - rect[0]) / rect[2].max(1e-4)).clamp(0.0, 1.0),
        ((pt[1] - rect[1]) / rect[3].max(1e-4)).clamp(0.0, 1.0),
    ]
}

fn surface_display_name(surf: &lumap_core::project::Surface) -> String {
    surf.nicknames
        .first()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&surf.id)
        .to_string()
}

impl Editor {
    /// Mapped room surfaces with normalised `[x, y, w, h]` bounds for the Phone Remote map
    /// and dark-room pointer pad.
    #[must_use]
    pub fn remote_room_surfaces(&self) -> Vec<RemoteRoomSurface> {
        let n_out = self.project.outputs.len().max(1) as f64;
        self.project
            .surfaces
            .iter()
            .map(|s| {
                let out_idx = self
                    .project
                    .outputs
                    .iter()
                    .position(|o| o.id == s.output)
                    .unwrap_or(0) as f64;
                let (mut min_x, mut min_y, mut max_x, mut max_y) =
                    (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
                for p in &s.warp.points() {
                    if p.x.is_finite() && p.y.is_finite() {
                        min_x = min_x.min(p.x);
                        min_y = min_y.min(p.y);
                        max_x = max_x.max(p.x);
                        max_y = max_y.max(p.y);
                    }
                }
                let rect = if min_x > max_x || min_y > max_y {
                    [out_idx / n_out, 0.0, 1.0 / n_out, 1.0]
                } else {
                    [
                        ((out_idx + min_x.clamp(0.0, 1.0)) / n_out).clamp(0.0, 1.0),
                        min_y.clamp(0.0, 1.0),
                        ((max_x - min_x).clamp(0.08, 1.0) / n_out).clamp(0.04, 1.0),
                        (max_y - min_y).clamp(0.08, 1.0),
                    ]
                };
                RemoteRoomSurface {
                    id: s.id.clone(),
                    name: surface_display_name(s),
                    rect,
                }
            })
            .collect()
    }

    /// Unified inventory of items currently sitting on mapped walls for the Phone Remote's
    /// "On the Wall" map and contextual item bottom sheet.
    #[must_use]
    pub fn remote_wall_items(&self) -> Vec<RemoteWallItem> {
        let mut out = Vec::new();
        let prefs = self.widget_control_prefs();
        let name_of = |sid: &str| {
            self.project
                .surface(sid)
                .map_or_else(|| sid.to_string(), surface_display_name)
        };
        for (idx, piece) in self.project.ambient.pieces.iter().enumerate() {
            out.push(self.piece_wall_item(idx, piece, &prefs, &name_of));
        }
        self.collect_follower_items(&prefs, &name_of, &mut out);
        self.collect_pin_items(&prefs, &name_of, &mut out);
        self.collect_button_and_companion_items(&prefs, &name_of, &mut out);
        out
    }

    fn piece_wall_item(
        &self,
        idx: usize,
        piece: &lumap_core::project::Piece,
        prefs: &WidgetControlPrefs,
        name_of: &impl Fn(&str) -> String,
    ) -> RemoteWallItem {
        let src_kind = self.project.source(&piece.source).map(|s| &s.kind);
        let mut pills = Vec::new();
        if !piece.visible {
            pills.push("Hidden".into());
        }
        if piece.backdrop {
            pills.push("Backdrop".into());
        }
        if piece.audio.enabled {
            pills.push(format!("Chime: {}", piece.audio.chime_interval.label()));
        }
        let anchor_f64 = piece.zone.map(|z| [z.x + z.w * 0.5, z.y + z.h * 0.5]);
        let anchor_f32 = anchor_f64.map_or([0.5, 0.5], |a| [a[0] as f32, a[1] as f32]);
        let target = MenuTargetKind::AmbientPiece {
            id: piece.id.clone(),
            label: piece.id.clone(),
            surface_id: piece.surface.clone(),
            anchor: anchor_f32,
            visible: piece.visible,
        };
        RemoteWallItem {
            id: piece.id.clone(),
            kind: WallItemKind::Piece,
            label: piece.id.clone(),
            surface_id: piece.surface.clone(),
            surface_name: name_of(&piece.surface),
            visible: piece.visible,
            zone: piece.zone.map(|z| [z.x, z.y, z.w, z.h]),
            anchor: anchor_f64,
            status_pills: pills,
            audio_preset: serde_json::to_value(piece.audio.preset)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string)),
            audio_muted: Some(!piece.audio.enabled),
            audio_volume: Some(piece.audio.volume),
            chime_label: Some(piece.audio.chime_interval.label()),
            is_clock: matches!(src_kind, Some(SourceKind::Clock { .. })),
            z_index: Some(idx),
            widget_kind: match src_kind {
                Some(SourceKind::Widget(w)) => serde_json::to_value(w.kind)
                    .ok()
                    .and_then(|v| v.as_str().map(str::to_string)),
                Some(SourceKind::Clock { .. }) => Some("clock".into()),
                _ => None,
            },
            widget_deck: deck_for_menu_target(&self.project, &target, prefs),
            ..RemoteWallItem::default()
        }
    }

    fn collect_follower_items(
        &self,
        prefs: &WidgetControlPrefs,
        name_of: &impl Fn(&str) -> String,
        out: &mut Vec<RemoteWallItem>,
    ) {
        for slot in &self.project.followers.slots {
            let sid = self
                .follower_current_surface(&slot.id)
                .or_else(|| slot.pinned_surface.clone())
                .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()))
                .unwrap_or_default();
            let pinned = slot.pinned_surface.is_some();
            let label = if slot.name.trim().is_empty() {
                slot.id.clone()
            } else {
                slot.name.clone()
            };
            let target = MenuTargetKind::Follower {
                id: slot.id.clone(),
                name: label.clone(),
                surface_id: sid.clone(),
                anchor: [0.5, 0.5],
                pinned,
            };
            out.push(RemoteWallItem {
                id: slot.id.clone(),
                kind: WallItemKind::Follower,
                label,
                surface_id: sid.clone(),
                surface_name: name_of(&sid),
                visible: true,
                pinned,
                locked: pinned,
                anchor: Some([0.5, 0.5]),
                widget_kind: Some("follower".into()),
                widget_deck: deck_for_menu_target(&self.project, &target, prefs),
                status_pills: vec![
                    "Follower".into(),
                    if pinned { "Pinned" } else { "Auto-follow" }.into(),
                ],
                ..RemoteWallItem::default()
            });
        }
    }

    fn collect_pin_items(
        &self,
        prefs: &WidgetControlPrefs,
        name_of: &impl Fn(&str) -> String,
        out: &mut Vec<RemoteWallItem>,
    ) {
        let now_unix = now_unix_secs();
        for pin in self
            .project
            .memory_pins
            .pins
            .iter()
            .filter(|p| !p.dismissed)
        {
            let rem = pin.remaining_secs(now_unix);
            let mut pills = vec!["Note".into()];
            if let Some(r) = rem {
                pills.push(if r <= 0 {
                    "Due".into()
                } else if r >= 60 {
                    format!("{}m left", (r + 59) / 60)
                } else {
                    format!("{r}s left")
                });
            }
            if let Some(z) = &pin.zone {
                pills.push(format!("Zone: {z}"));
            }
            let target = MenuTargetKind::MemoryPin {
                id: pin.id.clone(),
                title: pin.text.clone(),
                surface_id: pin.surface_id.clone(),
                anchor: pin.anchor,
                has_timer: rem.is_some(),
            };
            out.push(RemoteWallItem {
                id: pin.id.clone(),
                kind: WallItemKind::Pin,
                label: pin.text.clone(),
                surface_id: pin.surface_id.clone(),
                surface_name: name_of(&pin.surface_id),
                visible: true,
                pinned: true,
                anchor: Some([f64::from(pin.anchor[0]), f64::from(pin.anchor[1])]),
                status_pills: pills,
                pin_text: Some(pin.text.clone()),
                pin_zone: pin.zone.clone(),
                pin_timer_secs: rem,
                widget_kind: Some("memory_pin".into()),
                widget_deck: deck_for_menu_target(&self.project, &target, prefs),
                ..RemoteWallItem::default()
            });
        }
    }

    fn collect_button_and_companion_items(
        &self,
        prefs: &WidgetControlPrefs,
        name_of: &impl Fn(&str) -> String,
        out: &mut Vec<RemoteWallItem>,
    ) {
        for btn in self.wall_buttons_config().buttons {
            let mut pills = vec!["Wall button".into()];
            if !btn.enabled {
                pills.push("Disabled".into());
            }
            let target = MenuTargetKind::WallButton {
                id: btn.id.clone(),
                label: btn.label.clone(),
                surface_id: btn.surface_id.clone(),
                anchor: btn.anchor,
            };
            out.push(RemoteWallItem {
                id: btn.id.clone(),
                kind: WallItemKind::WallButton,
                label: btn.label.clone(),
                surface_id: btn.surface_id.clone(),
                surface_name: name_of(&btn.surface_id),
                visible: btn.enabled,
                pinned: true,
                anchor: Some([f64::from(btn.anchor[0]), f64::from(btn.anchor[1])]),
                status_pills: pills,
                button_enabled: Some(btn.enabled),
                widget_kind: Some("wall_button".into()),
                widget_deck: deck_for_menu_target(&self.project, &target, prefs),
                ..RemoteWallItem::default()
            });
        }
        if self.project.companion.enabled {
            let snap = self.companion_api_json();
            let sid = snap["placement"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()))
                .unwrap_or_default();
            let name = snap["name"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Companion")
                .to_string();
            let mut pills = vec!["Companion".into()];
            if snap["quiet"].as_bool() == Some(true) {
                pills.push("Quiet".into());
            }
            out.push(RemoteWallItem {
                id: "companion".into(),
                kind: WallItemKind::Companion,
                label: name,
                surface_id: sid.clone(),
                surface_name: name_of(&sid),
                visible: snap["ambient_showing"].as_bool() != Some(false),
                anchor: Some([0.5, 0.5]),
                status_pills: pills,
                widget_kind: Some("companion".into()),
                ..RemoteWallItem::default()
            });
        }
    }

    /// Snapshot of all connected phone pointers (up to 4 slots) for `/api/state` and the
    /// desktop `Controllers & Pointer` panel.
    #[must_use]
    pub fn remote_phone_pointers(&self) -> Vec<RemotePhonePointer> {
        with_hub(self.session_id, |hub| {
            let mut out: Vec<RemotePhonePointer> = hub
                .entries
                .values()
                .map(|e| RemotePhonePointer {
                    slot: e.slot,
                    client_id: e.client_id.clone(),
                    label: e.label.clone(),
                    mode: e.mode,
                    active: e.active,
                    locked_beam: e.locked_beam,
                    x: e.pos[0],
                    y: e.pos[1],
                    rgb: player_rgb(e.slot.saturating_add(1)),
                    aim_surface_id: e.aim_surface_id.clone(),
                    aim_piece_id: e.aim_piece_id.clone(),
                    grabbing_id: e.grabbing.as_ref().map(|g| match &g.target {
                        GrabTarget::Follower(id) | GrabTarget::AmbientPiece(id) => id.clone(),
                    }),
                })
                .collect();
            out.sort_by_key(|p| p.slot);
            out
        })
    }

    /// Vision OSC `/lumap/pad/<slot>/point` packets for active connected phone pointers.
    #[must_use]
    pub fn phone_pointer_osc_packets(&self) -> Vec<(String, Vec<f32>)> {
        self.remote_phone_pointers()
            .into_iter()
            .map(|p| {
                let mode_f = if p.mode == PhonePointerMode::Gyro {
                    1.0
                } else {
                    0.0
                };
                (
                    format!("/lumap/pad/{}/point", p.slot),
                    vec![
                        p.x as f32,
                        p.y as f32,
                        if p.active { 1.0 } else { 0.0 },
                        mode_f,
                    ],
                )
            })
            .collect()
    }

    fn resolve_aim_target(
        &self,
        pos: [f64; 2],
        surfaces: &[RemoteRoomSurface],
    ) -> (Option<String>, Option<String>, Option<GrabTarget>) {
        let hit = surfaces
            .iter()
            .rev()
            .find(|s| rect_contains_margin(s.rect, pos, 0.0))
            .or_else(|| {
                surfaces
                    .iter()
                    .rev()
                    .find(|s| rect_contains_margin(s.rect, pos, SURFACE_SNAP_MARGIN))
            });
        let Some(surf) = hit else {
            return (None, None, None);
        };
        let uv = local_uv_in_rect(surf.rect, pos);
        for btn in self.wall_buttons_config().buttons {
            if btn.enabled && btn.surface_id == surf.id {
                let d = (uv[0] - f64::from(btn.anchor[0])).hypot(uv[1] - f64::from(btn.anchor[1]));
                if d <= 0.14 {
                    return (Some(surf.id.clone()), Some(btn.id), None);
                }
            }
        }
        for piece in self.project.ambient.pieces.iter().rev() {
            if piece.surface == surf.id && piece.visible {
                let inside = piece.zone.is_none_or(|z| {
                    uv[0] >= z.x && uv[0] <= z.x + z.w && uv[1] >= z.y && uv[1] <= z.y + z.h
                });
                if inside {
                    return (
                        Some(surf.id.clone()),
                        Some(piece.id.clone()),
                        Some(GrabTarget::AmbientPiece(piece.id.clone())),
                    );
                }
            }
        }
        for slot in &self.project.followers.slots {
            if self.follower_current_surface(&slot.id).as_deref() == Some(&surf.id) {
                return (
                    Some(surf.id.clone()),
                    Some(slot.id.clone()),
                    Some(GrabTarget::Follower(slot.id.clone())),
                );
            }
        }
        (Some(surf.id.clone()), None, None)
    }

    /// Processes a coalesced monotonic phone pointer packet (`POST /api/pointer/phone`).
    pub fn apply_phone_pointer(
        &mut self,
        input: &PhonePointerInput,
        now_s: f64,
    ) -> Result<bool, String> {
        // The server names who a pointer belongs to; a packet that does not say is never
        // filed under the tag in its body.
        if input.owner.trim().is_empty() {
            return Err("A phone pointer needs the phone or seat it belongs to.".into());
        }
        let surfaces = self.remote_room_surfaces();
        let mut stale_settle: Option<(GrabTarget, String)> = None;
        let step = with_hub_mut(
            self.session_id,
            |hub| -> Result<Option<PointerStep>, String> {
                stale_settle = park_idle_pointers(hub, &input.owner, now_s);
                ensure_pointer_slot(hub, input, now_s)?;
                let entry = hub
                    .entries
                    .get_mut(&input.owner)
                    .ok_or_else(|| "pointer missing".to_string())?;
                if input.seq <= entry.last_seq {
                    return Ok(None);
                }
                Ok(Some(step_pointer_entry(entry, input, now_s)))
            },
        )?;
        if let Some((target, surface)) = stale_settle {
            self.commit_phone_grab_drop(&target, &surface);
        }
        let Some(step) = step else {
            return Ok(false);
        };
        let (aim_surf, aim_piece, grab_candidate) = self.resolve_aim_target(step.pos, &surfaces);
        let outcome = with_hub_mut(self.session_id, |hub| {
            apply_grab_state(
                hub,
                input,
                aim_surf.as_deref(),
                aim_piece.as_deref(),
                grab_candidate,
            )
        })?;
        if let Some((target, dest)) = outcome.drop_commit {
            self.commit_phone_grab_drop(&target, &dest);
        }
        for (surf, ev) in outcome.sfx_events {
            let _ = self.play_widget_event_sfx(Some(&surf), None, ev);
        }
        self.handle_phone_pointer_action(
            input,
            &step,
            aim_surf.as_deref(),
            aim_piece.as_deref(),
            now_s,
        );
        self.remote_dirty = true;
        Ok(true)
    }

    fn handle_phone_pointer_action(
        &mut self,
        input: &PhonePointerInput,
        step: &PointerStep,
        aim_surf: Option<&str>,
        aim_piece: Option<&str>,
        now_s: f64,
    ) {
        let moved = (step.pos[0] - step.prev_pos[0]).hypot(step.pos[1] - step.prev_pos[1]);
        if step.active && moved > 1e-4 {
            let crossed = step.prev_surface.as_deref() != aim_surf && aim_surf.is_some();
            let _ = self.tick_gyro_audio(
                1.0 / 30.0,
                Some(step.pos),
                (moved * 30.0).min(12.0),
                true,
                false,
                crossed,
                usize::from(step.slot),
            );
        }
        match input.action {
            Some(PhonePointerAction::QuickPin) => {
                let target_surf = aim_surf
                    .map(str::to_string)
                    .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()));
                if let Some(surf) = target_surf {
                    let _ = self.add_memory_pin(&surf, [0.5, 0.5], "Quick note", None, None, None);
                }
            }
            Some(PhonePointerAction::Select) => {
                if let Some(pid) = aim_piece {
                    if let Some(btn) = self
                        .wall_buttons_config()
                        .buttons
                        .into_iter()
                        .find(|b| b.id == pid)
                    {
                        let _ = self.execute_wall_rule_action(&btn.action, now_s);
                    }
                }
            }
            Some(PhonePointerAction::Menu) => {
                let target = aim_piece.and_then(|pid| {
                    self.project
                        .ambient
                        .pieces
                        .iter()
                        .find(|p| p.id == pid)
                        .map(|p| MenuTargetKind::AmbientPiece {
                            id: p.id.clone(),
                            label: p.id.clone(),
                            surface_id: p.surface.clone(),
                            anchor: [0.5, 0.5],
                            visible: p.visible,
                        })
                });
                let _ = self.tick_spatial_menu_with(&SpatialMenuTickInput {
                    dt_ms: 33,
                    now_s,
                    gyro: Some((step.pos, step.active, input.recenter)),
                    open_target: target,
                    ..Default::default()
                });
            }
            _ => {}
        }
    }

    fn commit_phone_grab_drop(&mut self, target: &GrabTarget, dest_surface: &str) {
        if self.project.surface(dest_surface).is_none() {
            return;
        }
        let _ = self.play_widget_event_sfx(Some(dest_surface), None, SpatialSoundEvent::Drop);
        match target {
            GrabTarget::Follower(slot_id) => {
                let _ = self.pin_follower_slot(slot_id, Some(dest_surface));
            }
            GrabTarget::AmbientPiece(piece_id) => {
                let dest = dest_surface.to_string();
                edit_piece(self, &format!("Move {piece_id}"), piece_id, move |pc| {
                    pc.surface = dest;
                });
            }
        }
    }
}

fn park_idle_pointers(
    hub: &mut PhonePointerHub,
    active_client: &str,
    now_s: f64,
) -> Option<(GrabTarget, String)> {
    let expired: Vec<String> = hub
        .entries
        .iter()
        .filter(|(cid, e)| {
            *cid != active_client
                && (now_s - e.last_seen_s) > POINTER_IDLE_SECS
                && (e.active || e.grabbing.is_some())
        })
        .map(|(cid, _)| cid.clone())
        .collect();
    let mut settle = None;
    for cid in expired {
        if let Some(entry) = hub.entries.get_mut(&cid) {
            entry.active = false;
            entry.locked_beam = false;
            if let Some(g) = entry.grabbing.take() {
                hub.grab_locks.remove(&target_lock_key(&g.target));
                settle = Some((g.target, g.last_valid_surface));
            }
        }
    }
    settle
}

fn ensure_pointer_slot(
    hub: &mut PhonePointerHub,
    input: &PhonePointerInput,
    now_s: f64,
) -> Result<(), String> {
    if let Some(entry) = hub.entries.get_mut(&input.owner) {
        // The page may pick a new tag (a reload); the pointer stays the caller's.
        input.client_id.clone_into(&mut entry.client_id);
        return Ok(());
    }
    if hub.entries.len() >= MAX_PHONE_POINTERS {
        let evict = hub
            .entries
            .iter()
            .filter(|(_, e)| !e.active && e.grabbing.is_none())
            .min_by(|(_, a), (_, b)| a.last_seen_s.total_cmp(&b.last_seen_s))
            .map(|(owner, _)| owner.clone())
            .ok_or_else(|| "All 4 phone pointer slots are currently active.".to_string())?;
        hub.entries.remove(&evict);
    }
    let used: Vec<u8> = hub.entries.values().map(|e| e.slot).collect();
    let slot = (0..MAX_PHONE_POINTERS as u8)
        .find(|s| !used.contains(s))
        .unwrap_or(0);
    hub.entries.insert(
        input.owner.clone(),
        PhonePointerEntry {
            slot,
            client_id: input.client_id.clone(),
            label: format!("Phone {}", slot + 1),
            mode: input.mode,
            last_seq: 0,
            pos: [0.5, 0.5],
            vel: [0.0, 0.0],
            active: false,
            locked_beam: false,
            aim_surface_id: None,
            aim_piece_id: None,
            grabbing: None,
            last_seen_s: now_s,
        },
    );
    Ok(())
}

fn step_pointer_entry(
    entry: &mut PhonePointerEntry,
    input: &PhonePointerInput,
    now_s: f64,
) -> PointerStep {
    let first_packet = entry.last_seq == 0;
    entry.last_seq = input.seq;
    entry.last_seen_s = now_s;
    entry.mode = input.mode;
    let (prev_pos, prev_surface) = (entry.pos, entry.aim_surface_id.clone());
    if input.recenter {
        entry.pos = [0.5, 0.5];
        entry.vel = [0.0, 0.0];
    } else if let (Some(ax), Some(ay)) = (input.abs_x, input.abs_y) {
        let (tx, ty) = (ax.clamp(0.0, 1.0), ay.clamp(0.0, 1.0));
        entry.pos = if first_packet {
            [tx, ty]
        } else {
            [
                (entry.pos[0] + (tx - entry.pos[0]) * EMA_ALPHA).clamp(0.0, 1.0),
                (entry.pos[1] + (ty - entry.pos[1]) * EMA_ALPHA).clamp(0.0, 1.0),
            ]
        };
    } else if input.dx.is_some() || input.dy.is_some() {
        let rdx = input
            .dx
            .unwrap_or(0.0)
            .clamp(-MAX_STEP_DELTA, MAX_STEP_DELTA);
        let rdy = input
            .dy
            .unwrap_or(0.0)
            .clamp(-MAX_STEP_DELTA, MAX_STEP_DELTA);
        entry.vel[0] = entry.vel[0] * (1.0 - EMA_ALPHA) + rdx * EMA_ALPHA;
        entry.vel[1] = entry.vel[1] * (1.0 - EMA_ALPHA) + rdy * EMA_ALPHA;
        entry.pos = [
            (entry.pos[0] + entry.vel[0]).clamp(0.0, 1.0),
            (entry.pos[1] + entry.vel[1]).clamp(0.0, 1.0),
        ];
    }
    if input.sleep {
        entry.active = false;
        entry.locked_beam = false;
        entry.vel = [0.0, 0.0];
    } else {
        entry.active = input.active || input.locked_beam;
        entry.locked_beam = input.locked_beam;
    }
    PointerStep {
        slot: entry.slot,
        pos: entry.pos,
        prev_pos,
        prev_surface,
        active: entry.active,
    }
}

fn apply_grab_state(
    hub: &mut PhonePointerHub,
    input: &PhonePointerInput,
    aim_surf: Option<&str>,
    aim_piece: Option<&str>,
    grab_candidate: Option<GrabTarget>,
) -> Result<GrabOutcome, String> {
    let (mut sfx_events, mut drop_commit) = (Vec::new(), None);
    let Some(entry) = hub.entries.get_mut(&input.owner) else {
        return Ok(GrabOutcome {
            drop_commit,
            sfx_events,
        });
    };
    entry.aim_surface_id = aim_surf.map(str::to_string);
    entry.aim_piece_id = aim_piece.map(str::to_string);

    let want_cancel = input.action == Some(PhonePointerAction::Cancel);
    let want_drop = input.sleep
        || input.grab == Some(false)
        || input.action == Some(PhonePointerAction::Drop)
        || (input.action == Some(PhonePointerAction::GrabToggle) && entry.grabbing.is_some());
    let want_start = !input.sleep
        && (input.grab == Some(true)
            || (input.action == Some(PhonePointerAction::GrabToggle) && entry.grabbing.is_none()));

    if want_cancel {
        if let Some(g) = entry.grabbing.take() {
            hub.grab_locks.remove(&target_lock_key(&g.target));
            sfx_events.push((g.origin_surface, SpatialSoundEvent::Cancel));
        }
    } else if want_drop {
        if let Some(g) = entry.grabbing.take() {
            hub.grab_locks.remove(&target_lock_key(&g.target));
            drop_commit = Some((g.target, g.last_valid_surface));
        }
    } else if want_start && entry.grabbing.is_none() {
        if let (Some(target), Some(surf)) = (grab_candidate, aim_surf) {
            let key = target_lock_key(&target);
            if hub.grab_locks.get(&key).is_some_and(|o| o != &input.owner) {
                return Err("That item is being moved by another phone.".into());
            }
            hub.grab_locks.insert(key, input.owner.clone());
            entry.grabbing = Some(PhoneGrabState {
                target,
                origin_surface: surf.to_string(),
                last_valid_surface: surf.to_string(),
            });
            sfx_events.push((surf.to_string(), SpatialSoundEvent::Grab));
        }
    } else if let (Some(ref mut g), Some(new_surf)) = (&mut entry.grabbing, aim_surf) {
        if new_surf != g.last_valid_surface {
            g.last_valid_surface = new_surf.to_string();
            sfx_events.push((new_surf.to_string(), SpatialSoundEvent::Snap));
        }
    }
    Ok(GrabOutcome {
        drop_commit,
        sfx_events,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "phone_pointer_tests.rs"]
mod tests;
