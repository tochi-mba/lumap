//! Per-camera, per-projector trust table: no camera gets a place on the wall without proof.

use crate::sighting::Sees;
use crate::state::Editor;
use lumap_core::project::LooksAt;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How much a camera may be trusted on one projector's wall right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallTrust {
    /// Never places dots, pens, shadows, or beam masks on this projector's wall.
    None,
    /// May report rough beam presence (left / middle / right) and whole-picture dimming, or last
    /// known places under daylight uncertainty, but not fine hand/pen/shape tracking.
    Rough,
    /// Proved by light and backed by this camera's own map at the current turn and size.
    Exact,
}

/// Which row of the camera trust table applies right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustKind {
    /// Proved by light (`Sees::All`) and backed by its own scan map.
    ProvedAndScanned,
    /// Proved by light (`Sees::All`), not yet scanned for this camera.
    ProvedNotScanned,
    /// Sees only part of the projector (`Sees::Part`); trusted inside its `where_mask` only.
    SeesPart,
    /// Does not see this projector (`Sees::No`), but sees another enabled projector.
    SeesOtherProjector,
    /// Sees two or more projectors separately, each with its own proof/map.
    SeesBoth,
    /// Sighting check was unsure (e.g. daylight); still room matches scan so rough places hold.
    CannotTell,
    /// Lost proof (camera nudged/moved, turned, zoomed, wrong size, or projector moved).
    LostProof,
    /// Whole camera picture is sliding (handheld / being carried).
    BeingCarried,
    /// Sighting check has never been run (or invalidated).
    NeverProved,
    /// Checked and does not see any projector (`Sees::No`).
    DoesNotSee,
    /// Configured to watch people in the room (`LooksAt::People`).
    MeantForPeople,
    /// Configured to watch hands at a desk (`LooksAt::Desk`).
    MeantForDesk,
    /// Camera sees its own reflection in a mirror.
    SeeingReflection,
    /// Black, stuck, frozen, or disconnected.
    Unusable,
}

/// Live camera health and motion signals evaluated alongside `Editor` scan & sighting state.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct CameraLiveStatus {
    /// False when the camera is black, stuck, frozen, or failed in the hub.
    pub healthy: bool,
    /// Reason shown when `!healthy`.
    pub unhealthy_reason: Option<String>,
    /// True while the whole camera picture is sliding continuously (being carried).
    pub being_carried: bool,
    /// True when the camera sees itself in a mirror.
    pub reflection: bool,
    /// True when the 12-patch match detected a camera nudge/move or lost proof.
    pub nudge_lost: bool,
    /// Current camera frame size `(w, h)` when streaming, used to verify map size match.
    pub frame_size: Option<(u32, u32)>,
    /// Whether the still room currently matches the scan photo (used when sighting is `Unsure`).
    pub still_room_matches: Option<bool>,
    /// Name of the backup camera that has taken over if this camera lost its proof.
    pub takeover_camera: Option<String>,
    /// Human-readable time of the last sighting check (e.g. `"18:05"`).
    pub checked_at: Option<String>,
}

impl Default for CameraLiveStatus {
    fn default() -> Self {
        Self {
            healthy: true,
            unhealthy_reason: None,
            being_carried: false,
            reflection: false,
            nudge_lost: false,
            frame_size: None,
            still_room_matches: None,
            takeover_camera: None,
            checked_at: None,
        }
    }
}

/// Answer from [`trust`]: what `camera` may be used for on `projector` right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trust {
    /// Table row matched.
    pub kind: TrustKind,
    /// Whether and how accurately the camera may place things on `projector`'s wall.
    pub wall: WallTrust,
    /// Mask in projector coordinates (`255` = inside proven view) when restricted to a part.
    pub where_mask: Option<Gray>,
    /// Whether this camera may report room presence.
    pub presence: bool,
    /// Whether this camera may drive mirrored desk drawing.
    pub desk_draw: bool,
    /// True when this camera cannot vote "room empty" (black, stuck, gone, or carried).
    pub cannot_say_empty: bool,
    /// Plain-English explanation for status pills and cards.
    pub why: String,
    /// Optional suggested action button label (e.g. `"Check it"`, `"Aim it"`).
    pub action: Option<&'static str>,
}

