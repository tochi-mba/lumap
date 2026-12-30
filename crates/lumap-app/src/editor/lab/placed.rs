//! `POST /lab/projector_check`: whether a projector still lights what its scan saw it light.
//!
//! Two photos, the projector white then black, give its footprint now
//! ([`lumap_vision::framing::check`]); the scan's own white and black photos give the one it
//! was mapped with. The camera's shift is found from the black photos, where only the room
//! shows, and taken out, so what is left is the projector's own move, or somebody in its light
//! ([`lumap_vision::sides`] tells them apart).
//!
//! The white is bright: it is refused while the wall is blacked out, and the wall is given back
//! at once when a blackout or a show comes in the middle of a check.

use super::photo::Taker;
use crate::editor::moved::REACH;
use crate::editor::scan::ScanData;
use crate::editor::state::PlacedReport;
use crate::editor::LumapApp;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::placed::{self, Placed};
use lumap_vision::sides::Answer;
use lumap_vision::{framing, Gray};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Instant;

/// What a finished check found.
pub struct Found {
    /// The answer for the go-live check, in words.
    pub report: PlacedReport,
    /// The lab's answer.
    pub value: Value,
    /// The comparison itself; `None` when the camera saw no light from the projector.
    pub placed: Option<Placed>,
    /// The camera's own shift was found, and taken out. Without it a moved camera cannot be
    /// told from a moved projector.
    pub camera_known: bool,
}

/// Why a check may not put its white on the wall now.
fn refused(app: &LumapApp) -> Option<&'static str> {
    if !app.editor.wall_can_be_borrowed() {
        Some("A show is running: wait for it to end, or leave show mode, to check a projector.")
    } else if app.editor.project.blackout {
        Some("The wall is blacked out: end the blackout to check a projector.")
    } else {
        None
    }
}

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
        if let Some(why) = refused(app) {
            return Err(why.into());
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
        self.tick_found(app, now).map(|res| res.map(|f| f.value))
    }

    /// Same check returning the typed [`PlacedReport`] for the go-live preflight UI.
    pub fn tick_report(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<PlacedReport, String>> {
        self.tick_found(app, now).map(|res| res.map(|f| f.report))
    }

    /// Same check returning everything it found, for Projector Follow.
    pub fn tick_found(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<Found, String>> {
        let ended = self.step(app, now).transpose()?;
        app.editor.scan_pattern = None;
        Some(ended)
    }

    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Found>, String> {
        if let Some(why) = refused(app) {
            return Err(why.into());
        }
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
            (&self.scan.white, &self.scan.black, &self.scan.corr),
            &white,
            &photo,
        )
        .map(Some)
    }
}

/// How far the light landed from where it did, in words: "12 px to the right and 3 px up".
fn way(dx: f64, dy: f64) -> String {
    let part = |v: f64, plus: &str, minus: &str| {
        (v.abs().round() >= 1.0)
            .then(|| format!("{:.0} px {}", v.abs(), if v > 0.0 { plus } else { minus }))
    };
    match (
        part(dx, "to the right", "to the left"),
        part(dy, "down", "up"),
    ) {
        (Some(x), Some(y)) => format!("{x} and {y}"),
        (Some(one), None) | (None, Some(one)) => one,
        (None, None) => "less than a pixel away".into(),
    }
}

