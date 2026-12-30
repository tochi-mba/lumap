//! Non-blocking optical beacon scanner: turns every controller's lightbar off, then one at a
//! time full white, to locate each lamp's exact position in the webcam, scanned projector,
//! surface, and Stage Kit.

use super::ScanData;
use crate::camera::CameraHub;
use crate::state::lamps::{Lighting, DARK};
use crate::state::Editor;
use lumap_core::game::{stage_point_for_output, ControllerLocation, RumblePulse};
use lumap_core::geom::Vec2;
use lumap_core::project::{Project, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::Frame;
use lumap_vision::correspondence::{pixel_near, Correspondence};
use lumap_vision::spots::{locate_beacon, BeaconHit};
use lumap_vision::Rgba;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const DARK_SETTLE: Duration = Duration::from_millis(320);
const LIT_SETTLE: Duration = Duration::from_millis(380);
/// After a lamp nobody saw: longer in the dark, in case its light is only late in the picture
/// and would be taken for the next one's.
const AFTER_A_MISS: Duration = Duration::from_millis(1200);
/// How long one lamp is looked for.
const LOOK_FOR: Duration = Duration::from_secs(2);
/// How long a light bar may take to be reached (a link that has only just opened).
const LINK_WAIT: Duration = Duration::from_millis(2500);
/// Extra margin waited on top of a measured camera delay so the delayed picture has arrived.
const LAG_PAD: Duration = Duration::from_millis(500);
/// Upper cap on measured camera delay honoured during beacon locating (covers 3-4 s phone cameras).
const MAX_LAG: Duration = Duration::from_secs(6);
const TIMEOUT: Duration = Duration::from_secs(5);

/// UI-friendly snapshot of a running or failed controller beacon localisation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeaconView {
    /// Beacon scan in progress (step caption).
    Running(String),
    /// Beacon scan ended with an explanation.
    Failed(String),
}

/// What is being done about the lamp looked for now.
#[derive(Debug)]
enum Phase {
    /// Every light bar is out, for a clean picture to compare with.
    Dark {
        /// When the lights went out.
        started: Instant,
        /// The camera's frame counter then.
        seen_at_start: Option<u64>,
        /// How long they stay out at least.
        settle: Duration,
    },
    /// This lamp alone is lit bright white.
    Lit {
        /// When it was lit.
        started: Instant,
        /// The picture with every light out.
        dark: Rgba,
        /// The camera's frame counter at that picture.
        dark_seen: u64,
        /// Last frame counter already inspected, so stale frames are never re-compared.
        last_seen: u64,
    },
}

/// What came of looking at one more picture.
#[derive(Debug, PartialEq, Eq)]
enum Step {
    /// Keep looking.
    Going,
    /// Done with this lamp: where it is, or why it was not found.
    Next(Result<String, String>),
    /// Nothing can be located now, and why.
    Over(String),
}

/// Finds lamps one at a time by their own light: every light bar goes dark, one is lit, the
/// camera looks, and the next one follows.
#[derive(Debug)]
pub struct BeaconScan {
    /// The controller looked for now; empty for one lumap reaches only by its light bar.
    id: String,
    waiting: VecDeque<String>,
    phase: Phase,
    /// How many there were to find.
    total: usize,
    found: usize,
    /// Those not found: their names, and why.
    missed: Vec<(String, String)>,
    /// What the last one found was told.
    last_found: String,
    /// Active camera device name used to prefer scans taken by the same camera.
    device: Option<String>,
}

impl BeaconScan {
    /// Starts looking for the controllers `ids` ([`Editor::lamps_to_locate`]), in that order.
    #[must_use]
    pub fn start(ids: Vec<String>, now: Instant) -> Self {
        let total = ids.len().max(1);
        let mut waiting = VecDeque::from(ids);
        Self {
            id: waiting.pop_front().unwrap_or_default(),
            waiting,
            phase: Phase::Dark {
                started: now,
                seen_at_start: None,
                settle: DARK_SETTLE,
            },
            total,
            found: 0,
            missed: Vec::new(),
            last_found: String::new(),
            device: None,
        }
    }