/// Computes what `camera` may be used for on `projector` right now.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn trust(editor: &Editor, camera: &str, projector: &str, live: &CameraLiveStatus) -> Trust {
    let cam_label = display_name(editor, camera);
    if !live.healthy {
        return Trust {
            kind: TrustKind::Unusable,
            wall: WallTrust::None,
            where_mask: None,
            presence: false,
            desk_draw: false,
            cannot_say_empty: true,
            why: live
                .unhealthy_reason
                .clone()
                .unwrap_or_else(|| "Camera is unavailable.".into()),
            action: None,
        };
    }
    if live.being_carried {
        return Trust {
            kind: TrustKind::BeingCarried,
            wall: WallTrust::None,
            where_mask: None,
            presence: false,
            desk_draw: false,
            cannot_say_empty: true,
            why: "You are holding this camera".into(),
            action: None,
        };
    }
    if live.reflection {
        return Trust {
            kind: TrustKind::SeeingReflection,
            wall: WallTrust::None,
            where_mask: None,
            presence: false,
            desk_draw: false,
            cannot_say_empty: true,
            why: "It sees a reflection".into(),
            action: None,
        };
    }
    match editor.project.camera.looks_at(camera) {
        LooksAt::Desk => {
            return Trust {
                kind: TrustKind::MeantForDesk,
                wall: WallTrust::None,
                where_mask: None,
                presence: false,
                desk_draw: true,
                cannot_say_empty: false,
                why: "Watches the desk".into(),
                action: None,
            };
        }
        LooksAt::People => {
            return Trust {
                kind: TrustKind::MeantForPeople,
                wall: WallTrust::None,
                where_mask: None,
                presence: true,
                desk_draw: false,
                cannot_say_empty: false,
                why: "Watches the room".into(),
                action: None,
            };
        }
        LooksAt::Wall => {}
    }

    let scan = editor.scans.get(projector);
    let eye = scan.as_ref().and_then(|s| s.eye(camera));
    let size_matches = match (eye, live.frame_size) {
        (Some(e), Some((w, h))) => e.corr.cam_w == w && e.corr.cam_h == h,
        _ => true,
    };
    let has_own_map = eye.is_some() && size_matches;

    let turned_or_wrong_size = scan.as_ref().is_some_and(|s| {
        let knows_device =
            s.stats.camera == camera || s.views.values().any(|v| v.stats.camera == camera);
        knows_device && !has_own_map
    });
    if live.nudge_lost || turned_or_wrong_size {
        let why = match &live.takeover_camera {
            Some(other) => format!("{cam_label} was moved. {other} has taken over."),
            None => format!("{cam_label} was moved."),
        };
        return Trust {
            kind: TrustKind::LostProof,
            wall: WallTrust::None,
            where_mask: None,
            presence: true,
            desk_draw: false,
            cannot_say_empty: false,
            why,
            action: Some("Check it"),
        };
    }

    let sees = editor.sees(camera, projector);
    let other_seen: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled && o.id != projector)
        .filter(|o| matches!(editor.sees(camera, &o.id), Sees::All | Sees::Part))
        .map(|o| o.id.clone())
        .collect();

    match sees {
        Sees::NotChecked => Trust {
            kind: TrustKind::NeverProved,
            wall: WallTrust::None,
            where_mask: None,
            presence: true,
            desk_draw: false,
            cannot_say_empty: false,
            why: "Not checked".into(),
            action: Some("Check it"),
        },
        Sees::No => {
            if let Some(other) = other_seen.first() {
                Trust {
                    kind: TrustKind::SeesOtherProjector,
                    wall: WallTrust::None,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: format!("Sees {other}, not {projector}"),
                    action: None,
                }
            } else {
                Trust {
                    kind: TrustKind::DoesNotSee,
                    wall: WallTrust::None,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: "Does not see it".into(),
                    action: Some("Aim it"),
                }
            }
        }
        Sees::Unsure => {
            if has_own_map && live.still_room_matches == Some(true) {
                let when = live.checked_at.as_deref().unwrap_or("earlier");
                Trust {
                    kind: TrustKind::CannotTell,
                    wall: WallTrust::Rough,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: format!("Too bright to check. Using the check from {when}."),
                    action: None,
                }
            } else {
                Trust {
                    kind: TrustKind::CannotTell,
                    wall: WallTrust::None,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: "Cannot tell".into(),
                    action: Some("Check it"),
                }
            }
        }
        Sees::Part => {
            let where_mask = eye.filter(|_| has_own_map).map(|e| coverage_mask(e.map));
            let wall = if has_own_map {
                WallTrust::Exact
            } else {
                WallTrust::Rough
            };
            Trust {
                kind: TrustKind::SeesPart,
                wall,
                where_mask,
                presence: true,
                desk_draw: false,
                cannot_say_empty: false,
                why: "Sees part of it".into(),
                action: None,
            }
        }
        Sees::All => {
            if !other_seen.is_empty() {
                Trust {
                    kind: TrustKind::SeesBoth,
                    wall: if has_own_map {
                        WallTrust::Exact
                    } else {
                        WallTrust::Rough
                    },
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: "Sees both".into(),
                    action: None,
                }
            } else if has_own_map {
                Trust {
                    kind: TrustKind::ProvedAndScanned,
                    wall: WallTrust::Exact,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: "Sees all of it. Knows the wall.".into(),
                    action: None,
                }
            } else {
                Trust {
                    kind: TrustKind::ProvedNotScanned,
                    wall: WallTrust::Rough,
                    where_mask: None,
                    presence: true,
                    desk_draw: false,
                    cannot_say_empty: false,
                    why: "Sees the wall. Scan to let it follow hands.".into(),
                    action: None,
                }
            }
        }
    }
}