/// What the comparison says, in a sentence with what to do about it.
fn sentence(projector: &str, p: &Placed, camera_known: bool) -> String {
    let pct = |v: f64| (v * 100.0).round();
    let by_day = p.answer == Answer::CannotTell && p.faded >= placed::MOSTLY_FADED;
    match (p.moved, p.answer) {
        (Some(true), Answer::Moved { dx, dy }) if camera_known => format!(
            "{projector} has moved since its scan: its light lands {} of where it did. Put it \
             back or scan again.",
            way(dx, dy)
        ),
        (Some(true), Answer::Moved { dx, dy }) => format!(
            "The light of {projector} lands {} of where it did at its scan: the projector or \
             the camera has moved. Put it back or scan again.",
            way(dx, dy)
        ),
        (Some(true), Answer::Reshaped) => format!(
            "The picture of {projector} has another size or shape than at its scan: it was \
             zoomed or tilted. Put it back or scan again."
        ),
        (Some(true), _) if by_day && p.inside >= placed::INSIDE_LEAST => format!(
            "{projector} has moved since its scan: the {:.0}% of its picture that can be seen \
             in this light has shifted. Put it back or scan again.",
            pct(p.seen)
        ),
        (Some(true), _) => format!(
            "{projector} has moved since its scan: its light lands where the scan saw none. Put \
             it back or scan again."
        ),
        (Some(false), _) if by_day => format!(
            "{projector} is where it was scanned, as far as can be seen: the room's light hides \
             {:.0}% of its picture from the camera.",
            100.0 - pct(p.seen)
        ),
        (Some(false), _) => format!("{projector} is where it was scanned."),
        (None, Answer::InTheWay) => format!(
            "Something stands in the light of the projector {projector}, so lumap cannot tell whether it has \
             moved. Step out of the light and check again."
        ),
        (None, _) if by_day => format!(
            "Cannot tell whether {projector} has moved in this light: the camera sees only \
             {:.0}% of its picture. Try again with the curtains closed or after dark.",
            pct(p.seen)
        ),
        (None, _) => format!(
            "Cannot tell whether {projector} has moved: its light runs off the camera's \
             picture. Turn the camera so that the whole of it shows."
        ),
    }
}

/// The lab's word for an answer.
fn word(a: Answer) -> &'static str {
    match a {
        Answer::Still => "still",
        Answer::Moved { .. } => "moved",
        Answer::Reshaped => "reshaped",
        Answer::InTheWay => "in_the_way",
        Answer::CannotTell => "cannot_tell",
    }
}

/// What the live white and black photos say about `projector`, against its scan's own photos
/// and map.
fn camera_report(
    projector: &str,
    scan_black: &Gray,
    black: &Gray,
    camera: (f64, f64),
    camera_known: bool,
) -> Value {
    let ecc = lumap_vision::shift::ecc_homography(
        scan_black,
        black,
        &lumap_vision::shift::EccSettings {
            reach: REACH,
            ..lumap_vision::shift::EccSettings::default()
        },
    );
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let round3 = |v: f64| (v * 1000.0).round() / 1000.0;
    let ecc_shift = ecc.map(|r| round(r.max_corner_shift));
    let ecc_score = ecc.map(|r| round3(r.score));
    log::info!(
        "projector_check: {projector}: camera shift ({:.1}, {:.1}) px (sure={camera_known}), \
         ecc_shift_px={ecc_shift:?}, ecc_score={ecc_score:?}",
        camera.0,
        camera.1,
    );
    json!({
        "dx": round(camera.0),
        "dy": round(camera.1),
        "sure": camera_known,
        "ecc_shift_px": ecc_shift,
        "ecc_score": ecc_score,
    })
}

