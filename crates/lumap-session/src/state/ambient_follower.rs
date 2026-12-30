//! Named logical follower slots, smooth surface crossfades, and per-zone layout overrides.

use super::Editor;
use lumap_core::companion::COMPANION_SOURCE_ID;
use lumap_core::follower::{FollowerConfig, FollowerSlot, ZoneOverride, ZonePreset};
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::Project;
use lumap_core::undo::Command;
use lumap_core::warp::WarpKind;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

const ZONE_FADE_SECS: f64 = 0.4;

/// Live status of one follower slot for UI pills and phone remote integration.
#[derive(Debug, Clone, PartialEq)]
pub struct FollowerRemoteStatus {
    /// Slot id (e.g. `"primary"`, `"companion"`).
    pub id: String,
    /// Human-friendly display name.
    pub name: String,
    /// Bound live source id or `__companion__`.
    pub source: String,
    /// Current dominant surface id (`None` if no mapped surfaces exist).
    pub current_surface: Option<String>,
    /// Globally pinned surface id (`Some` when **Pin here** is active).
    pub pinned_surface: Option<String>,
    /// True when globally pinned (**Pin here**).
    pub pinned: bool,
    /// Active camera zone id if inside a zone.
    pub active_zone: Option<String>,
    /// Active crossfade weights across surfaces `(surface_id, weight 0..=1)`.
    pub weights: Vec<(String, f64)>,
}

#[derive(Debug, Clone, Default)]
struct SlotTransition {
    current: Option<String>,
    previous: Option<String>,
    started_at: Option<f64>,
    duration_s: f64,
    mix: f64,
}

impl SlotTransition {
    fn advance(&mut self, now: f64) -> bool {
        let Some(t0) = self.started_at else {
            return false;
        };
        let elapsed = (now - t0).max(0.0);
        let t = if self.duration_s <= 1e-6 {
            1.0
        } else {
            (elapsed / self.duration_s).clamp(0.0, 1.0)
        };
        let next_mix = t * t * (3.0 - 2.0 * t);
        let moved = (next_mix - self.mix).abs() > 1e-6;
        self.mix = next_mix;
        if t >= 1.0 {
            self.previous = None;
            self.started_at = None;
            self.mix = 1.0;
        }
        moved
    }