fn display_name(editor: &Editor, key: &str) -> String {
    editor
        .project
        .camera
        .views
        .iter()
        .find(|v| v.hub_key() == key || v.id == key)
        .map_or_else(|| "This camera".to_string(), |v| v.name.clone())
}

fn coverage_mask(map: &lumap_vision::correspondence::ProjectorMap) -> Gray {
    let w = (map.proj_w / 8).max(1);
    let h = (map.proj_h / 8).max(1);
    Gray::from_fn(w, h, |x, y| {
        let px = (x * map.proj_w / w).min(map.proj_w.saturating_sub(1));
        let py = (y * map.proj_h / h).min(map.proj_h.saturating_sub(1));
        if map.get(px, py).is_some() {
            255
        } else {
            0
        }
    })
}

impl Editor {
    /// Trust evaluation for `camera` on `projector` given `live` signals.
    #[must_use]
    pub fn camera_trust(&self, camera: &str, projector: &str, live: &CameraLiveStatus) -> Trust {
        trust(self, camera, projector, live)
    }
}

/// Search radius around each anchor patch in camera pixels.
const NUDGE_REACH: i32 = 12;
/// Half-width of each `9x9` anchor patch.
const PATCH_HALF: i32 = 4;
const PATCH_MIN_SCORE: f64 = 0.55;
const PATCH_AGREE_NEED: usize = 7;
const NUDGE_PX: f64 = 3.0;

/// One static reference patch from a camera's scan photo, used to detect nudges within 12 px.
#[derive(Debug, Clone)]
pub struct AnchorPatch {
    cx: i32,
    cy: i32,
    left_half: bool,
    tmpl: [f32; 81],
}

/// Outcome of matching up to 12 scan anchor patches against a live camera frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NudgeEval {
    /// At least 7 patches matched and agreed on a shift >= 3 px across both sides of the frame.
    pub nudged: bool,
    /// At least 7 patches matched and agreed on < 2 px shift.
    pub still: bool,
    /// At least 7 patches matched cleanly against the scan photo.
    pub matched_enough: bool,
}