pub(crate) fn verdict(
    projector: &str,
    scan: (&Gray, &Gray, &Correspondence),
    white: &Gray,
    black: &Gray,
) -> Result<Found, String> {
    let (scan_white, scan_black, map) = scan;
    if white.width != scan_white.width || white.height != scan_white.height {
        return Err(format!(
            "The camera's picture is {}x{} now and was {}x{} at the scan: choose the camera \
             the scan used, at the same size.",
            white.width, white.height, scan_white.width, scan_white.height
        ));
    }
    let now = framing::check(white, black);
    let then = framing::check(scan_white, scan_black);
    let photos = |white, black, bounds| placed::Photos {
        white,
        black,
        bounds,
    };
    let shift = placed::camera_shift(
        &photos(scan_white, scan_black, then.bounds),
        &photos(white, black, now.bounds),
        REACH,
    );
    let camera_known = shift.is_some();
    let camera = shift.unwrap_or_default();
    let round = |v: f64| (v * 10.0).round() / 10.0;
    let camera_json = camera_report(projector, scan_black, black, camera, camera_known);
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
    let Some(p) = placed::compare(&views.0, &views.1, map, camera) else {
        let say = format!(
            "The camera sees no light from {projector} now. Is it on, and its window on \
             the projector?"
        );
        return Ok(Found {
            report: PlacedReport {
                projector: projector.to_string(),
                moved: None,
                say: say.clone(),
            },
            value: json!({
                "projector": projector,
                "moved": Value::Null,
                "camera": camera_json,
                "say": say,
            }),
            placed: None,
            camera_known,
        });
    };
    let say = sentence(projector, &p, camera_known);
    let slide = match p.answer {
        Answer::Moved { dx, dy } => json!({ "dx": round(dx), "dy": round(dy) }),
        _ => Value::Null,
    };
    let value = json!({
        "projector": projector,
        "moved": p.moved,
        "answer": word(p.answer),
        "slide": slide,
        "overlap": (p.overlap * 1000.0).round() / 1000.0,
        "seen": (p.seen * 1000.0).round() / 1000.0,
        "inside": (p.inside * 1000.0).round() / 1000.0,
        "dx": round(p.dx),
        "dy": round(p.dy),
        "size": (p.size * 1000.0).round() / 1000.0,
        "camera": camera_json,
        "say": say,
    });
    Ok(Found {
        report: PlacedReport {
            projector: projector.to_string(),
            moved: p.moved,
            say,
        },
        value,
        placed: Some(p),
        camera_known,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The map of a 1920 by 1080 projector over camera pixels 40 to 160 across and 20 to 100
    /// down.
    fn map() -> Correspondence {
        let mut proj = vec![[f32::NAN; 2]; 200 * 120];
        for y in 20..100u32 {
            for x in 40..160u32 {
                proj[(y * 200 + x) as usize] = [(x - 40) as f32 * 16.0, (y - 20) as f32 * 13.5];
            }
        }
        Correspondence {
            cam_w: 200,
            cam_h: 120,
            proj_w: 1920,
            proj_h: 1080,
            proj,
            confidence: vec![255; 200 * 120],
            band: Vec::new(),
        }
    }

    fn answer(
        projector: &str,
        scan: (&Gray, &Gray),
        white: &Gray,
        black: &Gray,
    ) -> Result<Value, String> {
        verdict(projector, (scan.0, scan.1, &map()), white, black).map(|f| f.value)
    }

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
        assert!(nudged["camera"]["ecc_score"].as_f64().is_some(), "{nudged}");
        assert!(
            nudged["camera"]["ecc_shift_px"].as_f64().is_some(),
            "{nudged}"
        );
        // The projector knocked 10 px left.
        let white = photo(Some([30, 20, 150, 100]), (0, 0));
        let knocked = answer("wall", s, &white, &b0).unwrap();
        assert_eq!(knocked["moved"], true, "{knocked}");
        let say = knocked["say"].as_str().unwrap();
        assert!(
            say.contains("has moved") && say.contains("160 px to the left"),
            "{say}"
        );
        assert_eq!(knocked["answer"], "moved");
        assert_eq!(knocked["slide"]["dx"], -160.0, "{knocked}");
        // Somebody sits at the left edge of its light: not a move, and it says what to do.
        let sitting = Gray::from_fn(200, 120, |x, y| {
            if x < 62 && y >= 45 {
                b0.get(x, y)
            } else {
                w0.get(x, y)
            }
        });
        let person = answer("wall", s, &sitting, &b0).unwrap();
        assert_eq!(person["moved"], Value::Null, "{person}");
        assert_eq!(person["answer"], "in_the_way", "{person}");
        assert!(
            person["say"]
                .as_str()
                .unwrap()
                .contains("Step out of the light"),
            "{person}"
        );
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
