//! Session-level multi-controller gyroscope pointer runtime and multi-pad paint compositor.
//!
//! Keeps one [`PadPointer`] per connected controller (keyed by controller id), assigns each its
//! canonical player lightbar colour from `lumap_core::arcade::player_rgb`, maps motion evenly in
//! metres across scanned angled walls when a scan is present, and exposes readouts for Paint,
//! arcade paddles, corner-grabbing, and hold-here wall buttons.

use super::Editor;
use crate::scan::room3d::Room3d;
use crate::scan::ScanData;
use lumap_core::arcade::player_rgb;
use lumap_core::geom::{Homography, Vec2};
use lumap_core::pad_pointer::{
    metric_homography_delta, CalibrationStatus, PadPointer, PadSample, PadSpot,
    DEFAULT_DEGREES_ACROSS_WALL, MAX_DEGREES_ACROSS_WALL, MIN_DEGREES_ACROSS_WALL,
};
use lumap_core::project::{Brush, PaintInput, SourceKind};
use lumap_core::warp::WarpKind;
use lumap_sources::live_input::gamepad::GamepadButtons;
use lumap_vision::paint;
use lumap_vision::Rgba;
use std::collections::BTreeMap;
use std::time::Instant;

/// Analog trigger threshold (`0..=255`) above which the aiming trigger counts as held down.
const TRIGGER_THRESHOLD: u8 = super::super::lamp_placing::PULLED;
/// Maximum frame gap (seconds) integrated into pointer motion; longer pauses reset the clock.
const MAX_FRAME_DT_SECS: f64 = 1.0;
/// Maximum normalised distance to grab a surface corner with the controller pointer.
const CORNER_GRAB_RADIUS: f64 = 0.08;

/// Per-controller pointer state tracked across frames in [`PadPointerHub`].
#[derive(Debug, Clone)]
pub struct PadPointerEntry {
    /// Stable controller id (`mac:...` or `slot:N`).
    pub id: String,
    /// Human-readable controller label.
    pub label: String,
    /// Zero-based player/seat index (`0` = Player 1, `1` = Player 2, ...).
    pub player_index: usize,
    /// Canonical player lightbar RGB colour.
    pub rgb: [u8; 3],
    /// Pure gyro pointer integrator.
    pub pointer: PadPointer,
    /// True while the aiming trigger (`L2`/`R2`) is held down.
    pub trigger_down: bool,
    /// True when the hardware reports gyro/accel motion sensors.
    pub motion: bool,
    /// True while the controller is currently connected.
    pub here: bool,
    last_at: Option<Instant>,
}

/// Snapshot readout of one controller's pointer for UI, arcade, corner-move, and hold buttons.
#[derive(Debug, Clone, PartialEq)]
pub struct PadPointerView {
    /// Stable controller id.
    pub id: String,
    /// Human-readable label.
    pub label: String,
    /// Zero-based player index (`0`, `1`, ...).
    pub player_index: usize,
    /// Canonical player lightbar RGB colour.
    pub rgb: [u8; 3],
    /// Normalised `[x, y]` pointer coordinates on the wall (`0..=1`).
    pub pos: [f64; 2],
    /// How many times it was put back in the middle ([`PadPointer::recentred`]).
    pub recentred: u32,
    /// True while the aiming trigger is held down.
    pub trigger_down: bool,
    /// True when the controller reports gyro motion.
    pub motion: bool,
    /// True once at least one 2 s still calibration succeeded.
    pub calibrated: bool,
    /// Current continuous stillness duration (seconds).
    pub still_secs: f64,
    /// Calm calibration state.
    pub status: CalibrationStatus,
    /// Plain-English calibration text.
    pub status_text: &'static str,
}

/// Multi-controller pointer hub stored inside `PadMotion` on `Editor`.
#[derive(Debug, Clone)]
pub struct PadPointerHub {
    /// Tracked controllers by stable id.
    pub entries: BTreeMap<String, PadPointerEntry>,
    /// Shared sensitivity (`10..=90` deg across wall, default `30.0`).
    pub degrees_across_wall: f64,
    /// Active corner-grab `(surface_id, corner_index)` while trigger is held.
    grab: Option<(String, usize)>,
}

