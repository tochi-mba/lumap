//! An alignment check under way: per projector, coded inset-light pairs and their inverses
//! ([`align::code`], [`align::inset`]). Each lit surface is pulled in by 6 and 14 projector px
//! (or 3 and 6 on narrow faces) so the edge is measured on the object's own face, away from
//! depth jumps and colour changes, while the inverse frame keeps the camera's exposure steady.

use super::{Report, Surface};
use crate::editor::lab::photo::Taker;
use crate::editor::scan::ScanData;
use crate::editor::LumapApp;
use lumap_core::geom::Vec2;
use lumap_vision::align::code::{self, AreaBounds, CodePlan};
use lumap_vision::align::inset;
use lumap_vision::align::{self, CodedPhotos, Outline, Settings};
use lumap_vision::{outline, Gray, Rgba};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The dim base grey holding the camera's exposure steady.
const BASE_LEVEL: u8 = inset::DEFAULT_BASE_LEVEL;
/// The camera pixels round a point the scan's local slope is fitted over.
const SLOPE_RADIUS: f64 = 14.0;
/// Default per-photo duration estimate (seconds) before camera lag is measured.
const DEFAULT_PHOTO_SECS: f64 = 2.5;

/// A surface being checked.
struct Target {
    id: String,
    z: i32,
    outline: Outline,
    checks: Vec<align::Check>,
    shifts: Vec<align::Shift>,
}

/// A projector whose surfaces are being checked.
struct Wall {
    id: String,
    size: (u32, u32),
    scan: Arc<ScanData>,
    /// Target indices ordered by stacking order (`z` ascending).
    targets: Vec<usize>,
    /// Flattened areas aligned with `targets`.
    areas: Vec<AreaBounds>,
    /// Coded pair schedule separating nearby areas.
    plan: CodePlan,
    /// Per-pair lit contrast level (halved once if a lit face clips white).
    pair_levels: Vec<u8>,
    /// Whether each pair has already retried at half level.
    retried: Vec<bool>,
    /// Captured `(A, B)` gray frames per pair.
    captured: Vec<(Option<Gray>, Option<Gray>)>,
    /// Preview photo shown on the alignment sheet.
    photo: Option<Arc<Rgba>>,
}

impl Wall {
    fn total_photos(&self) -> usize {
        self.plan.pair_count * 2
    }
}

/// An alignment check under way.
pub struct Run {
    targets: Vec<Target>,
    /// Which wall each target is on.
    on: Vec<usize>,
    walls: Vec<Wall>,
    skipped: Vec<Surface>,
    settings: Settings,
    /// Current wall index.
    at: usize,
    /// Current photo index inside the wall (`0..plan.pair_count * 2`).
    photo_idx: usize,
    /// Cached measured camera lag used for the remaining-time estimate.
    photo_secs: f64,
    taker: Taker,
    /// When it started.
    since: Option<Instant>,
}

