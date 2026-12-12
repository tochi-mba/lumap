//! `POST /lab/projector_check`: whether a projector still lights what its scan saw it light.
//!
//! Two photos, the projector white then black, give its footprint now
//! ([`lumap_vision::framing::check`]); the scan's own white and black photos give the one it
//! was mapped with. The camera's shift is found from the black photos, where only the room
//! shows, and taken out, so what is left is the projector's own move.

use super::photo::Taker;
use crate::editor::moved::REACH;
use crate::editor::scan::ScanData;
use crate::editor::state::PlacedReport;
use crate::editor::LumapApp;
use lumap_vision::{framing, placed, shift, Gray};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// A projector check under way.
pub struct Run {
    projector: String,
    scan: Arc<ScanData>,
    taker: Taker,
    white: Option<Gray>,
}

impl Run {
    /// Checks the projector can be checked.
    pub fn start(app: &LumapApp, projector: &str) -> Result<Self, String> {
        // Live with no show running (a room idling in its ambient scene) is fine: the
        // picture replaces the scene, which comes back afterwards.
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to check a projector."
                    .into(),
            );
        }
        if app.scan_running() {
            return Err("A scan is running.".into());
        }
        if app.editor.project.output(projector).is_none() {
            return Err(format!("No projector {projector}."));
        }
        if !app.editor.open_outputs.iter().any(|o| o == projector) {
            return Err(format!("Projector {projector}'s window is not open."));
        }
        let scan = app
            .editor
            .scans
            .get(projector)
            .ok_or_else(|| format!("{projector} has no scan to check against."))?;
        Ok(Self {
            projector: projector.to_string(),
            scan,
            taker: Taker::default(),
            white: None,
        })
    }

    /// Scanned projector id this check targets.
    #[must_use]
    pub fn projector(&self) -> &str {
        &self.projector
    }

    /// Live progress snapshot for the floating progress card.
    #[must_use]
    pub fn progress(&self) -> super::progress::TaskProgress {
        let step = if self.white.is_none() {
            "1 of 2 (white)"
        } else {
            "2 of 2 (black)"
        };
        super::progress::TaskProgress {
            title: format!("Lab: checking {}'s position", self.projector),
            step_label: format!("photo {step}"),
            eta_seconds: Some(if self.white.is_none() { 2 } else { 1 }),
        }
    }

    /// Moves the check on. `None` while it runs; the answer, or why it stopped, when it ends.
    /// The projector is given back either way.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Value, String>> {
        self.tick_with(app, now).map(|res| res.map(|(_, v)| v))
    }

    /// Same check returning the typed [`PlacedReport`] for the go-live preflight UI.
    pub fn tick_report(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<PlacedReport, String>> {
        self.tick_with(app, now).map(|res| res.map(|(r, _)| r))
    }

    fn tick_with(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<(PlacedReport, Value), String>> {
        let ended = self.step(app, now).transpose()?;
        app.editor.scan_pattern = None;
        Some(ended)
    }

    fn step(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Result<Option<(PlacedReport, Value)>, String> {
        let output = app
            .editor
            .project
            .output(&self.projector)
            .ok_or("The projector went away during the check.")?;
        let (w, h) = (output.width, output.height);
        let level = if self.white.is_none() { 255 } else { 0 };
        let Some(photo) = self.taker.take(app, now, &self.projector, || {
            Gray::from_fn(w, h, |_, _| level)
        })?
        else {
            return Ok(None);
        };
        let photo = Gray::from_rgba(&photo);
        let Some(white) = self.white.take() else {
            self.white = Some(photo);
            return Ok(None);
        };
        verdict(
            &self.projector,
            (&self.scan.white, &self.scan.black),
            &white,
            &photo,
        )
        .map(Some)
    }
}

/// Computes both the typed [`PlacedReport`] and lab JSON from scan and live white/black photos.
pub(crate) fn verdict(
    projector: &str,
    scan: (&Gray, &Gray),
    white: &Gray,
    black: &Gray,
) -> Result<(PlacedReport, Value), String> {
    let (scan_white, scan_black) = scan;
    if white.width != scan_white.width || white.height != scan_white.height {
        return Err(format!(
            "The camera's picture is {}x{} now and was {}x{} at the scan: choose the camera \
             the scan used, at the same size.",
            white.width, white.height, scan_white.width, scan_white.height
        ));
    }
    let now = framing::check(white, black);
    let then = framing::check(scan_white, scan_black);
    let camera = shift::estimate(scan_black, black, REACH)
        .filter(shift::Shift::sure)
        .map_or((0.0, 0.0), |s| (s.dx, s.dy));
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let camera_json = json!({ "dx": round(camera.0), "dy": round(camera.1) });
    let (then_lift, now_lift) = (
        placed::lift(scan_white, scan_black),
        placed::lift(white, black),
    );
    let views = (
        placed::View {
            footprint: &then.footprint,
            lift: &then_lift,
        },
        placed::View {
            footprint: &now.footprint,
            lift: &now_lift,
        },
    );
    let Some(p) = placed::compare(&views.0, &views.1, camera) else {
        let say = format!(
            "The camera sees no light from {projector} now. Is it on, and its window on \
             the projector?"
        );
        return Ok((
            PlacedReport {
                projector: projector.to_string(),
                moved: None,
                say: say.clone(),
            },
            json!({
                "projector": projector,
                "moved": Value::Null,
                "camera": camera_json,
                "say": say,
            }),
        ));
    };
    let pct = |v: f64| (v * 100.0).round();
    let say = match p.moved {
        Some(true) if p.seen < placed::SEEN_LEAST => format!(
            "{projector} has moved since its scan: where its light can be seen in this light ({:.0}% of it), it lands {:.0} px across and {:.0} px down from where it did. Put it back or scan again.",
            pct(p.seen),
            p.dx,
            p.dy
        ),
        Some(true) => format!(
            "{projector} has moved since its scan: its light lands {:.0} px across and {:.0} \
             px down from where it did, {:.0}% the size, {:.0}% in the same place. Put it back \
             or scan again.",
            p.dx,
            p.dy,
            pct(p.size),
            pct(p.overlap)
        ),
        Some(false) if p.seen < placed::SEEN_LEAST => format!(
            "{projector} is where it was scanned, as far as can be seen: the room's light hides {:.0}% of its picture from the camera.",
            100.0 - pct(p.seen)
        ),
        Some(false) => format!("{projector} is where it was scanned."),
        None => format!(
            "Cannot tell whether {projector} has moved in this light: the camera sees only {:.0}% of its picture. Try again with the curtains closed or after dark.",
            pct(p.seen)
        ),
    };
    let report = PlacedReport {
        projector: projector.to_string(),
        moved: p.moved,
        say: say.clone(),
    };
    let value = json!({
        "projector": projector,
        "moved": p.moved,
        "overlap": (p.overlap * 1000.0).round() / 1000.0,
        "seen": (p.seen * 1000.0).round() / 1000.0,
        "inside": (p.inside * 1000.0).round() / 1000.0,
        "dx": round(p.dx),
        "dy": round(p.dy),
        "size": (p.size * 1000.0).round() / 1000.0,
        "camera": camera_json,
        "say": say,
    });
    Ok((report, value))
}

/// Convenience wrapper returning only the JSON payload.
#[allow(dead_code)]
fn answer(
    projector: &str,
    scan: (&Gray, &Gray),
    white: &Gray,
    black: &Gray,
) -> Result<Value, String> {
    verdict(projector, scan, white, black).map(|(_, v)| v)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A room with a few edges to find the camera by, lit by the projector over `lit`.
    fn photo(lit: Option<[u32; 4]>, nudge: (u32, u32)) -> Gray {
        Gray::from_fn(200, 120, |x, y| {
            let (rx, ry) = (x.wrapping_sub(nudge.0), y.wrapping_sub(nudge.1));
            // Blocks of uneven brightness, so the room matches itself at one shift only.
            let block = (rx / 9).wrapping_mul(2_654_435_761) ^ (ry / 7).wrapping_mul(40_503);
            let room = 20 + (block.wrapping_mul(2_246_822_519) >> 27) as u8 * 2;
            let on = lit.is_some_and(|r| x >= r[0] && x < r[2] && y >= r[1] && y < r[3]);
            if on {
                room + 150
            } else {
                room
            }
        })
    }

    #[test]
    fn a_projector_is_checked_against_its_scan() {
        let (w0, b0) = (photo(Some([40, 20, 160, 100]), (0, 0)), photo(None, (0, 0)));
        let s = (&w0, &b0);
        let still = answer("wall", s, &w0, &b0).unwrap();
        assert_eq!(still["moved"], false, "{still}");
        // The camera nudged, the projector not: still where it was scanned.
        let white = photo(Some([45, 23, 165, 103]), (5, 3));
        let black = photo(None, (5, 3));
        let nudged = answer("wall", s, &white, &black).unwrap();
        assert_eq!(nudged["moved"], false, "{nudged}");
        assert_eq!(nudged["camera"]["dx"], 5.0, "{nudged}");
        // The projector knocked 10 px left.
        let white = photo(Some([30, 20, 150, 100]), (0, 0));
        let knocked = answer("wall", s, &white, &b0).unwrap();
        assert_eq!(knocked["moved"], true, "{knocked}");
        assert!(knocked["say"].as_str().unwrap().contains("has moved"));
        // By day only a dark door in the picture shows its light: never a move. Where the
        // door's edges are too faint in the scan to match, it cannot be told, and says so.
        let door = photo(Some([70, 30, 110, 95]), (0, 0));
        let day = Gray::from_fn(200, 120, |x, y| {
            let in_pic = (40..160).contains(&x) && (20..100).contains(&y);
            door.get(x, y).max(b0.get(x, y) + u8::from(in_pic) * 3)
        });
        let daylit = answer("wall", s, &day, &b0).unwrap();
        assert_ne!(daylit["moved"], true, "{daylit}");
        assert!(daylit["seen"].as_f64().unwrap() < 0.5, "{daylit}");
        assert!(
            daylit["say"].as_str().unwrap().contains("light"),
            "{daylit}"
        );
        // No light at all, or another camera size.
        let dark = answer("wall", s, &b0, &b0).unwrap();
        assert_eq!(dark["moved"], Value::Null);
        assert!(answer("wall", s, &Gray::new(8, 8), &Gray::new(8, 8)).is_err());
    }
}