    /// The controller looked for now.
    #[must_use]
    pub fn looking_for(&self) -> &str {
        &self.id
    }

    /// What every light bar shows meanwhile: all dark, or this lamp alone lit.
    #[must_use]
    pub fn lighting(&self) -> Lighting {
        let light = match self.phase {
            Phase::Dark { .. } => DARK,
            Phase::Lit { .. } => ([255, 255, 255], 0, 0),
        };
        Lighting::Only(self.id.clone(), light)
    }

    /// "Pad 2 (2 of 3)", or what one controller on its own is called.
    fn who(&self, editor: &Editor) -> String {
        let name = name_of(editor, &self.id);
        if self.total > 1 {
            let at = self.total - self.waiting.len();
            format!("{name} ({at} of {})", self.total)
        } else {
            name
        }
    }

    /// Looks at the camera's newest picture (`seen` counts them; `lag` is how late they are).
    fn look(
        &mut self,
        editor: &mut Editor,
        seen: u64,
        latest: impl FnOnce() -> Option<Rgba>,
        lag: Duration,
        now: Instant,
    ) -> Step {
        if !self.id.is_empty() && editor.game.pads.find(&self.id).is_none() {
            return Step::Next(Err(format!(
                "{} went away. Switch it on and locate it again.",
                name_of(editor, &self.id)
            )));
        }
        let who = self.who(editor);
        let lag_wait = if lag.is_zero() {
            Duration::ZERO
        } else {
            lag + LAG_PAD
        };
        match &mut self.phase {
            Phase::Dark {
                started,
                seen_at_start,
                settle,
            } => {
                say(editor, format!("{who}: every light goes out..."));
                let waited = now.saturating_duration_since(*started);
                let reached = if self.id.is_empty() {
                    editor.game.pads.spare_light.is_some()
                } else {
                    editor.light_link(&self.id).is_some()
                };
                if !reached {
                    if waited < LINK_WAIT {
                        return Step::Going;
                    }
                    return Step::Next(Err(format!(
                        "lumap has no light on {} to look for: an Xbox controller has none, and \
                         another app may be holding a PlayStation one. Press Place it.",
                        name_of(editor, &self.id)
                    )));
                }
                let base = *seen_at_start.get_or_insert(seen);
                if waited >= *settle + lag_wait && seen > base {
                    if let Some(dark) = latest() {
                        self.phase = Phase::Lit {
                            started: now,
                            dark,
                            dark_seen: seen,
                            last_seen: seen,
                        };
                        return Step::Going;
                    }
                }
                if waited > TIMEOUT + lag_wait {
                    return Step::Over(
                        "No picture came from the camera. Check that it is connected.".into(),
                    );
                }
            }
            Phase::Lit {
                started,
                dark,
                dark_seen,
                last_seen,
            } => {
                say(
                    editor,
                    format!("{who}: its light is on, the camera is looking..."),
                );
                let waited = now.saturating_duration_since(*started);
                if waited >= LIT_SETTLE + lag_wait && seen > *last_seen {
                    *last_seen = seen;
                    if let Some(hit) = latest().and_then(|lit| locate_beacon(dark, &lit)) {
                        return Step::Next(Ok(place(
                            editor,
                            &self.id,
                            self.device.as_deref(),
                            hit,
                        )));
                    }
                }
                if waited > LOOK_FOR + lag_wait {
                    if *last_seen == *dark_seen {
                        return Step::Next(Err(
                            "The camera was too slow to send a new picture. Hold the controller \
                             still and try again."
                                .into(),
                        ));
                    }
                    return Step::Next(Err(format!(
                        "The camera did not see {}'s light. Turn its light bar toward the camera \
                         and locate it again, or press Place it. If it stays blue, set \
                         DS4Windows' Lightbar Mode to Passthru.",
                        name_of(editor, &self.id)
                    )));
                }
            }
        }
        Step::Going
    }