impl Run {
    /// Checks the check can run and makes it: every surface asked about that can be checked,
    /// and why each of the rest cannot. An error when none can, or the wall is not free.
    pub fn start(
        app: &LumapApp,
        surfaces: &[String],
        settings: Settings,
    ) -> Result<(Self, Vec<Surface>), String> {
        let e = &app.editor;
        if !e.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to check the \
                 alignment."
                    .into(),
            );
        }
        if app.scan_running() {
            return Err("A scan is running.".into());
        }
        let wanted: Vec<&lumap_core::project::Surface> = if surfaces.is_empty() {
            e.project.surfaces.iter().filter(|s| s.visible).collect()
        } else {
            surfaces
                .iter()
                .map(|id| e.project.surface(id).ok_or(format!("No surface {id}.")))
                .collect::<Result<_, _>>()?
        };
        if wanted.is_empty() {
            return Err("There are no surfaces to check.".into());
        }
        let (targets, on, mut walls, skipped) = collect_targets(e, wanted)?;
        let lit_level = inset::lit_level_for_exposure(None, BASE_LEVEL);
        for (w, wall) in walls.iter_mut().enumerate() {
            plan_wall(wall, w, &targets, &on, lit_level);
        }
        let photo_secs = app
            .live
            .camera_lag
            .map_or(DEFAULT_PHOTO_SECS, |lag: Duration| {
                (lag.as_secs_f64() + 0.9).max(1.0)
            });
        Ok((
            Self {
                targets,
                on,
                walls,
                skipped: Vec::new(),
                settings,
                at: 0,
                photo_idx: 0,
                photo_secs,
                taker: Taker::default(),
                since: None,
            },
            skipped,
        ))
    }

    /// The run, with the surfaces that could not be checked kept for the report.
    #[must_use]
    pub fn with_skipped(mut self, skipped: Vec<Surface>, now: Instant) -> Self {
        self.skipped = skipped;
        self.since = Some(now);
        self
    }

    /// Plain progress text for the alignment sheet, without internal jargon.
    pub fn progress(&self) -> String {
        let total: usize = self.walls.iter().map(Wall::total_photos).sum();
        if total == 0 {
            return "Checking every edge.".into();
        }
        let done_before: usize = self
            .walls
            .iter()
            .take(self.at)
            .map(Wall::total_photos)
            .sum();
        let current = (done_before + self.photo_idx + 1).min(total);
        let left = total.saturating_sub(current);
        let secs = (left as f64 * self.photo_secs).round() as u64;
        if left > 0 && secs > 0 {
            format!("Checking every edge: photo {current} of {total} (about {secs} s left).")
        } else {
            format!("Checking every edge: photo {current} of {total}.")
        }
    }

    /// Moves the check on. `None` while it runs; its report, or why it stopped, when it ends.
    /// The projectors are given back either way.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Report, String>> {
        let ended = match self.step(app, now) {
            Ok(None) => return None,
            Ok(Some(report)) => Ok(report),
            Err(e) => Err(e),
        };
        app.editor.scan_pattern = None;
        Some(ended)
    }

    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Report>, String> {
        let wall = &self.walls[self.at];
        if wall.plan.pair_count == 0 {
            self.finish_wall();
            return Ok(self.advance_wall());
        }
        let pair_idx = self.photo_idx / 2;
        let inverse = (self.photo_idx % 2) == 1;
        let size = wall.size;
        let lit_level = wall.pair_levels[pair_idx];
        let projector = wall.id.clone();
        let areas = wall.areas.clone();
        let plan = wall.plan.clone();
        let Some(photo) = self.taker.take(app, now, &projector, || {
            inset::draw_single_coded_frame(
                size, &areas, &plan, pair_idx, inverse, lit_level, BASE_LEVEL,
            )
        })?
        else {
            return Ok(None);
        };
        self.taker = Taker::default();
        let wall = &mut self.walls[self.at];
        if wall.photo.is_none() {
            wall.photo = Some(Arc::new(photo.clone()));
        }
        // Repeat a pair once at half level if any lit face clipped white.
        if !wall.retried[pair_idx] && clipped_lit_face(wall, pair_idx, inverse, &photo) {
            wall.pair_levels[pair_idx] = inset::half_level(lit_level, BASE_LEVEL);
            wall.retried[pair_idx] = true;
            wall.captured[pair_idx] = (None, None);
            self.photo_idx = pair_idx * 2;
            return Ok(None);
        }
        let gray = Gray::from_rgba(&photo);
        if inverse {
            wall.captured[pair_idx].1 = Some(gray);
        } else {
            wall.captured[pair_idx].0 = Some(gray);
        }
        self.photo_idx += 1;
        if self.photo_idx < wall.total_photos() {
            return Ok(None);
        }
        self.finish_wall();
        Ok(self.advance_wall())
    }

    fn finish_wall(&mut self) {
        let wall = &self.walls[self.at];
        let scan = Arc::clone(&wall.scan);
        let pairs: Vec<(Gray, Gray)> = wall
            .captured
            .iter()
            .filter_map(|(a, b)| Some((a.clone()?, b.clone()?)))
            .collect();
        let black = (scan.black.width > 0
            && scan.black.height > 0
            && pairs
                .first()
                .is_some_and(|p| p.0.width == scan.black.width && p.0.height == scan.black.height))
        .then_some(&scan.black);
        let photos = CodedPhotos {
            pairs: &pairs,
            black,
            response: None,
            lens: scan.lens(),
        };
        let to_cam = |p: Vec2| scan.map.sample(p);
        let slope = |c: Vec2| outline::local_map(&scan.corr, c, SLOPE_RADIUS).map(|(_, j)| j);
        let scale_at = |c: Vec2| slope(c).and_then(scale_from_jacobian);
        for (area_idx, &t) in wall.targets.iter().enumerate() {
            let target = &mut self.targets[t];
            let measured = align::measure_coded(
                &target.outline.sides,
                area_idx,
                &wall.areas,
                &wall.plan,
                wall.size,
                &photos,
                &to_cam,
                &scale_at,
                &self.settings,
            );
            target.shifts = align::shifts(&measured.checks, &slope);
            target.checks = measured.checks;
        }
    }

    fn advance_wall(&mut self) -> Option<Report> {
        self.photo_idx = 0;
        self.at += 1;
        if self.at < self.walls.len() {
            None
        } else {
            Some(self.report())
        }
    }

    /// What was found, surfaces in the order they were asked for.
    fn report(&mut self) -> Report {
        let mut surfaces: Vec<Surface> = std::mem::take(&mut self.targets)
            .into_iter()
            .zip(&self.on)
            .map(|(t, w)| {
                let wall = &self.walls[*w];
                Surface {
                    id: t.id,
                    projector: wall.id.clone(),
                    size: wall.size,
                    outline: Some(t.outline),
                    checks: t.checks,
                    shifts: t.shifts,
                    skipped: None,
                }
            })
            .collect();
        surfaces.append(&mut self.skipped);
        Report {
            surfaces,
            tolerance: self.settings.tolerance,
            round: 1,
            applied: false,
            photos: self
                .walls
                .iter()
                .filter_map(|w| w.photo.clone().map(|p| (w.id.clone(), p)))
                .collect(),
        }
    }
}

