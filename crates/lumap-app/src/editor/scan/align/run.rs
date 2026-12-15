//! An alignment check under way: per projector, one photo of the wall under plain grey, then one
//! of each set of outlines drawn on it as thin lines. Outlines that share an edge go in
//! different sets ([`outline::apart`]): two lines side by side read as one.

use super::{Report, Surface};
use crate::editor::lab::photo::Taker;
use crate::editor::scan::ScanData;
use crate::editor::LumapApp;
use lumap_core::geom::Vec2;
use lumap_vision::align::{self, Outline, Photos, Settings};
use lumap_vision::{outline, Rgba};
use std::sync::Arc;
use std::time::Instant;

/// The grey the wall is held at.
const GROUND: u8 = 40;
/// How wide the lines are drawn, in projector pixels.
const WIDTH: f64 = 3.0;
/// The camera pixels round a point the scan's local slope is fitted over.
const SLOPE_RADIUS: f64 = 14.0;

/// A surface being checked.
struct Target {
    id: String,
    outline: Outline,
    checks: Vec<align::Check>,
    shifts: Vec<align::Shift>,
}

/// A projector whose surfaces are being checked.
struct Wall {
    id: String,
    size: (u32, u32),
    scan: Arc<ScanData>,
    /// Indices into the targets, in sets that share no edge.
    sets: Vec<Vec<usize>>,
    photo: Option<Arc<Rgba>>,
}

/// An alignment check under way.
pub struct Run {
    targets: Vec<Target>,
    /// Which wall each target is on.
    on: Vec<usize>,
    walls: Vec<Wall>,
    skipped: Vec<Surface>,
    settings: Settings,
    /// The wall being photographed, and its set of lines.
    at: usize,
    set: usize,
    plain: Option<Rgba>,
    taker: Taker,
    /// When it started.
    since: Option<Instant>,
}

impl Run {
    /// Checks the check can run and makes it: every surface asked about that can be checked,
    /// and why each of the rest cannot. An error when none can, or the wall is not free.
    #[allow(clippy::too_many_lines)]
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
                    sets: Vec::new(),
                    photo: None,
                });
                walls.len() - 1
            };
            on.push(wall);
            targets.push(Target {
                id: s.id.clone(),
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
        for (w, wall) in walls.iter_mut().enumerate() {
            let mine: Vec<usize> = (0..targets.len()).filter(|t| on[*t] == w).collect();
            let rings: Vec<Vec<Vec2>> = mine.iter().map(|t| targets[*t].outline.ring()).collect();
            wall.sets = outline::apart(&rings, outline::APART)
                .into_iter()
                .map(|set| set.into_iter().map(|i| mine[i]).collect())
                .collect();
        }
        Ok((
            Self {
                targets,
                on,
                walls,
                skipped: Vec::new(),
                settings,
                at: 0,
                set: 0,
                plain: None,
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

    /// What it is doing, for the sheet.
    pub fn progress(&self) -> String {
        let Some(wall) = self.walls.get(self.at) else {
            return "Measuring.".into();
        };
        if self.plain.is_none() {
            format!("Photographing {} under plain grey.", wall.id)
        } else {
            format!(
                "Photographing {}'s outlines ({} of {}).",
                wall.id,
                self.set + 1,
                wall.sets.len()
            )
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
        let (size, with_lines) = (wall.size, self.plain.is_some());
        let rings: Vec<Vec<Vec2>> = wall.sets[self.set]
            .iter()
            .map(|t| self.targets[*t].outline.ring())
            .collect();
        let projector = wall.id.clone();
        let Some(photo) = self.taker.take(app, now, &projector, || {
            let lines: Vec<&[Vec2]> = rings.iter().map(Vec::as_slice).collect();
            let line = if with_lines { 255 } else { GROUND };
            outline::draw_lines(size, &lines, WIDTH, GROUND, line)
        })?
        else {
            return Ok(None);
        };
        let Some(plain) = &self.plain else {
            self.plain = Some(photo);
            return Ok(None);
        };
        let line = outline::line_alone(&photo, plain);
        let scan = Arc::clone(&wall.scan);
        let photos = Photos {
            plain,
            line: &line,
            lens: scan.lens(),
        };
        let to_cam = |p: Vec2| scan.map.sample(p);
        let slope = |c: Vec2| outline::local_map(&scan.corr, c, SLOPE_RADIUS).map(|(_, j)| j);
        for t in self.walls[self.at].sets[self.set].clone() {
            let target = &mut self.targets[t];
            target.checks = align::measure(
                &target.outline.sides,
                size,
                &photos,
                &to_cam,
                &self.settings,
            );
            target.shifts = align::shifts(&target.checks, &slope);
        }
        self.set += 1;
        self.taker = Taker::default();
        if self.set < self.walls[self.at].sets.len() {
            return Ok(None);
        }
        self.walls[self.at].photo = self.plain.take().map(Arc::new);
        self.set = 0;
        self.at += 1;
        if self.at < self.walls.len() {
            return Ok(None);
        }
        Ok(Some(self.report()))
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