    /// Notes what came of this lamp and turns to the next; `false` when there is none.
    fn turn_to_next(
        &mut self,
        editor: &mut Editor,
        came_of_it: Result<String, String>,
        now: Instant,
    ) -> bool {
        let missed = came_of_it.is_err();
        match came_of_it {
            Ok(place) => {
                self.found += 1;
                self.last_found = place;
            }
            Err(why) => {
                if let Some(live) = editor.game.pads.live.get_mut(&self.id) {
                    live.trouble = Some(why.clone());
                }
                self.missed.push((name_of(editor, &self.id), why));
            }
        }
        let Some(next) = self.waiting.pop_front() else {
            return false;
        };
        self.id = next;
        self.phase = Phase::Dark {
            started: now,
            seen_at_start: None,
            settle: if missed { AFTER_A_MISS } else { DARK_SETTLE },
        };
        true
    }

    /// Says how it went, once every lamp was looked for.
    fn sum_up(&self, editor: &mut Editor) {
        editor.game.beacon_view = None;
        match self.missed.as_slice() {
            [] if self.total == 1 => editor.status.clone_from(&self.last_found),
            [] if self.total == 2 => editor.status = "Both lamps are located.".into(),
            [] => editor.status = format!("All {} lamps are located.", self.total),
            [(_, why)] if self.total == 1 => {
                editor.game.beacon_view = Some(BeaconView::Failed(why.clone()));
            }
            missed => {
                let names: Vec<&str> = missed.iter().map(|(name, _)| name.as_str()).collect();
                let said = format!(
                    "{} of {} lamps located. Not found: {}.",
                    self.found,
                    self.total,
                    names.join(", ")
                );
                editor.status.clone_from(&said);
                editor.game.beacon_view = Some(BeaconView::Failed(said));
            }
        }
    }
}

/// What the controller `id` is called in a sentence.
fn name_of(editor: &Editor, id: &str) -> String {
    if id.is_empty() {
        "The controller".into()
    } else {
        editor.pad_name(id)
    }
}

fn say(editor: &mut Editor, step: String) {
    editor.game.beacon_view = Some(BeaconView::Running(step));
}

/// Keeps where `hit` says the controller `id` is, taps it, and says where that is.
fn place(editor: &mut Editor, id: &str, camera: Option<&str>, hit: BeaconHit) -> String {
    let scans = editor.scans.ready();
    let at = map_hit_to_location_for_camera(&editor.project, &scans, camera, hit);
    let said = describe_place(&name_of(editor, id), &at);
    editor.place_lamp(id, at);
    // A gentle high-frequency tick, so one resting on a table does not shift.
    let tick = RumblePulse::new(0.0, 0.35, 65);
    if editor.project.game.is_lamp(id) {
        if editor.project.game.lamp(id).is_none_or(|l| l.rumble) {
            editor.trigger_pad_rumble(id, tick);
        }
    } else {
        editor.trigger_rumble(tick);
    }
    said
}