/// Converts `dp / dc` Jacobian from `local_map` into local camera px per projector px.
fn scale_from_jacobian(j: [[f64; 2]; 2]) -> Option<f64> {
    let det = (j[0][0] * j[1][1] - j[0][1] * j[1][0]).abs();
    if !(det.is_finite() && det > 1e-6) {
        return None;
    }
    Some(1.0 / det.sqrt())
}

/// True when any surface lit in this frame (`inverse = false` for A, `true` for B) shows a
/// clipped white interior in `photo`.
fn clipped_lit_face(wall: &Wall, pair_idx: usize, inverse: bool, photo: &Rgba) -> bool {
    let to_cam = |p: Vec2| wall.scan.map.sample(p);
    wall.areas.iter().enumerate().any(|(idx, area)| {
        if wall.plan.is_lit_in(idx, pair_idx) == inverse {
            return false;
        }
        let cam_poly: Vec<Vec2> = area.poly.iter().filter_map(|&p| to_cam(p)).collect();
        inset::has_clipped_face(photo, &cam_poly, outline::BLOWN)
    })
}

type CollectedTargets = (Vec<Target>, Vec<usize>, Vec<Wall>, Vec<Surface>);

fn collect_targets(
    e: &crate::editor::Editor,
    wanted: Vec<&lumap_core::project::Surface>,
) -> Result<CollectedTargets, String> {
    let mut targets = Vec::new();
    let mut on = Vec::new();
    let mut walls: Vec<Wall> = Vec::new();
    let mut skipped = Vec::new();
    for s in wanted {
        let projector = s.output.as_str();
        let Some(output) = e.project.output(projector) else {
            skipped.push(Surface::skipped(
                &s.id,
                projector,
                "its projector is gone".into(),
            ));
            continue;
        };
        if !e.open_outputs.iter().any(|o| o == projector) {
            let why = format!("projector {projector}'s window is not open");
            skipped.push(Surface::skipped(&s.id, projector, why));
            continue;
        }
        let Some(scan) = e.scans.get(projector) else {
            let why = format!("projector {projector} has no room scan: scan the room first");
            skipped.push(Surface::skipped(&s.id, projector, why));
            continue;
        };
        let size = (output.width, output.height);
        let Some(outline) = align::outline_of(s, size) else {
            let why = "its warp cannot be drawn".to_string();
            skipped.push(Surface::skipped(&s.id, projector, why));
            continue;
        };
        let wall = if let Some(w) = walls.iter().position(|w| w.id == projector) {
            w
        } else {
            walls.push(Wall {
                id: projector.to_string(),
                size,
                scan,
                targets: Vec::new(),
                areas: Vec::new(),
                plan: CodePlan {
                    pair_count: 0,
                    assignments: Vec::new(),
                    neighbour_edges: Vec::new(),
                },
                pair_levels: Vec::new(),
                retried: Vec::new(),
                captured: Vec::new(),
                photo: None,
            });
            walls.len() - 1
        };
        on.push(wall);
        targets.push(Target {
            id: s.id.clone(),
            z: s.z,
            outline,
            checks: Vec::new(),
            shifts: Vec::new(),
        });
    }
    if targets.is_empty() {
        let why: Vec<String> = skipped
            .iter()
            .map(|s| format!("{}: {}", s.id, s.skipped.clone().unwrap_or_default()))
            .collect();
        return Err(format!("Nothing could be checked ({}).", why.join("; ")));
    }
    Ok((targets, on, walls, skipped))
}

fn plan_wall(wall: &mut Wall, wall_idx: usize, targets: &[Target], on: &[usize], lit_level: u8) {
    let mut mine: Vec<usize> = (0..targets.len()).filter(|t| on[*t] == wall_idx).collect();
    mine.sort_by(|&a, &b| {
        targets[a]
            .z
            .cmp(&targets[b].z)
            .then_with(|| targets[a].id.cmp(&targets[b].id))
    });
    wall.areas = mine
        .iter()
        .map(|&t| AreaBounds {
            id: targets[t].id.clone(),
            z: targets[t].z,
            poly: targets[t].outline.ring(),
        })
        .collect();
    wall.targets = mine;
    wall.plan = code::plan_codes(&wall.areas, code::NEIGHBOUR_GAP_PX);
    wall.pair_levels = vec![lit_level; wall.plan.pair_count];
    wall.retried = vec![false; wall.plan.pair_count];
    wall.captured = vec![(None, None); wall.plan.pair_count];
}