impl Default for PadPointerHub {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            degrees_across_wall: DEFAULT_DEGREES_ACROSS_WALL,
            grab: None,
        }
    }
}

/// Cached metric warp derived from a projector's scan so angular turns move evenly in metres.
enum ScanMetric<'a> {
    Identity,
    Homography {
        proj_to_wall: Homography,
        span: [f64; 2],
    },
    Stereo(&'a lumap_vision::stereo_pose::StereoRoom),
}

impl ScanMetric<'_> {
    fn from_scan(scan: Option<&ScanData>) -> Self {
        let Some(scan) = scan else {
            return Self::Identity;
        };
        let Some(wall) = &scan.wall else {
            return Self::Identity;
        };
        let pw = f64::from(scan.corr.proj_w.max(1));
        let ph = f64::from(scan.corr.proj_h.max(1));
        let corners_px = [
            Vec2::new(0.0, 0.0),
            Vec2::new(pw, 0.0),
            Vec2::new(pw, ph),
            Vec2::new(0.0, ph),
        ];
        let mut wall_pts = [Vec2::ZERO; 4];
        for (i, c) in corners_px.iter().enumerate() {
            let Some(mapped) = wall.map.unmap(*c) else {
                return Self::Identity;
            };
            wall_pts[i] = mapped;
        }
        let proj_uv = [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ];
        let Ok(proj_to_wall) = Homography::from_points(proj_uv, wall_pts) else {
            return Self::Identity;
        };
        let span_x = 0.5 * (wall_pts[0].distance(wall_pts[1]) + wall_pts[3].distance(wall_pts[2]));
        let span_y = 0.5 * (wall_pts[0].distance(wall_pts[3]) + wall_pts[1].distance(wall_pts[2]));
        if span_x <= 1e-6 || span_y <= 1e-6 {
            return Self::Identity;
        }
        Self::Homography {
            proj_to_wall,
            span: [span_x, span_y],
        }
    }

    fn delta(&self, pos: [f64; 2], wall_delta: [f64; 2]) -> [f64; 2] {
        match self {
            Self::Identity => wall_delta,
            Self::Homography { proj_to_wall, span } => {
                metric_homography_delta(proj_to_wall, *span, pos, wall_delta)
            }
            Self::Stereo(room) => stereo_delta(room, pos, wall_delta),
        }
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn stereo_delta(
    room: &lumap_vision::stereo_pose::StereoRoom,
    pos: [f64; 2],
    wall_delta: [f64; 2],
) -> [f64; 2] {
    let cloud = &room.cloud;
    let (cw, ch) = (cloud.width as usize, cloud.height as usize);
    if cw < 3 || ch < 3 {
        return wall_delta;
    }
    let u = (pos[0].clamp(0.0, 1.0) * (cw - 1) as f64).round() as usize;
    let v = (pos[1].clamp(0.0, 1.0) * (ch - 1) as f64).round() as usize;
    let at = |x: usize, y: usize| cloud.points.get(y * cw + x).copied().flatten();
    let dist = |a: [f64; 3], b: [f64; 3]| {
        let (dx, dy, dz) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
        (dx * dx + dy * dy + dz * dz).sqrt()
    };
    let (Some(pl), Some(pr), Some(pt), Some(pb)) = (
        at(u.saturating_sub(1), v),
        at((u + 1).min(cw - 1), v),
        at(u, v.saturating_sub(1)),
        at(u, (v + 1).min(ch - 1)),
    ) else {
        return wall_delta;
    };
    let du_span = ((u + 1).min(cw - 1) - u.saturating_sub(1)).max(1) as f64 / (cw - 1) as f64;
    let dv_span = ((v + 1).min(ch - 1) - v.saturating_sub(1)).max(1) as f64 / (ch - 1) as f64;
    let d_u = dist(pl, pr) / du_span;
    let d_v = dist(pt, pb) / dv_span;
    if d_u <= 1e-6 || d_v <= 1e-6 {
        return wall_delta;
    }
    let mid_y = ch / 2;
    let mid_x = cw / 2;
    let span_x = match (at(0, mid_y), at(cw - 1, mid_y)) {
        (Some(a), Some(b)) => dist(a, b),
        _ => d_u,
    };
    let span_y = match (at(mid_x, 0), at(mid_x, ch - 1)) {
        (Some(a), Some(b)) => dist(a, b),
        _ => d_v,
    };
    [
        wall_delta[0] * (span_x / d_u).clamp(0.25, 4.0),
        wall_delta[1] * (span_y / d_v).clamp(0.25, 4.0),
    ]
}

impl Editor {
    /// The projector the pointers paint on, else the first that was scanned.
    pub(in crate::state) fn pointer_target(&self) -> Option<String> {
        self.project
            .sources
            .iter()
            .find_map(|s| match &s.kind {
                SourceKind::Paint {
                    projector,
                    input: PaintInput::Controller,
                    ..
                } => Some(projector.clone()),
                _ => None,
            })
            .or_else(|| {
                self.scans
                    .ready()
                    .into_iter()
                    .next()
                    .map(|s| s.projector.clone())
            })
    }

    fn pointer_target_scan(&self) -> Option<std::sync::Arc<ScanData>> {
        self.scans.get(&self.pointed_projector()?)
    }

    /// Updates every connected controller's gyro pointer state at `now`. Called every frame from
    /// [`Editor::watch_shake`].
    pub(super) fn update_pad_pointers(&mut self, now: Instant) {
        let scan = self.pointer_target_scan();
        let stereo_room = scan.as_ref().and_then(|s| {
            (!s.views.is_empty()).then(|| match s.room3d() {
                Room3d::Known(r) => Some(r),
                _ => None,
            })?
        });
        let metric = if let Some(ref room) = stereo_room {
            ScanMetric::Stereo(room)
        } else {
            ScanMetric::from_scan(scan.as_deref())
        };

        let pads_snapshot: Vec<_> = self
            .game
            .pads
            .pads
            .iter()
            .enumerate()
            .map(|(idx, p)| {
                let places = self.trigger_places(&p.id);
                let seat = p.role.player();
                (idx, p.id.clone(), p.label.clone(), seat, p.state, places)
            })
            .collect();

        let hub = &mut self.game.pads.motion.pointers;
        for entry in hub.entries.values_mut() {
            entry.here = false;
            entry.trigger_down = false;
        }
        let degrees = hub.degrees_across_wall;
        for (idx, id, label, seat_opt, state, (placing, taken)) in pads_snapshot {
            let player_index = seat_opt.map_or(idx, |s| usize::from(s.saturating_sub(1)));
            let seat = u8::try_from(player_index.saturating_add(1)).unwrap_or(u8::MAX);
            let rgb = player_rgb(seat);
            let entry = hub
                .entries
                .entry(id.clone())
                .or_insert_with(|| PadPointerEntry {
                    id,
                    label: label.clone(),
                    player_index,
                    rgb,
                    pointer: PadPointer::with_degrees(degrees),
                    trigger_down: false,
                    motion: state.motion,
                    here: true,
                    last_at: None,
                });
            entry.label = label;
            entry.player_index = player_index;
            entry.rgb = rgb;
            entry.motion = state.motion;
            entry.here = state.connected;
            entry.pointer.set_degrees_across_wall(degrees);

            if !state.connected || !state.motion {
                entry.trigger_down = false;
                entry.last_at = Some(now);
                continue;
            }
            let dt = entry.last_at.map_or(0.0, |prev| {
                let raw = now.saturating_duration_since(prev).as_secs_f64();
                if raw <= MAX_FRAME_DT_SECS {
                    raw
                } else {
                    0.0
                }
            });
            entry.last_at = Some(now);
            let trigger_down = state.lt.max(state.rt) >= TRIGGER_THRESHOLD;
            let center_pressed =
                state.buttons.has(GamepadButtons::L3) || state.buttons.has(GamepadButtons::R3);
            // One being placed points without its trigger, and the pull that puts it there
            // paints and grabs nothing.
            entry.trigger_down = trigger_down && !taken;
            entry.pointer.step_mapped(
                PadSample {
                    dt,
                    gyro: state.gyro,
                    accel: state.accel,
                    trigger_down: trigger_down || placing,
                    center_pressed,
                },
                |p, d| metric.delta(p, d),
            );
        }
    }

    /// True when at least one connected controller reports gyroscope motion (`DualSense`,
    /// `DualShock` 4 HID, or `DS4Windows` DSU UDP).
    #[must_use]
    pub fn has_gyro_pad(&self) -> bool {
        self.game
            .pads
            .pads
            .iter()
            .any(|p| p.state.connected && p.state.motion)
    }

    /// True when the show has paint that is drawn with a controller.
    #[must_use]
    pub fn paints_with_controller(&self) -> bool {
        self.project.sources.iter().any(|s| {
            matches!(
                s.kind,
                SourceKind::Paint {
                    input: PaintInput::Controller,
                    ..
                }
            )
        })
    }

    /// Every controller here that can point aims at the middle of the picture now. A stick
    /// pressed in does the same for its own controller only.
    pub fn recentre_controllers(&mut self) {
        let entries = self.game.pads.motion.pointers.entries.values_mut();
        for entry in entries.filter(|e| e.here && e.motion) {
            entry.pointer.recenter();
        }
    }

    /// Current sensitivity (`10.0..=90.0` degrees of turn across the wall, default `30.0`).
    #[must_use]
    pub fn pad_pointer_degrees(&self) -> f64 {
        self.game.pads.motion.pointers.degrees_across_wall
    }

    /// Sets the sensitivity (`10.0..=90.0` degrees across the wall) for all controller pointers.
    pub fn set_pad_pointer_degrees(&mut self, degrees: f64) {
        let clamped = if degrees.is_finite() {
            degrees.clamp(MIN_DEGREES_ACROSS_WALL, MAX_DEGREES_ACROSS_WALL)
        } else {
            DEFAULT_DEGREES_ACROSS_WALL
        };
        let hub = &mut self.game.pads.motion.pointers;
        hub.degrees_across_wall = clamped;
        for entry in hub.entries.values_mut() {
            entry.pointer.set_degrees_across_wall(clamped);
        }
    }

    /// Overall calibration status across connected gyro-capable controllers.
    #[must_use]
    pub fn pad_pointer_calibration(&self) -> CalibrationStatus {
        let mut saw_calibrating = false;
        for entry in self.game.pads.motion.pointers.entries.values() {
            if !entry.here || !entry.motion {
                continue;
            }
            match entry.pointer.status() {
                CalibrationStatus::Calibrated => return CalibrationStatus::Calibrated,
                CalibrationStatus::Calibrating => saw_calibrating = true,
                CalibrationStatus::NeedsStillness => {}
            }
        }
        if saw_calibrating {
            CalibrationStatus::Calibrating
        } else {
            CalibrationStatus::NeedsStillness
        }
    }

    /// Plain-English calibration status text for the Paint inspector pill.
    #[must_use]
    pub fn pad_pointer_calibration_text(&self) -> &'static str {
        self.pad_pointer_calibration().label()
    }

    /// Snapshot of every connected gyro-capable controller pointer, ordered by `player_index`.
    #[must_use]
    pub fn controller_pointers(&self) -> Vec<PadPointerView> {
        let mut views: Vec<PadPointerView> = self
            .game
            .pads
            .motion
            .pointers
            .entries
            .values()
            .filter(|e| e.here && e.motion)
            .map(|e| PadPointerView {
                id: e.id.clone(),
                label: e.label.clone(),
                player_index: e.player_index,
                rgb: e.rgb,
                pos: e.pointer.pos,
                recentred: e.pointer.recentred,
                trigger_down: e.trigger_down,
                motion: e.motion,
                calibrated: e.pointer.calibrated,
                still_secs: e.pointer.still_secs,
                status: e.pointer.status(),
                status_text: e.pointer.status_text(),
            })
            .collect();
        views.sort_by_key(|v| v.player_index);
        views
    }

    /// Active paint spots for every connected gyro controller, coloured by its player lightbar.
    #[must_use]
    pub fn pad_paint_spots(&self, _projector: &str) -> Vec<PadSpot> {
        self.controller_pointers()
            .into_iter()
            .map(|v| PadSpot {
                pad_index: v.player_index,
                pos: v.pos,
                trigger_down: v.trigger_down,
                rgb: v.rgb,
                recentred: v.recentred,
            })
            .collect()
    }

    /// Primary controller pointer `[x, y]` in `0.0..=1.0` for arcade paddles and cursors.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn controller_arcade_pointer(&self) -> Option<[f32; 2]> {
        self.controller_pointers()
            .into_iter()
            .next()
            .map(|v| [v.pos[0] as f32, v.pos[1] as f32])
    }

    /// Multi-player controller pointers `(player_index, [x, y], trigger_down, rgb)` for games.
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn controller_player_pointers(&self) -> Vec<(usize, [f32; 2], bool, [u8; 3])> {
        self.controller_pointers()
            .into_iter()
            .map(|v| {
                (
                    v.player_index,
                    [v.pos[0] as f32, v.pos[1] as f32],
                    v.trigger_down,
                    v.rgb,
                )
            })
            .collect()
    }

    /// Checks which normalised `[x0, y0, x1, y1]` "hold here" wall buttons currently contain an
    /// active controller pointer (with trigger held).
    #[must_use]
    #[allow(clippy::cast_possible_truncation)]
    pub fn controller_hold_hits(&self, zones: &[[f32; 4]]) -> Vec<bool> {
        let active: Vec<[f32; 2]> = self
            .controller_pointers()
            .into_iter()
            .filter(|v| v.trigger_down)
            .map(|v| [v.pos[0] as f32, v.pos[1] as f32])
            .collect();
        zones
            .iter()
            .map(|&[x0, y0, x1, y1]| {
                active
                    .iter()
                    .any(|&[x, y]| (x0..=x1).contains(&x) && (y0..=y1).contains(&y))
            })
            .collect()
    }

    /// Moves the nearest surface quad corner on `projector` with the primary controller pointer
    /// while its trigger is held, committing the undo step when released. Returns `true` while
    /// actively dragging a corner.
    pub fn controller_move_corner(&mut self, projector: &str) -> bool {
        let primary = self.controller_pointers().into_iter().next();
        let Some(view) = primary else {
            self.release_controller_grab();
            return false;
        };
        if !view.trigger_down {
            self.release_controller_grab();
            return false;
        }
        let target = Vec2::new(view.pos[0], view.pos[1]);
        if self.game.pads.motion.pointers.grab.is_none() {
            let found = self.nearest_quad_corner(projector, target);
            self.game.pads.motion.pointers.grab = found;
        }
        let Some((sid, corner)) = self.game.pads.motion.pointers.grab.clone() else {
            return false;
        };
        let warp = self.project.surface(&sid).map(|s| s.warp.clone());
        if let Some(WarpKind::Quad(mut q)) = warp {
            q.set_corner(corner, target);
            self.set_warp(&sid, WarpKind::Quad(q));
            return true;
        }
        false
    }

    fn release_controller_grab(&mut self) {
        if self.game.pads.motion.pointers.grab.take().is_some() {
            self.commit();
        }
    }

    fn nearest_quad_corner(&self, projector: &str, at: Vec2) -> Option<(String, usize)> {
        let mut best: Option<(f64, String, usize)> = None;
        for surface in self.project.surfaces_for_output(projector) {
            let WarpKind::Quad(q) = &surface.warp else {
                continue;
            };
            if surface.locked {
                continue;
            }
            for (idx, corner) in q.corners.iter().enumerate() {
                let d = corner.distance(at);
                if d <= CORNER_GRAB_RADIUS && best.as_ref().is_none_or(|(bd, _, _)| d < *bd) {
                    best = Some((d, surface.id.clone(), idx));
                }
            }
        }
        best.map(|(_, sid, idx)| (sid, idx))
    }
}