/// Advances `slot` one frame when lamps are being located; `lag` is how late the camera's
/// picture is, when that was measured. Returns `true` on the frame it ends (each lamp found or
/// not, or nothing could be located) so callers can start a scan reveal that waited for it.
pub fn tick(
    slot: &mut Option<BeaconScan>,
    editor: &mut Editor,
    camera: &mut CameraHub,
    device: Option<&str>,
    lag: Option<Duration>,
    now: Instant,
) -> bool {
    let Some(scan) = slot else {
        return false;
    };
    let lag = lag.unwrap_or_default().min(MAX_LAG);
    scan.device = device.map(str::to_string);
    let step = match device {
        None => Step::Over("Choose a camera first: it finds the lamps by their light.".into()),
        Some(_) if editor.show_mode => {
            Step::Over("The show is running: stop it to locate the lamps.".into())
        }
        Some(dev) => match camera.ensure(dev, now) {
            Some(stream) => {
                let seen = stream.frames_seen();
                let latest = || stream.latest().map(|f| frame_to_rgba(&f));
                scan.look(editor, seen, latest, lag, now)
            }
            None => waiting_for_camera(scan, editor, now),
        },
    };
    let over = match step {
        Step::Going => false,
        Step::Next(came_of_it) => {
            let over = !scan.turn_to_next(editor, came_of_it, now);
            if over {
                scan.sum_up(editor);
            }
            over
        }
        Step::Over(why) => {
            editor.game.beacon_view = Some(BeaconView::Failed(why));
            true
        }
    };
    if over {
        *slot = None;
    }
    over
}

/// The camera has no picture yet.
fn waiting_for_camera(scan: &BeaconScan, editor: &mut Editor, now: Instant) -> Step {
    let (Phase::Dark { started, .. } | Phase::Lit { started, .. }) = &scan.phase;
    if now.saturating_duration_since(*started) > TIMEOUT {
        return Step::Over("The camera did not start in time to locate anything.".into());
    }
    let who = scan.who(editor);
    say(editor, format!("{who}: starting the camera..."));
    Step::Going
}

/// Re-maps an already recorded controller location against newly completed projector `scans`.
/// Returns `Some(updated)` if a projector mapping was added or changed. One put by hand on a
/// projector's picture stays on that spot of it when the camera never saw it there, or does not
/// see it now.
#[must_use]
#[allow(clippy::float_cmp)] // Copied or not: the very same numbers.
pub fn remap_location(
    project: &Project,
    scans: &[std::sync::Arc<ScanData>],
    loc: &ControllerLocation,
) -> Option<ControllerLocation> {
    if scans.is_empty() {
        return None;
    }
    let hit = BeaconHit {
        camera_pos: Vec2::new(loc.camera_pos[0], loc.camera_pos[1]),
        camera_px: [0, 0],
        confidence: loc.confidence,
    };
    let updated = ControllerLocation {
        by_hand: loc.by_hand,
        ..map_hit_to_location(project, scans, hit)
    };
    let picked = loc.projector.as_deref().zip(loc.projector_pos);
    let updated = match picked.filter(|_| loc.by_hand) {
        // With no scan its place in the camera's picture was only copied from the projector's.
        Some((projector, [x, y])) if updated.projector.is_none() || loc.camera_pos == [x, y] => {
            let at = Vec2::new(x, y);
            let scan = scans.iter().find(|s| s.projector == projector)?;
            place_by_hand(project, projector, at, seen_by_camera(scan, at))
        }
        _ => updated,
    };
    (updated.projector.is_some() && updated != *loc).then_some(updated)
}

/// Keeps no place in `after`, an edit of `before` (or a show just opened), that is told by what
/// the show no longer has. Where the one controller that does everything was found goes with its
/// surface, its projector, or the scan the projector was found with. A lamp still stands where it
/// stood when a surface is deleted: its place only stops naming that surface.
pub fn forget_lost(before: Option<&Project>, after: &mut Project) {
    let Project {
        game,
        surfaces,
        outputs,
        ..
    } = after;
    let surface_gone = |loc: &ControllerLocation| {
        let named = loc.surface_id.as_ref();
        named.is_some_and(|id| surfaces.iter().all(|s| s.id != *id))
    };
    let projector_gone = |loc: &ControllerLocation| {
        loc.projector.as_deref().is_some_and(|id| {
            let had_scan = before
                .and_then(|p| p.output(id))
                .is_some_and(|o| o.scan.is_some());
            let now = outputs.iter().find(|o| o.id == id);
            // One put by hand was put on the projector's picture, which needs no scan.
            now.is_none_or(|o| !loc.by_hand && had_scan && o.scan.is_none())
        })
    };
    let found = game.controller_location.as_ref();
    if found.is_some_and(|loc| surface_gone(loc) || projector_gone(loc)) {
        game.controller_location = None;
    }
    for lamp in &mut game.lamps {
        if lamp.location.as_ref().is_some_and(projector_gone) {
            lamp.location = None;
        }
        if let Some(loc) = &mut lamp.location {
            if surface_gone(loc) {
                loc.surface_id = None;
            }
        }
    }
}