/// Selects up to 12 anchor patches (4x3 grid) from `white`/`black` preferring regions outside
/// `corr` or on strong static edges.
#[must_use]
pub fn select_patches(
    white: &Gray,
    black: &Gray,
    corr: &lumap_vision::correspondence::Correspondence,
) -> Vec<AnchorPatch> {
    let (w, h) = (white.width as i32, white.height as i32);
    let margin = NUDGE_REACH + PATCH_HALF + 1;
    if w <= margin * 2 + 4
        || h <= margin * 2 + 4
        || black.width != white.width
        || black.height != white.height
    {
        return Vec::new();
    }
    let usable_w = w - margin * 2;
    let usable_h = h - margin * 2;
    let mut out = Vec::with_capacity(12);
    for row in 0..3 {
        let y0 = margin + row * usable_h / 3;
        let y1 = margin + (row + 1) * usable_h / 3;
        for col in 0..4 {
            let x0 = margin + col * usable_w / 4;
            let x1 = margin + (col + 1) * usable_w / 4;
            let mut best: Option<(f64, i32, i32, bool)> = None;
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    let out_proj = corr.get(x as u32, y as u32).is_none();
                    let gb = edge_grad(black, x, y);
                    let gw = edge_grad(white, x, y);
                    let use_black = gb >= 8.0 || (out_proj && gb >= 4.0);
                    let g = if use_black { gb } else { gw };
                    if g < 4.0 {
                        continue;
                    }
                    let score = g + if out_proj { 200.0 } else { 0.0 };
                    if best.is_none_or(|b| score > b.0) {
                        best = Some((score, x, y, use_black));
                    }
                }
            }
            if let Some((_, cx, cy, use_black)) = best {
                let src = if use_black { black } else { white };
                if let Some(tmpl) = extract_patch(src, cx, cy) {
                    out.push(AnchorPatch {
                        cx,
                        cy,
                        left_half: cx < w / 2,
                        tmpl,
                    });
                }
            }
        }
    }
    out
}

/// Evaluates `patches` against `frame` within `+-12 px` using zero-mean NCC.
#[must_use]
pub fn evaluate_nudge(patches: &[AnchorPatch], frame: &Gray) -> NudgeEval {
    if patches.len() < PATCH_AGREE_NEED || frame.width == 0 || frame.height == 0 {
        return NudgeEval::default();
    }
    let mut hits: Vec<(f64, f64, bool)> = Vec::new();
    for p in patches {
        if let Some((dx, dy)) = match_patch(p, frame) {
            hits.push((f64::from(dx), f64::from(dy), p.left_half));
        }
    }
    if hits.len() < PATCH_AGREE_NEED {
        return NudgeEval::default();
    }
    let mut xs: Vec<f64> = hits.iter().map(|h| h.0).collect();
    let mut ys: Vec<f64> = hits.iter().map(|h| h.1).collect();
    xs.sort_by(f64::total_cmp);
    ys.sort_by(f64::total_cmp);
    let (mdx, mdy) = (xs[xs.len() / 2], ys[ys.len() / 2]);
    let agreed: Vec<&(f64, f64, bool)> = hits
        .iter()
        .filter(|h| (h.0 - mdx).hypot(h.1 - mdy) <= 1.5)
        .collect();
    if agreed.len() < PATCH_AGREE_NEED {
        return NudgeEval::default();
    }
    let dist = mdx.hypot(mdy);
    let any_left = hits.iter().any(|h| h.2);
    let any_right = hits.iter().any(|h| !h.2);
    let agreed_left = agreed.iter().any(|h| h.2);
    let agreed_right = agreed.iter().any(|h| !h.2);
    let both_sides = !(any_left && any_right) || (agreed_left && agreed_right);
    NudgeEval {
        nudged: dist >= NUDGE_PX && both_sides,
        still: dist < 2.0,
        matched_enough: true,
    }
}

fn edge_grad(g: &Gray, x: i32, y: i32) -> f64 {
    let gx = i32::from(g.at(i64::from(x + 1), i64::from(y)))
        - i32::from(g.at(i64::from(x - 1), i64::from(y)));
    let gy = i32::from(g.at(i64::from(x), i64::from(y + 1)))
        - i32::from(g.at(i64::from(x), i64::from(y - 1)));
    f64::from(gx).hypot(f64::from(gy))
}