    fn weights(&self) -> Vec<(String, f64)> {
        match (&self.previous, &self.current) {
            (Some(prev), Some(curr)) if prev != curr && self.mix < 1.0 - 1e-6 => {
                vec![
                    (prev.clone(), (1.0 - self.mix).clamp(0.0, 1.0)),
                    (curr.clone(), self.mix.clamp(0.0, 1.0)),
                ]
            }
            (_, Some(curr)) => vec![(curr.clone(), 1.0)],
            _ => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct SurfaceFade {
    current: f64,
    target: f64,
    last_t: f64,
    duration_s: f64,
}

impl SurfaceFade {
    fn advance(&mut self, now: f64) -> bool {
        let dt = (now - self.last_t).max(0.0);
        self.last_t = now;
        if (self.current - self.target).abs() <= 1e-6 {
            self.current = self.target;
            return false;
        }
        let step = if self.duration_s <= 1e-6 {
            1.0
        } else {
            (dt / self.duration_s).clamp(0.0, 1.0)
        };
        if self.current < self.target {
            self.current = (self.current + step).min(self.target);
        } else {
            self.current = (self.current - step).max(self.target);
        }
        true
    }
}

#[derive(Debug, Clone, Default)]
struct FollowerRuntime {
    active_zone: Option<String>,
    pending_zone: Option<(Option<String>, f64)>,
    focus_pos: Option<[f64; 2]>,
    slots: HashMap<String, SlotTransition>,
    activated_surfaces: HashMap<String, SurfaceFade>,
}

fn runtime_store() -> &'static Mutex<HashMap<u64, FollowerRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, FollowerRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(in crate::state) fn drop_session(session_id: u64) {
    if let Ok(mut guard) = runtime_store().lock() {
        guard.remove(&session_id);
    }
}

fn with_runtime<R>(session_id: u64, f: impl FnOnce(&FollowerRuntime) -> R) -> R {
    let Ok(guard) = runtime_store().lock() else {
        return f(&FollowerRuntime::default());
    };
    match guard.get(&session_id) {
        Some(rt) => f(rt),
        None => f(&FollowerRuntime::default()),
    }
}

fn with_runtime_mut<R>(session_id: u64, f: impl FnOnce(&mut FollowerRuntime) -> R) -> R {
    let Ok(mut guard) = runtime_store().lock() else {
        let mut fallback = FollowerRuntime::default();
        return f(&mut fallback);
    };
    let rt = guard.entry(session_id).or_default();
    f(rt)
}

#[derive(Debug, Clone)]
struct SetFollowers {
    before: FollowerConfig,
    after: FollowerConfig,
}

impl Command<Project> for SetFollowers {
    fn apply(&self, p: &mut Project) {
        p.followers = self.after.clone();
    }
    fn revert(&self, p: &mut Project) {
        p.followers = self.before.clone();
    }
    fn coalesce_key(&self) -> Option<String> {
        Some("followers".into())
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after = l.after.clone();
                true
            }
            None => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn point_in_polygon(pt: [f64; 2], poly: &[Vec2]) -> bool {
    if poly.len() < 3 {
        return false;
    }
    let (px, py) = (pt[0], pt[1]);
    let mut inside = false;
    let mut j = poly.len() - 1;
    for (i, vi) in poly.iter().enumerate() {
        let vj = poly[j];
        let crosses = (vi.y > py) != (vj.y > py);
        if crosses {
            let denom = vj.y - vi.y;
            let x_hit = if denom.abs() < 1e-12 {
                vi.x
            } else {
                (vj.x - vi.x) * (py - vi.y) / denom + vi.x
            };
            if px < x_hit {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn warp_center(warp: &WarpKind) -> [f64; 2] {
    match warp {
        WarpKind::Quad(q) => {
            let sum = q
                .corners
                .iter()
                .fold([0.0, 0.0], |acc, c| [acc[0] + c.x, acc[1] + c.y]);
            [sum[0] / 4.0, sum[1] / 4.0]
        }
        WarpKind::Bezier(b) => {
            if b.control_points.is_empty() {
                return [0.5, 0.5];
            }
            let n = b.control_points.len() as f64;
            let sum = b
                .control_points
                .iter()
                .fold([0.0, 0.0], |acc, c| [acc[0] + c.x, acc[1] + c.y]);
            [sum[0] / n, sum[1] / n]
        }
    }
}

fn surface_room_pos(project: &Project, surface_id: &str) -> [f64; 2] {
    let Some(surface) = project.surface(surface_id) else {
        return [0.5, 0.5];
    };
    let center = warp_center(&surface.warp);
    let n_out = project.outputs.len().max(1);
    let out_idx = project
        .outputs
        .iter()
        .position(|o| o.id == surface.output)
        .unwrap_or(0);
    let x = (out_idx as f64 + center[0].clamp(0.0, 1.0)) / n_out as f64;
    [x.clamp(0.0, 1.0), center[1].clamp(0.0, 1.0)]
}

fn candidates_for_slot(project: &Project, slot: &FollowerSlot) -> Vec<String> {
    if slot.surfaces.is_empty() {
        project.surfaces.iter().map(|s| s.id.clone()).collect()
    } else {
        slot.surfaces
            .iter()
            .filter(|id| project.surface(id).is_some())
            .cloned()
            .collect()
    }
}

fn desired_surface_for_slot(
    project: &Project,
    slot: &FollowerSlot,
    active_zone: Option<&str>,
    focus_pos: Option<[f64; 2]>,
    current: Option<&str>,
    hysteresis: f32,
) -> Option<String> {
    if let Some(pinned) = &slot.pinned_surface {
        if project.surface(pinned).is_some() {
            return Some(pinned.clone());
        }
    }
    if let Some(zone_id) = active_zone {
        if let Some(ov) = project.followers.zone_override(zone_id) {
            if let Some(zone_pin) = ov.pin_followers.get(&slot.id) {
                if project.surface(zone_pin).is_some() {
                    return Some(zone_pin.clone());
                }
            }
        }
    }
    let candidates = candidates_for_slot(project, slot);
    if candidates.is_empty() {
        return None;
    }
    let Some(pos) = focus_pos else {
        return current
            .filter(|c| candidates.iter().any(|x| x == c))
            .map(str::to_string)
            .or_else(|| candidates.into_iter().next());
    };
    let dist_to = |surf_id: &str| {
        let sp = surface_room_pos(project, surf_id);
        (sp[0] - pos[0]).hypot(sp[1] - pos[1])
    };
    let mut best = candidates[0].clone();
    let mut best_dist = dist_to(&best);
    for c in candidates.iter().skip(1) {
        let d = dist_to(c);
        if d < best_dist {
            best_dist = d;
            best.clone_from(c);
        }
    }
    if let Some(curr) = current {
        if candidates.iter().any(|c| c == curr) && curr != best {
            let curr_dist = dist_to(curr);
            let margin = if hysteresis.is_finite() {
                f64::from(hysteresis.clamp(0.0, 0.5))
            } else {
                0.0
            };
            if best_dist + margin >= curr_dist {
                return Some(curr.to_string());
            }
        }
    }
    Some(best)
}

impl Editor {
    /// Edits follower configuration as one undo step without restarting active sources or companion state.
    pub fn edit_followers(&mut self, label: &str, f: impl FnOnce(&mut FollowerConfig)) -> bool {
        self.edit_followers_as(true, label, f)
    }

    /// Edits follower configuration, optionally coalescing slider drags until `commit` or [`Editor::commit`].
    pub fn edit_followers_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut FollowerConfig),
    ) -> bool {
        self.edit_followers_as(commit, "Edit followers", f)
    }

    fn edit_followers_as(
        &mut self,
        commit: bool,
        label: &str,
        f: impl FnOnce(&mut FollowerConfig),
    ) -> bool {
        let mut staged = self.project.followers.clone();
        f(&mut staged);
        let after = staged.sanitised();
        let before = self.project.followers.clone();
        if after == before {
            if commit {
                self.history.commit();
            }
            return false;
        }
        self.project.followers = after.clone();
        self.history
            .push_applied(Some(label.into()), Box::new(SetFollowers { before, after }));
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        let now = self.sources.time();
        let _ = self.tick_followers(now);
        if commit {
            self.keep_room_ambient();
        }
        true
    }

    /// Adds a new follower slot in one step (following across all mapped surfaces) and returns its id.
    pub fn add_follower_slot(&mut self, name: &str, source: &str) -> String {
        let default_name = if name.trim().is_empty() {
            if self.project.followers.slot("primary").is_none() {
                "Primary"
            } else if source == COMPANION_SOURCE_ID
                && self.project.followers.slot("companion").is_none()
            {
                "Companion"
            } else {
                "Follower"
            }
        } else {
            name.trim()
        };
        let id = self.project.followers.fresh_slot_id(default_name);
        let chosen_source = if source.trim().is_empty() {
            self.project
                .sources
                .first()
                .map_or_else(|| COMPANION_SOURCE_ID.to_string(), |s| s.id.clone())
        } else {
            source.trim().to_string()
        };
        let display = if name.trim().is_empty() {
            if id == "primary" {
                "Primary".to_string()
            } else if id == "companion" {
                "Companion".to_string()
            } else {
                id.clone()
            }
        } else {
            name.trim().to_string()
        };
        let id_out = id.clone();
        self.edit_followers("Add follower slot", move |cfg| {
            cfg.slots.push(FollowerSlot {
                id,
                name: display,
                source: chosen_source,
                surfaces: Vec::new(),
                pinned_surface: None,
            });
        });
        id_out
    }

    /// Removes a follower slot by id (undoable).
    pub fn remove_follower_slot(&mut self, id: &str) -> bool {
        if self.project.followers.slot(id).is_none() {
            return false;
        }
        let target = id.to_string();
        let ok = self.edit_followers("Remove follower slot", move |cfg| {
            cfg.slots.retain(|s| s.id != target);
            for ov in &mut cfg.zone_overrides {
                ov.pin_followers.remove(&target);
            }
        });
        if ok {
            with_runtime_mut(self.session_id, |rt| {
                rt.slots.remove(id);
            });
        }
        ok
    }

    /// Pins follower `id` onto `surface` (`None` pins it onto whichever wall it is currently on).
    pub fn pin_follower_slot(&mut self, id: &str, surface: Option<&str>) -> bool {
        let Some(target) = surface
            .map(str::to_string)
            .or_else(|| self.follower_current_surface(id))
            .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()))
        else {
            return false;
        };
        if self.project.surface(&target).is_none() {
            return false;
        }
        let slot_id = id.to_string();
        self.edit_followers("Pin follower", move |cfg| {
            if let Some(slot) = cfg.slot_mut(&slot_id) {
                slot.pinned_surface = Some(target);
            }
        })
    }

    /// Unpins follower `id` so it resumes following across walls and zone rules.
    pub fn unpin_follower_slot(&mut self, id: &str) -> bool {
        let slot_id = id.to_string();
        self.edit_followers("Unpin follower", move |cfg| {
            if let Some(slot) = cfg.slot_mut(&slot_id) {
                slot.pinned_surface = None;
            }
        })
    }

    /// Toggles **Pin here** vs **Following** for follower `id`.
    pub fn toggle_pin_follower(&mut self, id: &str) -> bool {
        let pinned = self
            .project
            .followers
            .slot(id)
            .is_some_and(|s| s.pinned_surface.is_some());
        if pinned {
            self.unpin_follower_slot(id)
        } else {
            self.pin_follower_slot(id, None)
        }
    }

    /// Pins every follower slot onto its current wall (**Pin here** global override).
    pub fn pin_all_followers_here(&mut self) -> bool {
        let current: Vec<(String, Option<String>)> = self
            .project
            .followers
            .slots
            .iter()
            .map(|s| {
                let wall = self
                    .follower_current_surface(&s.id)
                    .or_else(|| s.surfaces.first().cloned())
                    .or_else(|| self.project.surfaces.first().map(|x| x.id.clone()));
                (s.id.clone(), wall)
            })
            .collect();
        self.edit_followers("Pin all followers here", move |cfg| {
            for (id, wall) in current {
                if let (Some(slot), Some(w)) = (cfg.slot_mut(&id), wall) {
                    slot.pinned_surface = Some(w);
                }
            }
        })
    }

    /// Unpins every follower slot so all return to follow-me mode.
    pub fn unpin_all_followers(&mut self) -> bool {
        self.edit_followers("Resume following", |cfg| {
            for slot in &mut cfg.slots {
                slot.pinned_surface = None;
            }
        })
    }

    /// True if any follower slot is currently locked with **Pin here**.
    #[must_use]
    pub fn any_follower_pinned(&self) -> bool {
        self.project
            .followers
            .slots
            .iter()
            .any(|s| s.pinned_surface.is_some())
    }

    /// Current surface id for follower `id`.
    #[must_use]
    pub fn follower_current_surface(&self, id: &str) -> Option<String> {
        let slot = self.project.followers.slot(id)?;
        if let Some(pinned) = &slot.pinned_surface {
            if self.project.surface(pinned).is_some() {
                return Some(pinned.clone());
            }
        }
        with_runtime(self.session_id, |rt| {
            rt.slots
                .get(id)
                .and_then(|s| s.current.clone())
                .or_else(|| {
                    desired_surface_for_slot(
                        &self.project,
                        slot,
                        rt.active_zone.as_deref(),
                        rt.focus_pos.or_else(|| self.ambient.presence_pos()),
                        None,
                        self.project.followers.hysteresis,
                    )
                })
        })
    }

    /// Smooth crossfade weights `(surface_id, weight)` for follower `id`.
    #[must_use]
    pub fn follower_surface_weights(&self, id: &str) -> Vec<(String, f64)> {
        let Some(slot) = self.project.followers.slot(id) else {
            return Vec::new();
        };
        with_runtime(self.session_id, |rt| {
            if let Some(st) = rt.slots.get(id) {
                let w = st.weights();
                if !w.is_empty() {
                    return w;
                }
            }
            desired_surface_for_slot(
                &self.project,
                slot,
                rt.active_zone.as_deref(),
                rt.focus_pos.or_else(|| self.ambient.presence_pos()),
                None,
                self.project.followers.hysteresis,
            )
            .map_or_else(Vec::new, |s| vec![(s, 1.0)])
        })
    }

    /// Currently active camera zone id (`None` when in open follow-me mode).
    #[must_use]
    pub fn follower_active_zone(&self) -> Option<String> {
        with_runtime(self.session_id, |rt| rt.active_zone.clone())
    }

    /// Extra zone-only surfaces woken by the active zone override with their smooth mix `0..=1`.
    #[must_use]
    pub fn follower_activated_surfaces(&self) -> Vec<(String, f64)> {
        with_runtime(self.session_id, |rt| {
            let mut out: Vec<(String, f64)> = rt
                .activated_surfaces
                .iter()
                .filter(|(_, f)| f.current > 1e-4)
                .map(|(id, f)| (id.clone(), f.current.clamp(0.0, 1.0)))
                .collect();
            out.sort_by(|a, b| a.0.cmp(&b.0));
            out
        })
    }

    /// Enters `zone_id`, snapping zone-pinned followers (unless globally pinned) and waking
    /// `activate_surfaces` smoothly over the configured crossfade duration.
    pub fn enter_follower_zone(&mut self, zone_id: &str, now: f64) {
        self.set_follower_zone(Some(zone_id), now);
    }

    /// Leaves any active zone override and returns followers smoothly to follow-me mode.
    pub fn leave_follower_zone(&mut self, now: f64) {
        self.set_follower_zone(None, now);
    }

    /// Sets the active zone directly (`None` = follow-me mode) and starts smooth transitions at `now`.
    pub fn set_follower_zone(&mut self, zone_id: Option<&str>, now: f64) {
        let next = zone_id.map(str::to_string);
        with_runtime_mut(self.session_id, |rt| {
            rt.active_zone.clone_from(&next);
            rt.pending_zone = None;
        });
        let _ = self.tick_followers(now);
    }

    /// Feeds normalized room/camera coordinates `[x, y]` for follow-me routing and dwell-filtered zone entry.
    pub fn feed_follower_position(&mut self, pos: Option<[f64; 2]>, now: f64) {
        let hit_zone = pos.and_then(|pt| {
            self.project
                .camera
                .zones
                .iter()
                .find(|z| point_in_polygon(pt, &z.points))
                .map(|z| z.id.clone())
        });
        let dwell_s = f64::from(self.project.followers.dwell_ms.min(10_000)) / 1000.0;
        with_runtime_mut(self.session_id, |rt| {
            rt.focus_pos = pos;
            if hit_zone == rt.active_zone {
                rt.pending_zone = None;
                return;
            }
            if dwell_s <= 1e-6 {
                rt.active_zone = hit_zone;
                rt.pending_zone = None;
                return;
            }
            match &rt.pending_zone {
                Some((cand, since)) if *cand == hit_zone => {
                    if now - *since >= dwell_s {
                        rt.active_zone = hit_zone;
                        rt.pending_zone = None;
                    }
                }
                _ => {
                    rt.pending_zone = Some((hit_zone, now));
                }
            }
        });
        let _ = self.tick_followers(now);
    }

    /// Advances all follower crossfades and zone-activated surface fades to `now`.
    pub fn tick_followers(&mut self, now: f64) -> bool {
        if self.focus_should_freeze_followers() {
            return false;
        }
        let clean = self.project.followers.sanitised();
        let slowdown = f64::from(self.night_transition_slowdown());
        let duration_s = (f64::from(clean.effective_transition_ms()) / 1000.0) * slowdown;
        let presence_pos = self.ambient.presence_pos();
        let project = &self.project;

        let moved = with_runtime_mut(self.session_id, |rt| {
            let mut changed = false;
            let focus = rt.focus_pos.or(presence_pos);
            let active_zone = rt.active_zone.clone();

            for slot in &clean.slots {
                let entry = rt.slots.entry(slot.id.clone()).or_default();
                let desired = desired_surface_for_slot(
                    project,
                    slot,
                    active_zone.as_deref(),
                    focus,
                    entry.current.as_deref(),
                    clean.hysteresis,
                );
                if desired != entry.current {
                    if entry.current.is_none() {
                        entry.current = desired;
                        entry.previous = None;
                        entry.started_at = None;
                        entry.mix = 1.0;
                    } else {
                        entry.previous = entry.current.take();
                        entry.current = desired;
                        entry.started_at = Some(now);
                        entry.duration_s = duration_s;
                        entry.mix = 0.0;
                    }
                    changed = true;
                }
                if entry.advance(now) {
                    changed = true;
                }
            }

            let zone_activated: Vec<String> = active_zone
                .as_deref()
                .and_then(|zid| clean.zone_override(zid))
                .map(|ov| ov.activate_surfaces.clone())
                .unwrap_or_default();

            for (surf_id, fade) in &mut rt.activated_surfaces {
                fade.target = if zone_activated.iter().any(|s| s == surf_id) {
                    1.0
                } else {
                    0.0
                };
                fade.duration_s = ZONE_FADE_SECS * slowdown;
            }
            for surf_id in zone_activated {
                if project.surface(&surf_id).is_some() {
                    let fade =
                        rt.activated_surfaces
                            .entry(surf_id)
                            .or_insert_with(|| SurfaceFade {
                                current: 0.0,
                                target: 1.0,
                                last_t: now,
                                duration_s: ZONE_FADE_SECS * slowdown,
                            });
                    fade.target = 1.0;
                }
            }
            for fade in rt.activated_surfaces.values_mut() {
                if fade.advance(now) {
                    changed = true;
                }
            }
            rt.activated_surfaces
                .retain(|_, f| f.target > 0.0 || f.current > 1e-4);
            changed
        });
        if moved {
            self.invalidate_frame_scenes();
        }
        moved
    }

    /// Creates or updates a zone override from a built-in [`ZonePreset`] (`Desk`, `Kitchen`, `Bed`).
    pub fn apply_zone_preset(
        &mut self,
        preset: ZonePreset,
        pin_surface: &str,
        extra_surfaces: Vec<String>,
    ) -> bool {
        let zone_id = preset.zone_id().to_string();
        let pin_surface = pin_surface.to_string();
        let slot_ids: Vec<String> = self
            .project
            .followers
            .slots
            .iter()
            .map(|s| s.id.clone())
            .collect();
        self.edit_followers(
            &format!("Set {} zone override", preset.label()),
            move |cfg| {
                let mut pins = BTreeMap::new();
                if let Some(first) = slot_ids.first() {
                    if !pin_surface.is_empty() {
                        pins.insert(first.clone(), pin_surface);
                    }
                }
                let override_entry = ZoneOverride {
                    zone_id: zone_id.clone(),
                    pin_followers: pins,
                    activate_surfaces: extra_surfaces,
                };
                if let Some(existing) = cfg.zone_override_mut(&zone_id) {
                    *existing = override_entry;
                } else {
                    cfg.zone_overrides.push(override_entry);
                }
            },
        )
    }

    /// Removes a per-zone override by `zone_id` (undoable).
    pub fn remove_zone_override(&mut self, zone_id: &str) -> bool {
        if self.project.followers.zone_override(zone_id).is_none() {
            return false;
        }
        let target = zone_id.to_string();
        self.edit_followers("Remove zone override", move |cfg| {
            cfg.zone_overrides.retain(|z| z.zone_id != target);
        })
    }

    /// Snapshot of all follower slots and their current walls/weights for UI and phone remote.
    #[must_use]
    pub fn follower_statuses(&self) -> Vec<FollowerRemoteStatus> {
        let active_zone = self.follower_active_zone();
        self.project
            .followers
            .slots
            .iter()
            .map(|s| FollowerRemoteStatus {
                id: s.id.clone(),
                name: s.name.clone(),
                source: s.source.clone(),
                current_surface: self.follower_current_surface(&s.id),
                pinned_surface: s.pinned_surface.clone(),
                pinned: s.pinned_surface.is_some(),
                active_zone: active_zone.clone(),
                weights: self.follower_surface_weights(&s.id),
            })
            .collect()
    }

    /// Handles OSC/remote follower commands such as `/ambient/follower/<id>/pin`,
    /// `/lumap/follower/<id>/pin`, or `/ambient/follower/pin`.
    pub fn follower_osc_control(&mut self, rest: &[&str], value: &ParamValue, now: f64) -> bool {
        match rest {
            ["pin"] => match value.as_bool() {
                Some(true) => self.pin_all_followers_here(),
                Some(false) => self.unpin_all_followers(),
                None => {
                    if self.any_follower_pinned() {
                        self.unpin_all_followers()
                    } else {
                        self.pin_all_followers_here()
                    }
                }
            },
            [id, "pin"] => {
                if self.project.followers.slot(id).is_none() {
                    return false;
                }
                match value.as_bool() {
                    Some(true) => self.pin_follower_slot(id, None),
                    Some(false) => self.unpin_follower_slot(id),
                    None => self.toggle_pin_follower(id),
                }
            }
            ["zone"] => match value {
                ParamValue::Text(z) if z.trim().is_empty() => {
                    self.leave_follower_zone(now);
                    true
                }
                ParamValue::Text(z) => {
                    self.enter_follower_zone(z.trim(), now);
                    true
                }
                ParamValue::Bool(false) => {
                    self.leave_follower_zone(now);
                    true
                }
                _ => false,
            },
            _ => false,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_follower_tests.rs"]
mod tests;