/// First active controller pen pixel position for `room.rs::pen_position`.
#[must_use]
pub(crate) fn first_pen(spots: &[PadSpot], size: (u32, u32)) -> Option<Vec2> {
    spots.iter().find(|s| s.trigger_down).map(|s| {
        Vec2::new(
            (s.pos[0] * f64::from(size.0)).clamp(0.0, f64::from(size.0.saturating_sub(1))),
            (s.pos[1] * f64::from(size.1)).clamp(0.0, f64::from(size.1.saturating_sub(1))),
        )
    })
}

/// Per-controller paint canvases composited together so multiple people paint in distinct
/// player colours simultaneously with no camera.
#[derive(Debug, Default)]
pub(crate) struct PadPaintCanvases {
    canvases: BTreeMap<usize, paint::Canvas>,
    /// [`PadSpot::recentred`] of each controller when it was last drawn.
    recentred: BTreeMap<usize, u32>,
    cleared: u64,
    brought_back: u64,
    scratch: Rgba,
}

impl PadPaintCanvases {
    /// Draws controller paint strokes onto `out`, dividing `stroke` by `3.0` to match room scale.
    pub(crate) fn run(
        &mut self,
        out: &mut Rgba,
        inputs: &crate::room::Inputs,
        style: (Brush, f32, f32),
        t: f64,
        wipe: u64,
    ) {
        let size = (out.width, out.height);
        let (brush, stroke, fade_seconds) = style;
        self.wipe(wipe, t);
        if inputs.paint_back != self.brought_back {
            self.brought_back = inputs.paint_back;
            if inputs.paint_back == wipe {
                for canvas in self.canvases.values_mut() {
                    canvas.bring_back(t);
                }
            }
        }
        self.render(
            out,
            &inputs.pad_spots,
            size,
            brush,
            stroke / 3.0,
            fade_seconds,
            t,
            wipe,
        );
    }