/// Human summary for toast / status bar.
#[must_use]
pub fn describe_location(loc: &ControllerLocation) -> String {
    describe_place("Controller", loc)
}

/// Where the lamp called `name` is, in words.
#[must_use]
pub fn describe_place(name: &str, loc: &ControllerLocation) -> String {
    let how = if loc.by_hand {
        "placed by hand"
    } else {
        "located"
    };
    match (&loc.projector, &loc.surface_id) {
        (Some(proj), Some(surf)) => format!(
            "{name} {how} on {surf} (projector {proj}: {:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (Some(proj), None) => format!(
            "{name} {how} in projector {proj}'s light ({:.0}%, {:.0}%)",
            loc.stage_pos[0] * 100.0,
            loc.stage_pos[1] * 100.0
        ),
        (None, _) => format!(
            "{name} {how} in camera view ({:.0}%, {:.0}%)",
            loc.camera_pos[0] * 100.0,
            loc.camera_pos[1] * 100.0
        ),
    }
}

/// Maps a camera-space [`BeaconHit`] through ready projector scans and onto the Stage Kit.
#[must_use]
pub fn map_hit_to_location(
    project: &Project,
    scans: &[std::sync::Arc<ScanData>],
    hit: BeaconHit,
) -> ControllerLocation {
    map_hit_to_location_for_camera(project, scans, None, hit)
}

/// Maps a camera-space [`BeaconHit`] preferring scans captured by `camera` (or legacy scans with
/// no recorded camera name) so multi-camera rigs never mix up scans.
#[must_use]
pub fn map_hit_to_location_for_camera(
    project: &Project,
    scans: &[std::sync::Arc<ScanData>],
    camera: Option<&str>,
    hit: BeaconHit,
) -> ControllerLocation {
    let matches_cam = |scan: &ScanData| match camera.filter(|c| !c.is_empty()) {
        Some(dev) => scan.stats.camera.is_empty() || scan.stats.camera == dev,
        None => true,
    };
    for scan in scans.iter().filter(|s| matches_cam(s)) {
        if let Some(proj_px) = lookup_corr(&scan.corr, hit.camera_pos) {
            let pw = f64::from(scan.corr.proj_w.max(1));
            let ph = f64::from(scan.corr.proj_h.max(1));
            let pn = [
                (proj_px.x / pw).clamp(0.0, 1.0),
                (proj_px.y / ph).clamp(0.0, 1.0),
            ];
            let stage_pos = stage_point_for_output(project, &scan.projector, pn);
            let surface_id = surface_containing(project, &scan.projector, Vec2::new(pn[0], pn[1]));
            return ControllerLocation {
                camera_pos: [hit.camera_pos.x, hit.camera_pos.y],
                projector: Some(scan.projector.clone()),
                projector_pos: Some(pn),
                stage_pos,
                surface_id,
                confidence: hit.confidence,
                by_hand: false,
            };
        }
    }
    ControllerLocation {
        camera_pos: [hit.camera_pos.x, hit.camera_pos.y],
        projector: None,
        projector_pos: None,
        stage_pos: [hit.camera_pos.x, hit.camera_pos.y],
        surface_id: None,
        confidence: hit.confidence,
        by_hand: false,
    }
}

