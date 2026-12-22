//! Running a close-up scan from the lab: `POST /lab/closeup`.
//!
//! The patterns and the reading are `lumap_vision::closeup`; this shows each picture on the
//! projector, takes a steady photo of it (the same care a lab photo takes: no signs, no
//! frames while the exposure moves, the median of three), and at the end puts the readings
//! into the projector's room scan and saves it.

use super::photo::Taker;
use crate::editor::LumapApp;
use lumap_core::camview::CameraView;
use lumap_vision::closeup::{self, Closeup};
use lumap_vision::Gray;
use serde_json::{json, Value};
use std::time::Instant;

/// Camera pixels looked at around where the room scan saw the box.
const MARGIN: u32 = 12;
/// A slow close-up's photos: the median of this many frames...
const SLOW_FRAMES: usize = 7;
/// ...taken this long after each picture goes up.
const SLOW_SETTLE: std::time::Duration = std::time::Duration::from_millis(1800);

/// A close-up scan under way.
pub struct Run {
    projector: String,
    scan: Closeup,
    /// The caller gave the stripe levels.
    fixed: bool,
    at: usize,
    photos: Vec<Gray>,
    region: [u32; 4],
    /// How the camera's picture is set upright in the photos.
    view: CameraView,
    taker: Taker,
    /// Read slowly, for an area daylight washes out.
    slow: bool,
    /// Its answer, once the readings are in: given when the scan can be used again.
    done: Option<Value>,
}

impl Run {
    /// Checks the scan can run and makes it.
    pub fn start(
        app: &LumapApp,
        projector: &str,
        area: [u32; 4],
        levels: Option<(u8, u8)>,
        finest: Option<u32>,
        slow: bool,
    ) -> Result<Self, String> {
        // Live with no show running (a room idling in its ambient scene) is fine: the
        // picture replaces the scene, which comes back afterwards.
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to scan.".into(),
            );
        }
        if app.scan_running() {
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
                "{projector} has no room scan to read the close-up into. Scan the room first."
            ));
        }
        let mut scan = Closeup::new((output.width, output.height), area).ok_or(
            "The box is outside the projector's picture, or under 8 pixels a side.".to_string(),
        )?;
        if let Some(finest) = finest {
            scan.finest = finest;
        }
        // Daylight swamps the stripes on pale paint: the brightest the projector has, and a
        // lower floor that the median of many frames can afford.
        let levels = levels.or(slow.then_some((255, 0)));
        if let Some((level, low)) = levels {
            (scan.level, scan.low) = (level, low);
        }
        if slow {
            scan.min_diff = closeup::SLOW_MIN_DIFF;
        }
        Ok(Self {
            projector: projector.to_string(),
            scan,
            fixed: levels.is_some(),
            at: 0,
            photos: Vec::new(),
            region: [0; 4],
            view: app.editor.project.camera.view,
            taker: if slow {
                Taker::patient(SLOW_FRAMES, SLOW_SETTLE)
            } else {
                Taker::default()
            },
            slow,
            done: None,
        })
    }

    /// Live progress snapshot for the floating progress card.
    #[must_use]
    pub fn progress(&self) -> super::progress::TaskProgress {
        let total = self.scan.shots().len().max(1);
        let current = (self.at + 1).min(total);
        let left = total.saturating_sub(self.at) as u32;
        super::progress::TaskProgress {
            title: format!("Lab: looking closer on {}", self.projector),
            step_label: format!("photo {current} of {total}"),
            eta_seconds: Some(left * if self.slow { 3 } else { 1 }),
        }
    }

    /// Moves the scan on. `None` while it runs; its result, or why it stopped, when it ends.
    /// The projector is given back either way.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Value, String>> {
        let ended = self.step(app, now).transpose()?;
        app.editor.scan_pattern = None;
        Some(ended)
    }

    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Value>, String> {
        if self.done.is_some() {
            // The scan is turned as the camera's picture is set upright: a moment.
            let turning = app.editor.scans.loading(&self.projector);
            return Ok(if turning { None } else { self.done.take() });
        }
        if app.editor.project.camera.view != self.view {
            return Err(crate::editor::scan::closer::TURNED.into());
        }
        let shots = self.scan.shots();
        let (scan, shot) = (&self.scan, shots[self.at]);
        let Some(photo) = self
            .taker
            .take(app, now, &self.projector, || scan.render(shot))?
        else {
            return Ok(None);
        };
        let photo = Gray::from_rgba(&photo);
        if self.at == 0 {
            self.measure(app, &photo);
        }
        self.photos.push(photo);
        self.at += 1;
        if self.at < shots.len() {
            return Ok(None);
        }
        app.editor.scan_pattern = None;
        self.done = Some(self.finish(app)?);
        self.step(app, now)
    }

    /// From the photo of the plain grey: where the camera sees the box, and how bright the
    /// stripes should be for what is there.
    fn measure(&mut self, app: &LumapApp, grey: &Gray) {
        self.region = app
            .editor
            .scans
            .get(&self.projector)
            .and_then(|room| closeup::camera_region(&room.corr, self.scan.area, MARGIN))
            .unwrap_or([0, 0, grey.width, grey.height]);
        if !self.fixed {
            self.scan = self
                .scan
                .clone()
                .lit_for(closeup::middle(grey, self.region));
        }
    }

    /// Reads the photos and puts the readings into the room scan.
    fn finish(&mut self, app: &mut LumapApp) -> Result<Value, String> {
        let readings = self.scan.decode(&self.photos, self.region);
        let summary = closeup::summary(&readings, self.region);
        // Into the scan as it was taken: what is written is the whole of it.
        let (room, way) = app
            .editor
            .scans
            .to_add_to(&self.projector, self.view)
            .ok_or("The room scan went away while the close-up ran.")?;
        let (data, merged) = room.with_readings(&way.readings(&readings))?;
        app.editor.scans.put_again(data);
        log::info!(
            "close-up scan of {:?} on {}: {} of {} camera pixels read",
            self.scan.area,
            self.projector,
            summary.read,
            summary.of
        );
        Ok(json!({
            "ok": true,
            "box": self.scan.area,
            "camera_region": self.region,
            "level": self.scan.level,
            "low": self.scan.low,
            "surround": self.scan.surround,
            "slow": self.slow,
            "photos": self.photos.len(),
            "read": summary.read,
            "of": summary.of,
            "bands": summary.bands.iter().map(|(band, n)| json!({ "px": band, "pixels": n })).collect::<Vec<_>>(),
            "merged": merged,
        }))
    }
}