fn extract_patch(g: &Gray, cx: i32, cy: i32) -> Option<[f32; 81]> {
    let mut vals = [0.0f32; 81];
    let mut sum = 0.0f32;
    let mut idx = 0;
    for dy in -PATCH_HALF..=PATCH_HALF {
        for dx in -PATCH_HALF..=PATCH_HALF {
            let v = f32::from(g.at(i64::from(cx + dx), i64::from(cy + dy)));
            vals[idx] = v;
            sum += v;
            idx += 1;
        }
    }
    let mean = sum / 81.0;
    let mut norm2 = 0.0f32;
    for v in &mut vals {
        *v -= mean;
        norm2 += *v * *v;
    }
    let denom = norm2.sqrt();
    if denom < 18.0 {
        return None;
    }
    for v in &mut vals {
        *v /= denom;
    }
    Some(vals)
}

fn match_patch(p: &AnchorPatch, frame: &Gray) -> Option<(i32, i32)> {
    let (w, h) = (frame.width as i32, frame.height as i32);
    if p.cx - NUDGE_REACH - PATCH_HALF < 0
        || p.cy - NUDGE_REACH - PATCH_HALF < 0
        || p.cx + NUDGE_REACH + PATCH_HALF >= w
        || p.cy + NUDGE_REACH + PATCH_HALF >= h
    {
        return None;
    }
    let mut best: Option<(f64, i32, i32)> = None;
    for dy in -NUDGE_REACH..=NUDGE_REACH {
        for dx in -NUDGE_REACH..=NUDGE_REACH {
            let (ox, oy) = (p.cx + dx, p.cy + dy);
            let mut sum = 0.0f32;
            let mut sum2 = 0.0f32;
            let mut dot = 0.0f32;
            let mut idx = 0;
            for py in -PATCH_HALF..=PATCH_HALF {
                let row = (oy + py) as usize * w as usize;
                for px in -PATCH_HALF..=PATCH_HALF {
                    let v = f32::from(frame.data[row + (ox + px) as usize]);
                    sum += v;
                    sum2 += v * v;
                    dot += v * p.tmpl[idx];
                    idx += 1;
                }
            }
            let var = (sum2 - sum * sum / 81.0).max(0.0);
            if var < 1e-3 {
                continue;
            }
            let ncc = f64::from(dot / var.sqrt());
            if best.is_none_or(|b| ncc > b.0) {
                best = Some((ncc, dx, dy));
            }
        }
    }
    best.and_then(|(s, dx, dy)| (s >= PATCH_MIN_SCORE).then_some((dx, dy)))
}

const RETURN_AFTER: Duration = Duration::from_secs(2);

/// Tracks per-camera 12-patch nudge and carry state: loss counts at once, return after 2 s.
#[derive(Default)]
pub struct NudgeTracker {
    patches: HashMap<String, (usize, Vec<AnchorPatch>)>,
    prev_gray: HashMap<String, Gray>,
    lost: HashMap<String, bool>,
    still_since: HashMap<String, Option<Instant>>,
    carried: HashMap<String, bool>,
}

impl NudgeTracker {
    /// True when `camera` lost its proof via a nudge or carry check.
    #[must_use]
    pub fn lost_proof(&self, camera: &str) -> bool {
        self.lost.get(camera).copied().unwrap_or(false)
    }

    /// True when `camera` lost its proof or is being carried.
    #[must_use]
    pub fn untrusted(&self, camera: &str) -> bool {
        self.lost_proof(camera) || self.being_carried(camera)
    }

    /// True when `camera` is currently being carried (whole picture sliding).
    #[must_use]
    pub fn being_carried(&self, camera: &str) -> bool {
        self.carried.get(camera).copied().unwrap_or(false)
    }