/// Where a lamp put by hand at `at` (0 to 1) of the picture of `output` stands; `camera` is
/// where the camera sees that place, when a scan can tell.
#[must_use]
pub fn place_by_hand(
    project: &Project,
    output: &str,
    at: Vec2,
    camera: Option<Vec2>,
) -> ControllerLocation {
    let at = [at.x.clamp(0.0, 1.0), at.y.clamp(0.0, 1.0)];
    ControllerLocation {
        camera_pos: camera.map_or(at, |c| [c.x, c.y]),
        projector: Some(output.to_string()),
        projector_pos: Some(at),
        stage_pos: stage_point_for_output(project, output, at),
        surface_id: surface_containing(project, output, Vec2::new(at[0], at[1])),
        confidence: 1.0,
        by_hand: true,
    }
}

/// Where the main camera of `scan` sees the point `at` (0 to 1) of its projector's picture, 0
/// to 1 across and down the camera's; `None` where it read nothing.
#[must_use]
pub fn seen_by_camera(scan: &ScanData, at: Vec2) -> Option<Vec2> {
    let corr = &scan.corr;
    let (w, h) = (corr.proj_w.max(1), corr.proj_h.max(1));
    let px = Vec2::new(at.x * f64::from(w), at.y * f64::from(h));
    let (x, y) = pixel_near(px, w, h);
    let seen = scan.map.reading(x, y)?;
    Some(Vec2::new(
        (seen.x / f64::from(corr.cam_w.max(1))).clamp(0.0, 1.0),
        (seen.y / f64::from(corr.cam_h.max(1))).clamp(0.0, 1.0),
    ))
}

fn frame_to_rgba(f: &Frame) -> Rgba {
    Rgba {
        width: f.width,
        height: f.height,
        data: f.rgba.clone(),
    }
}

fn lookup_corr(corr: &Correspondence, cam_pos: Vec2) -> Option<Vec2> {
    if corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let at = Vec2::new(
        cam_pos.x * f64::from(corr.cam_w),
        cam_pos.y * f64::from(corr.cam_h),
    );
    let (cx, cy) = pixel_near(at, corr.cam_w, corr.cam_h);
    let (cx, cy) = (i64::from(cx), i64::from(cy));
    let mut best: Option<(i64, Vec2)> = None;
    for max_r in [6i64, 18] {
        for dy in -max_r..=max_r {
            for dx in -max_r..=max_r {
                let d2 = dx * dx + dy * dy;
                if d2 > max_r * max_r {
                    continue;
                }
                let (nx, ny) = (cx + dx, cy + dy);
                if nx < 0 || ny < 0 || nx >= i64::from(corr.cam_w) || ny >= i64::from(corr.cam_h) {
                    continue;
                }
                if let Some(p) = corr.get(nx as u32, ny as u32) {
                    if best.is_none_or(|b| d2 < b.0) {
                        best = Some((d2, p));
                    }
                }
            }
        }
        if best.is_some() {
            break;
        }
    }
    best.map(|(_, p)| p)
}

fn surface_containing(project: &Project, output: &str, pt: Vec2) -> Option<String> {
    project
        .surfaces_for_output(output)
        .into_iter()
        .rev()
        .find(|s| s.visible && point_in_surface(s, pt))
        .map(|s| s.id.clone())
}

fn point_in_surface(surface: &Surface, pt: Vec2) -> bool {
    let q = match &surface.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => [
            b.evaluate(0.0, 0.0),
            b.evaluate(1.0, 0.0),
            b.evaluate(1.0, 1.0),
            b.evaluate(0.0, 1.0),
        ],
    };
    let mut inside = false;
    let mut j = 3;
    for i in 0..4 {
        let a = q[i];
        let b = q[j];
        let crosses = (a.y > pt.y) != (b.y > pt.y);
        if crosses {
            let x_int = a.x + (pt.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if pt.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

#[cfg(test)]
#[path = "beacon_tests.rs"]
mod tests;
