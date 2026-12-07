//! The closed loop for an outline of any shape: `POST /lab/outline_check`.
//!
//! The wall is photographed under plain grey, then with the outline drawn on it as a thin
//! bright line. The object's real edge is found in the grey photo, the line in the difference
//! of the two, and how far the line is from the edge is measured all the way round. The
//! answer carries the outline put right, so drawing it again lands on the edge.

use super::photo::Taker;
use crate::editor::LumapApp;
use lumap_core::geom::Vec2;
use lumap_vision::outline::{self, Step};
use lumap_vision::Rgba;
use serde_json::{json, Value};
use std::time::Instant;

/// The grey the wall is held at.
const GROUND: u8 = 40;
/// How wide the line is drawn, in projector pixels.
const WIDTH: f64 = 3.0;
/// How far from the edge the line is looked for, in camera pixels.
const REACH: f64 = 10.0;
/// The line counts as seen where it adds this many grey levels.
const LEAST: f64 = 12.0;
/// The share of the outline that must find an edge for the edge to be believed.
const EDGE_SHARE: f64 = 0.5;

/// A check under way.
pub struct Run {
    projector: String,
    size: (u32, u32),
    drawn: Vec<Vec2>,
    step: Step,
    reach: f64,
    plain: Option<Rgba>,
    taker: Taker,
}

impl Run {
    /// Checks the check can run and makes it. `points` are projector pixels.
    pub fn start(
        app: &LumapApp,
        projector: &str,
        points: &[[f64; 2]],
        step: &str,
        reach: Option<f64>,
    ) -> Result<Self, String> {
        if app.editor.show_mode {
            return Err("Leave show mode to check an outline.".into());
        }
        if app.scan.is_some() {
            return Err("A scan is running.".into());
        }
        let output = app
            .editor
            .project
            .output(projector)
            .ok_or_else(|| format!("No projector {projector}."))?;
        if !app.editor.open_outputs.iter().any(|o| o == projector) {
            return Err(format!("Projector {projector}'s window is not open."));
        }
        if app.editor.scans.get(projector).is_none() {
            return Err(format!(
                "{projector} has no room scan to find the outline in the camera's picture \
                 with. Scan the room first."
            ));
        }
        if points.len() < 3 || points.iter().flatten().any(|v| !v.is_finite()) {
            return Err("An outline is three points at least, in projector pixels.".into());
        }
        let step = match step {
            "darker" => Step::Darker,
            "brighter" => Step::Brighter,
            _ => Step::Either,
        };
        Ok(Self {
            projector: projector.to_string(),
            size: (output.width, output.height),
            drawn: points.iter().map(|[x, y]| Vec2::new(*x, *y)).collect(),
            step,
            reach: reach.unwrap_or(9.0),
            plain: None,
            taker: Taker::default(),
        })
    }

    /// Moves the check on. `None` while it runs; its result, or why it stopped, when it ends.
    /// The projector is given back either way.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Value, String>> {
        let ended = self.step(app, now).transpose()?;
        app.editor.scan_pattern = None;
        Some(ended)
    }

    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Value>, String> {
        let (size, drawn) = (self.size, &self.drawn);
        let with_line = self.plain.is_some();
        let Some(photo) = self.taker.take(app, now, &self.projector, || {
            let line = if with_line { 255 } else { GROUND };
            outline::draw_line(size, drawn, WIDTH, GROUND, line)
        })?
        else {
            return Ok(None);
        };
        let Some(plain) = &self.plain else {
            self.plain = Some(photo);
            return Ok(None);
        };
        let room = app
            .editor
            .scans
            .get(&self.projector)
            .ok_or("The room scan went away while the check ran.")?;
        // Where the room scan says the camera sees the outline: a first guess at the edge.
        let guess: Vec<Vec2> = self
            .drawn
            .iter()
            .filter_map(|p| room.map.sample(*p))
            .collect();
        if guess.len() < 3 {
            return Err("The camera does not see where that outline is.".into());
        }
        let snapped = outline::snap_outline(plain, &guess, self.reach, self.step);
        let found = snapped.found as f64 / snapped.points.len().max(1) as f64;
        let edge = if found >= EDGE_SHARE {
            snapped.points
        } else {
            guess
        };
        let line = outline::line_alone(&photo, plain);
        let (measured, blown) =
            outline::line_offsets(&line, &edge, REACH, LEAST).without_blown(plain);
        let corrected = outline::corrected(&self.drawn, &measured, &room.corr);
        let pairs = |points: &[Vec2]| -> Vec<[f64; 2]> {
            points
                .iter()
                .map(|p| [(p.x * 10.0).round() / 10.0, (p.y * 10.0).round() / 10.0])
                .collect()
        };
        Ok(Some(json!({
            "ok": true,
            "edge_found": found,
            "edge_moved": snapped.moved,
            "seen": measured.seen,
            "median": measured.median,
            "worst": measured.worst,
            // The share of the outline where the object is over-exposed (no number is given
            // there: a line on white blooms), and the share that is the projector's own
            // frame and not an edge of the object.
            "over_exposed": blown,
            "on_frame": outline::on_frame(&self.drawn, self.size, 2.0),
            "edge": pairs(&edge),
            "corrected": pairs(&corrected),
        })))
    }
}