    /// How many strokes all the controllers have drawn.
    pub(crate) fn strokes(&self) -> usize {
        self.canvases.values().map(paint::Canvas::strokes).sum()
    }

    /// Wipes every canvas when `wipe` has moved on.
    fn wipe(&mut self, wipe: u64, t: f64) {
        if wipe != self.cleared {
            for canvas in self.canvases.values_mut() {
                canvas.wipe(t);
            }
            self.cleared = wipe;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn render(
        &mut self,
        out: &mut Rgba,
        spots: &[PadSpot],
        size: (u32, u32),
        brush: Brush,
        stroke_px: f32,
        fade_seconds: f32,
        t: f64,
        wipe: u64,
    ) {
        let (w, h) = size;
        self.wipe(wipe, t);
        out.width = w;
        out.height = h;
        out.data.clear();
        out.data.resize(w as usize * h as usize * 4, 0);

        for (&idx, canvas) in &mut self.canvases {
            if !spots.iter().any(|s| s.pad_index == idx) {
                canvas.pen(None, t);
            }
        }
        for spot in spots {
            let canvas = self
                .canvases
                .entry(spot.pad_index)
                .or_insert_with(|| paint::Canvas::new(w, h));
            let color = [
                f32::from(spot.rgb[0]) / 255.0,
                f32::from(spot.rgb[1]) / 255.0,
                f32::from(spot.rgb[2]) / 255.0,
                1.0,
            ];
            canvas.set_style(paint::Style {
                brush,
                color,
                size: stroke_px,
            });
            let pen = spot.trigger_down.then(|| {
                Vec2::new(
                    (spot.pos[0] * f64::from(w)).clamp(0.0, f64::from(w.saturating_sub(1))),
                    (spot.pos[1] * f64::from(h)).clamp(0.0, f64::from(h.saturating_sub(1))),
                )
            });
            let was = self.recentred.insert(spot.pad_index, spot.recentred);
            if was.is_some_and(|n| n != spot.recentred) {
                // Put back in the middle: the line ends where it was, and a new one starts.
                canvas.pen(None, t);
            }
            canvas.pen(pen, t);
        }
        for canvas in self.canvases.values() {
            if canvas.strokes() == 0 {
                continue;
            }
            canvas.render(&mut self.scratch, fade_seconds, t);
            composite_over(out, &self.scratch);
        }
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn composite_over(dst: &mut Rgba, src: &Rgba) {
    if dst.width != src.width || dst.height != src.height {
        return;
    }
    for (d, s) in dst.data.chunks_exact_mut(4).zip(src.data.chunks_exact(4)) {
        let sa = f32::from(s[3]) / 255.0;
        if sa <= 0.0 {
            continue;
        }
        if d[3] == 0 {
            d.copy_from_slice(s);
            continue;
        }
        let da = f32::from(d[3]) / 255.0;
        let oa = sa + da * (1.0 - sa);
        if oa <= 0.0 {
            continue;
        }
        for i in 0..3 {
            let num = f32::from(s[i]) * sa + f32::from(d[i]) * da * (1.0 - sa);
            d[i] = (num / oa).clamp(0.0, 255.0).round() as u8;
        }
        d[3] = (oa * 255.0).clamp(0.0, 255.0).round() as u8;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::room::{pen_position, render, Inputs, State};
    use lumap_core::arcade::PLAYER_COLOURS;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{
        ControllerDevice, ControllerKey, GamepadSource, GamepadState,
    };
    use std::time::Duration;

    fn gyro_pad(mac_last: u8, gyro: [f32; 3], lt: u8) -> ControllerDevice {
        ControllerDevice {
            key: ControllerKey::Mac([1, 2, 3, 4, 5, mac_last]),
            slot: mac_last,
            rumble_slot: None,
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::SonyHid,
                motion: true,
                accel: [0.0, 1.0, 0.0],
                gyro,
                lt,
                ..GamepadState::default()
            },
        }
    }

    fn rgba_at(frame: &lumap_sources::Frame, x: usize, y: usize) -> [u8; 4] {
        let i = (y * frame.width as usize + x) * 4;
        [
            frame.rgba[i],
            frame.rgba[i + 1],
            frame.rgba[i + 2],
            frame.rgba[i + 3],
        ]
    }

    #[test]
    fn two_people_draw_in_two_colours_with_no_camera() {
        let mut editor = Editor::new(demo_project(), None);
        let t0 = Instant::now();
        // Frame 0: both gyro pads join, no camera attached.
        editor.set_pads_at(
            &[
                gyro_pad(1, [0.0, 0.0, 0.0], 0),
                gyro_pad(2, [0.0, 0.0, 0.0], 0),
            ],
            t0,
        );
        assert!(editor.has_gyro_pad());
        let kind = SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Controller,
            brush: Brush::Ink,
            color: [1.0, 1.0, 1.0, 1.0],
            size: 24.0,
            fade_seconds: 0.0,
        };
        let mut state = State::default();
        // Pad 1 turns left (x < 0.5) while aiming with trigger; Pad 2 turns right (x > 0.5).
        for step in 1..=20u64 {
            let now = t0 + Duration::from_millis(step * 20);
            editor.set_pads_at(
                &[
                    gyro_pad(1, [0.0, 20.0, 0.0], 255),
                    gyro_pad(2, [0.0, -20.0, 0.0], 255),
                ],
                now,
            );
            let spots = editor.pad_paint_spots("left");
            assert_eq!(spots.len(), 2);
            let inputs = Inputs {
                pad_spots: spots,
                ..Inputs::default()
            };
            assert!(inputs.vision.is_none(), "no camera plugged in or attached");
            let _ = pen_position(&inputs, PaintInput::Controller, (640, 360));
            render(&kind, &inputs, &mut state, 0.02, step as f64 * 0.02, 0);
        }
        let views = editor.controller_pointers();
        assert_eq!(views.len(), 2);
        assert_eq!(views[0].rgb, PLAYER_COLOURS[0]);
        assert_eq!(views[1].rgb, PLAYER_COLOURS[1]);
        assert!(views[0].pos[0] < 0.4, "pad 1 drew left: {:?}", views[0].pos);
        assert!(
            views[1].pos[0] > 0.6,
            "pad 2 drew right: {:?}",
            views[1].pos
        );

        // Render one more frame to inspect pixel colours at Pad 1's and Pad 2's strokes.
        let spots = editor.pad_paint_spots("left");
        let inputs = Inputs {
            pad_spots: spots.clone(),
            ..Inputs::default()
        };
        let frame = render(&kind, &inputs, &mut state, 0.02, 0.5, 0);
        let p0x = (spots[0].pos[0] * 640.0).round() as usize;
        let p0y = (spots[0].pos[1] * 360.0).round() as usize;
        let p1x = (spots[1].pos[0] * 640.0).round() as usize;
        let p1y = (spots[1].pos[1] * 360.0).round() as usize;
        let c0 = rgba_at(&frame, p0x.min(639), p0y.min(359));
        let c1 = rgba_at(&frame, p1x.min(639), p1y.min(359));
        assert!(
            c0[3] > 200 && c1[3] > 200,
            "both drew opaque: {c0:?} {c1:?}"
        );
        assert_eq!([c0[0], c0[1], c0[2]], PLAYER_COLOURS[0]);
        assert_eq!([c1[0], c1[1], c1[2]], PLAYER_COLOURS[1]);
    }

    #[test]
    fn a_recentred_aim_starts_a_new_line_in_the_middle_and_draws_none_on_the_way() {
        let stick = |mut pad: ControllerDevice| {
            pad.state.buttons = GamepadButtons(GamepadButtons::R3);
            pad
        };
        let kind = SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Controller,
            brush: Brush::Ink,
            color: [1.0; 4],
            size: 24.0,
            fade_seconds: 0.0,
        };
        for by_button in [false, true] {
            let mut editor = Editor::new(demo_project(), None);
            let mut state = State::default();
            let mut now = Instant::now();
            let mut t = 0.0;
            let mut read = |editor: &mut Editor, pad: ControllerDevice| {
                now += Duration::from_millis(20);
                editor.set_pads_at(&[pad], now);
            };
            let mut draw = |editor: &Editor| {
                t += 0.02;
                let inputs = Inputs {
                    pad_spots: editor.pad_paint_spots("left"),
                    ..Inputs::default()
                };
                render(&kind, &inputs, &mut state, 0.02, t, 0)
            };
            read(&mut editor, gyro_pad(1, [0.0; 3], 0));
            // Right, then down, with the trigger held: a hand's width off the middle, near
            // enough that a jump back would be joined up with a line.
            for gyro in [[0.0, -30.0, 0.0], [-30.0, 0.0, 0.0]] {
                for _ in 0..5 {
                    read(&mut editor, gyro_pad(1, gyro, 255));
                    draw(&editor);
                }
            }
            let [x, y] = editor.controller_pointers()[0].pos;
            assert!((x - 0.6).abs() < 0.01 && (y - 0.6).abs() < 0.01, "{x} {y}");
            // Still held. The frame of the press itself is never drawn: paint has a thread of
            // its own and may miss it.
            if by_button {
                editor.recentre_controllers();
            } else {
                read(&mut editor, stick(gyro_pad(1, [0.0; 3], 255)));
            }
            read(&mut editor, gyro_pad(1, [0.0; 3], 255));
            assert_eq!(editor.controller_pointers()[0].pos, [0.5, 0.5]);
            draw(&editor);
            for _ in 0..5 {
                read(&mut editor, gyro_pad(1, [0.0, 30.0, 0.0], 255));
                draw(&editor);
            }
            let frame = draw(&editor);
            let alpha =
                |x: f64, y: f64| rgba_at(&frame, (x * 640.0) as usize, (y * 360.0) as usize)[3];
            assert!(alpha(0.55, 0.5) > 200, "the first line is there");
            assert_eq!(alpha(0.55, 0.55), 0, "no line back to the middle");
            assert!(alpha(0.45, 0.5) > 200, "the next one starts in the middle");
        }
    }

    #[test]
    fn a_show_paints_with_a_controller_only_when_its_paint_says_so() {
        let mut editor = Editor::new(demo_project(), None);
        let paint = |input| SourceKind::Paint {
            projector: "left".into(),
            input,
            brush: Brush::Ink,
            color: [1.0; 4],
            size: 24.0,
            fade_seconds: 0.0,
        };
        editor.add_source(paint(PaintInput::Light));
        assert!(!editor.paints_with_controller());
        editor.add_source(paint(PaintInput::Controller));
        assert!(editor.paints_with_controller());
    }

    #[test]
    fn scanned_angled_wall_scales_pointer_step_and_corner_and_hold_work() {
        let mut editor = Editor::new(demo_project(), None);
        editor.scans.put(crate::scan::leaning_scan("left"));
        let t0 = Instant::now();
        editor.set_pads_at(&[gyro_pad(1, [0.0, 0.0, 0.0], 0)], t0);
        editor.set_pads_at(
            &[gyro_pad(1, [0.0, -30.0, 0.0], 255)],
            t0 + Duration::from_millis(250),
        );
        let ptr = editor.controller_arcade_pointer().unwrap();
        assert!(ptr[0] > 0.5);
        let hits = editor.controller_hold_hits(&[[0.0, 0.0, 0.4, 0.4], [0.5, 0.0, 1.0, 1.0]]);
        assert_eq!(hits, vec![false, true]);
    }
}