    /// Updates `camera` against its scan view (`scan_ptr`, `white`, `black`, `corr`) using `gray`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        camera: &str,
        scan_ptr: usize,
        white: &Gray,
        black: &Gray,
        corr: &lumap_vision::correspondence::Correspondence,
        gray: Gray,
        now: Instant,
    ) {
        let entry = self
            .patches
            .entry(camera.to_string())
            .or_insert_with(|| (0, Vec::new()));
        if entry.0 != scan_ptr || entry.1.is_empty() {
            *entry = (scan_ptr, select_patches(white, black, corr));
        }
        let eval = evaluate_nudge(&entry.1, &gray);
        let sliding = self.prev_gray.get(camera).is_some_and(|prev| {
            lumap_vision::shift::estimate(prev, &gray, 32)
                .is_some_and(|s| s.sure() && s.distance() >= 4.0)
        });
        self.prev_gray.insert(camera.to_string(), gray);
        if !eval.matched_enough && sliding {
            self.carried.insert(camera.to_string(), true);
            self.lost.insert(camera.to_string(), true);
            self.still_since.insert(camera.to_string(), None);
        } else if eval.nudged {
            self.lost.insert(camera.to_string(), true);
            self.carried.insert(camera.to_string(), false);
            self.still_since.insert(camera.to_string(), None);
        } else if eval.still {
            self.carried.insert(camera.to_string(), false);
            let since = *self
                .still_since
                .entry(camera.to_string())
                .or_insert(Some(now))
                .get_or_insert(now);
            if now.saturating_duration_since(since) >= RETURN_AFTER {
                self.lost.insert(camera.to_string(), false);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::camera::fakes::eventually;
    use crate::camera::CameraHub;
    use crate::sighting::Check;
    use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
    use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig};
    use lumap_sources::Frame;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    const W: u32 = 128;
    const H: u32 = 72;

    fn run_check_with(
        editor: &mut Editor,
        cameras: &[(&str, bool)],
        projector: &str,
        bright_mode: bool,
    ) {
        run_check_part(editor, cameras, projector, bright_mode, false);
    }

    fn run_check_part(
        editor: &mut Editor,
        cameras: &[(&str, bool)],
        projector: &str,
        bright_mode: bool,
        half_only: bool,
    ) {
        let shown: Arc<Mutex<Vec<Option<Arc<Frame>>>>> = Arc::default();
        let fake_cams: Vec<FakeCamera> = cameras
            .iter()
            .map(|&(name, sees_proj)| {
                let shown = Arc::clone(&shown);
                FakeCamera::stepped(
                    vec![CameraInfo::new(name, name)],
                    Arc::new(move |n| {
                        let on = {
                            let s = shown.lock().unwrap();
                            (n as usize)
                                .checked_sub(4)
                                .and_then(|i| s.get(i).cloned().flatten())
                        };
                        let mut rgba = Vec::with_capacity((W * H * 4) as usize);
                        for y in 0..H {
                            for x in 0..W {
                                let base = 60.0
                                    + 30.0
                                        * (f64::from(x) / 9.0).sin()
                                        * (f64::from(y) / 7.0).cos();
                                let grain = f64::from((x * 31 + y * 17 + n as u32 * 13) % 5) - 2.0;
                                let mut v = if bright_mode { 250.0 } else { base + grain };
                                let in_wall = (32..96).contains(&x)
                                    && (18..54).contains(&y)
                                    && (!half_only || x < 64);
                                if sees_proj && in_wall && !bright_mode {
                                    if let Some(f) = &on {
                                        let px = (x - 32) * f.width / 64;
                                        let py = (y - 18) * f.height / 36;
                                        v += f64::from(f.rgba[((py * f.width + px) * 4) as usize])
                                            * 0.5;
                                    }
                                }
                                let u = v.clamp(0.0, 255.0) as u8;
                                rgba.extend_from_slice(&[u, u, u, 255]);
                            }
                        }
                        Frame {
                            width: W,
                            height: H,
                            rgba,
                        }
                    }),
                )
            })
            .collect();
        let rig = Arc::new(FakeRig::new(fake_cams));
        let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
        let start = Instant::now();
        for &(name, _) in cameras {
            assert!(eventually(|| hub.ensure(name, start).is_some()));
        }
        let mut check = Check::start(
            editor,
            cameras.iter().map(|&(n, _)| n.to_string()).collect(),
            &[projector.to_string()],
        );
        let mut now = start;
        let mut over = false;
        for _ in 0..600 {
            let on = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
            shown.lock().unwrap().push(on);
            for i in 0..cameras.len() {
                rig.camera(i).advance();
            }
            over = check.tick(editor, &mut hub, now);
            if over {
                break;
            }
            let asked = Instant::now();
            while !over && check.is_thinking() {
                assert!(asked.elapsed() < Duration::from_mins(1), "an answer");
                std::thread::sleep(Duration::from_millis(2));
                over = check.tick(editor, &mut hub, now);
            }
            if over {
                break;
            }
            now += Duration::from_millis(66);
        }
        assert!(over, "check must finish");
    }

    #[test]
    #[allow(clippy::too_many_lines)]
    fn every_row_of_the_trust_table_gives_the_right_answer() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = demo_project();
        p.outputs.push(lumap_core::project::Output {
            id: "right".into(),
            ..p.outputs[0].clone()
        });
        p.camera.device = "main-cam".into();
        p.camera.views.push(CameraSlot {
            id: "side".into(),
            name: "Side camera".into(),
            kind: CameraKind::Device {
                device: "side-cam".into(),
            },
            role: CameraRole::SecondView,
            view: lumap_core::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: lumap_core::project::NightVisionMode::default(),
        });
        let mut e = Editor::new(p, None);
        e.sightings.sync(dir.path());
        let mut scan = crate::scan::leaning_scan("left");
        scan.stats.camera = "main-cam".into();
        e.scans.put(scan);

        // 1. Never proved.
        let t = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t.kind, TrustKind::NeverProved);
        assert_eq!(t.wall, WallTrust::None);
        assert!(t.presence);
        assert_eq!(t.action, Some("Check it"));

        // Run sighting check on left: main sees left, side does not see left.
        run_check_with(
            &mut e,
            &[("main-cam", true), ("side-cam", false)],
            "left",
            false,
        );

        // 2. Proved and scan is its own.
        let t = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t.kind, TrustKind::ProvedAndScanned);
        assert_eq!(t.wall, WallTrust::Exact);
        assert!(t.presence);

        // 3. Proved, not scanned (check main on right, which has no scan).
        run_check_with(
            &mut e,
            &[("main-cam", true), ("side-cam", true)],
            "right",
            false,
        );
        let t = trust(&e, "main-cam", "right", &CameraLiveStatus::default());
        assert_eq!(t.kind, TrustKind::SeesBoth);
        assert_eq!(t.wall, WallTrust::Rough);
        // On a single-projector setup, proved-not-scanned yields ProvedNotScanned.
        let t_side_right = trust(&e, "side-cam", "right", &CameraLiveStatus::default());
        assert_eq!(t_side_right.kind, TrustKind::ProvedNotScanned);
        assert_eq!(t_side_right.wall, WallTrust::Rough);

        // 4. Sees another projector (side sees right, not left).
        let t_side_left = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_side_left.kind, TrustKind::SeesOtherProjector);
        assert_eq!(t_side_left.wall, WallTrust::None);
        assert!(t_side_left.why.contains("Sees right, not left"));

        // 5. Two projectors in view (main sees both left & right).
        let t_both = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_both.kind, TrustKind::SeesBoth);
        assert_eq!(t_both.wall, WallTrust::Exact);

        // 6. Does not see any projector.
        let mut away_proj = demo_project();
        away_proj.outputs.truncate(1);
        away_proj.camera.device = "away-cam".into();
        let mut e_away = Editor::new(away_proj, None);
        e_away.sightings.sync(dir.path());
        run_check_with(&mut e_away, &[("away-cam", false)], "left", false);
        let t_no = trust(&e_away, "away-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_no.kind, TrustKind::DoesNotSee);
        assert_eq!(t_no.wall, WallTrust::None);
        assert_eq!(t_no.action, Some("Aim it"));

        // 7. Cannot tell (daylight): uses rough last places while still room matches.
        let mut e_bright = Editor::new(demo_project(), None);
        e_bright.sightings.sync(dir.path());
        let mut scan_b = crate::scan::leaning_scan("left");
        scan_b.stats.camera = "bright-cam".into();
        e_bright.scans.put(scan_b);
        run_check_with(&mut e_bright, &[("bright-cam", true)], "left", true);
        let t_bright = trust(
            &e_bright,
            "bright-cam",
            "left",
            &CameraLiveStatus {
                still_room_matches: Some(true),
                checked_at: Some("18:05".into()),
                ..CameraLiveStatus::default()
            },
        );
        assert_eq!(t_bright.kind, TrustKind::CannotTell);
        assert_eq!(t_bright.wall, WallTrust::Rough);
        assert!(t_bright.why.contains("18:05"));

        // 8. Lost the proof (nudged).
        let t_lost = trust(
            &e,
            "side-cam",
            "right",
            &CameraLiveStatus {
                nudge_lost: true,
                takeover_camera: Some("The phone".into()),
                ..CameraLiveStatus::default()
            },
        );
        assert_eq!(t_lost.kind, TrustKind::LostProof);
        assert_eq!(t_lost.wall, WallTrust::None);
        assert!(t_lost.presence);
        assert!(t_lost.why.contains("The phone has taken over"));
        assert_eq!(t_lost.action, Some("Check it"));

        // 9. Being carried.
        let t_carry = trust(
            &e,
            "main-cam",
            "left",
            &CameraLiveStatus {
                being_carried: true,
                ..CameraLiveStatus::default()
            },
        );
        assert_eq!(t_carry.kind, TrustKind::BeingCarried);
        assert_eq!(t_carry.wall, WallTrust::None);
        assert!(!t_carry.presence);
        assert!(t_carry.cannot_say_empty);

        // 10. Seeing itself in a mirror.
        let t_ref = trust(
            &e,
            "main-cam",
            "left",
            &CameraLiveStatus {
                reflection: true,
                ..CameraLiveStatus::default()
            },
        );
        assert_eq!(t_ref.kind, TrustKind::SeeingReflection);
        assert_eq!(t_ref.wall, WallTrust::None);
        assert!(!t_ref.presence);

        // 11. Black, stuck, gone.
        let t_dead = trust(
            &e,
            "main-cam",
            "left",
            &CameraLiveStatus {
                healthy: false,
                ..CameraLiveStatus::default()
            },
        );
        assert_eq!(t_dead.kind, TrustKind::Unusable);
        assert_eq!(t_dead.wall, WallTrust::None);
        assert!(!t_dead.presence);
        assert!(t_dead.cannot_say_empty);

        // 12. Sees part of it (only half the squares seen).
        let mut part_proj = demo_project();
        part_proj.outputs.truncate(1);
        part_proj.camera.device = "part-cam".into();
        let mut e_part = Editor::new(part_proj, None);
        e_part.sightings.sync(dir.path());
        let mut scan_p = crate::scan::leaning_scan("left");
        scan_p.stats.camera = "part-cam".into();
        e_part.scans.put(scan_p);
        run_check_part(&mut e_part, &[("part-cam", true)], "left", false, true);
        let t_part = trust(&e_part, "part-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_part.kind, TrustKind::SeesPart);
        assert_eq!(t_part.wall, WallTrust::Exact);
        assert!(t_part.where_mask.is_some());

        // 13. Meant for people & Meant for a desk.
        e.edit(|p| p.camera.set_looks_at("side-cam", LooksAt::People));
        let t_ppl = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_ppl.kind, TrustKind::MeantForPeople);
        assert_eq!(t_ppl.wall, WallTrust::None);
        assert!(t_ppl.presence);

        e.edit(|p| p.camera.set_looks_at("side-cam", LooksAt::Desk));
        let t_desk = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
        assert_eq!(t_desk.kind, TrustKind::MeantForDesk);
        assert_eq!(t_desk.wall, WallTrust::None);
        assert!(!t_desk.presence);
        assert!(t_desk.desk_draw);
    }
}
