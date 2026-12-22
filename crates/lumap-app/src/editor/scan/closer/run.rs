//! One close-up job under way. First the box goes up lit and then dark, at the job's levels:
//! where the projector brightens it by less than `closeup::LEAST_CONTRAST` grey levels (pale
//! paint far off in daylight) the job stops there, "too bright here to read", without showing
//! a stripe. Then each stripe picture goes up (only in the job's box, on its surround) and is
//! photographed with the job's frames, after its settle plus the camera's measured lag; at the
//! end the photos are read inside the part of the camera's picture the room scan saw the box
//! in.

use crate::editor::lab::photo::Taker;
use crate::editor::scan::ScanData;
use crate::editor::LumapApp;
use lumap_core::camview::CameraView;
use lumap_sources::Frame;
use lumap_vision::closeup::{self, Closeup, Reading};
use lumap_vision::doubt::Job;
use lumap_vision::Gray;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Camera pixels looked at round where the room scan saw the box.
const MARGIN: u32 = 12;
/// The camera's lag when no scan has measured it: a phone streamed over Wi-Fi.
const LAG: Duration = Duration::from_millis(2500);
/// A picture waits the camera's lag times this beyond its settle: the lag varies (1.5 to over
/// 4 seconds on the rig from one spot to the next).
const LAG_MARGIN: f64 = 1.3;

/// Why a close-up stops when the camera's picture is turned under it.
pub const TURNED: &str = "The camera's picture was turned while lumap was looking closer. Look \
                          closer again.";

/// A camera that answers at once with what it sees of a projector picture: tests use it in
/// place of photographing the wall.
pub type Shoot = Arc<dyn Fn(&Gray) -> Gray + Send + Sync>;

/// What a finished job read.
pub struct Read {
    /// The readings.
    pub readings: Vec<Reading>,
    /// How sharp the picture is where it read.
    pub sharp: Vec<((u32, u32), [u8; 4])>,
}

/// A job being photographed.
pub struct Run {
    /// Its projector.
    pub projector: String,
    /// The job.
    pub job: Job,
    scan: Closeup,
    /// The box lit and dark, photographed before the stripes.
    pre: Vec<Gray>,
    /// The camera pixels the room scan saw in the box.
    inside: Vec<usize>,
    /// Stripe photos taken.
    at: usize,
    photos: Vec<Gray>,
    region: [u32; 4],
    camera: (u32, u32),
    /// How the camera's picture is set upright in the photos.
    view: CameraView,
    taker: Taker,
    shoot: Option<Shoot>,
}

impl Run {
    /// Makes the run of `job` on `projector` (of `size`), read into `room`, through a camera
    /// that runs `lag` behind the projector (as the last scan measured it).
    pub fn new(
        projector: &str,
        job: Job,
        size: (u32, u32),
        room: &ScanData,
        lag: Option<Duration>,
        shoot: Option<Shoot>,
    ) -> Result<Self, String> {
        let scan = job
            .scan(size)
            .ok_or("The box is outside the projector's picture.")?;
        let region = closeup::camera_region(&room.corr, scan.area, MARGIN)
            .ok_or("The room scan never saw that part of the picture: there is nothing to read.")?;
        let s = job.settings;
        let wait = Duration::from_millis(s.settle_ms) + lag.unwrap_or(LAG).mul_f64(LAG_MARGIN);
        let inside = closeup::seen_in(&room.corr, scan.area);
        Ok(Self {
            projector: projector.to_string(),
            job,
            scan,
            pre: Vec::new(),
            inside,
            at: 0,
            photos: Vec::new(),
            region,
            camera: (room.corr.cam_w, room.corr.cam_h),
            view: room.stats.view,
            taker: Taker::patient(s.frames, wait),
            shoot,
        })
    }

    /// Photos taken and in all.
    pub fn photos(&self) -> (usize, usize) {
        (self.pre.len() + self.at, 2 + self.scan.shots().len())
    }

    /// The close-up scan, as shown.
    pub fn scan(&self) -> &Closeup {
        &self.scan
    }

    /// How the camera's picture is set upright in the photos.
    pub fn view(&self) -> CameraView {
        self.view
    }

    /// Projector pixel box `[left, top, width, height]` of this close-up area.
    pub fn area(&self) -> [u32; 4] {
        self.scan.area
    }

    /// Moves the job on. `None` while it runs; what it read, or why it stopped, when it ends.
    /// The projector is given back either way.
    pub fn tick(&mut self, app: &mut LumapApp, now: Instant) -> Option<Result<Read, String>> {
        let ended = self.step(app, now).transpose()?;
        app.editor.scan_pattern = None;
        Some(ended)
    }

    /// The picture up next.
    fn picture(&self) -> Gray {
        match self.pre.len() {
            0 => self.scan.fill(self.scan.level),
            1 => self.scan.fill(self.scan.low),
            _ => self.scan.render(self.scan.shots()[self.at]),
        }
    }

    fn step(&mut self, app: &mut LumapApp, now: Instant) -> Result<Option<Read>, String> {
        if app.editor.project.camera.view != self.view {
            return Err(TURNED.into());
        }
        let photo = if let Some(shoot) = &self.shoot {
            let picture = self.picture();
            app.editor.scan_pattern = Some((self.projector.clone(), Arc::new(frame(&picture))));
            shoot(&picture)
        } else {
            let picture = self.picture();
            let Some(photo) = self
                .taker
                .take(app, now, &self.projector, move || picture)?
            else {
                return Ok(None);
            };
            Gray::from_rgba(&photo)
        };
        if (photo.width, photo.height) != self.camera {
            return Err(
                "The camera's picture is not the size it was when the room was scanned: scan \
                 the room again."
                    .into(),
            );
        }
        if self.pre.len() < 2 {
            self.pre.push(photo);
            if let [lit, dark] = self.pre.as_slice() {
                let seen = closeup::contrast(lit, dark, &self.inside).unwrap_or(0.0);
                log::info!(
                    target: "lumap::scan",
                    "close-up of {:?} on {}: the box brightens by {seen:.1} grey levels",
                    self.scan.area,
                    self.projector
                );
                if seen < closeup::LEAST_CONTRAST {
                    return Err(format!(
                        "too bright here to read: the projector brightens it by only {seen:.0} \
                         grey levels"
                    ));
                }
            }
            return Ok(None);
        }
        self.photos.push(photo);
        self.at += 1;
        let shots = self.scan.shots().len();
        if self.at < shots {
            return Ok(None);
        }
        let readings = self.scan.decode(&self.photos, self.region);
        let sharp = self.scan.sharpness(&self.photos, self.region);
        log::info!(
            target: "lumap::scan",
            "close-up of {:?} on {} ({}): {} camera pixels read",
            self.scan.area,
            self.projector,
            self.job.reason.code(),
            readings.len()
        );
        Ok(Some(Read { readings, sharp }))
    }
}

/// A grey picture as a frame for the projector.
fn frame(g: &Gray) -> Frame {
    Frame {
        width: g.width,
        height: g.height,
        rgba: g.data.iter().flat_map(|v| [*v, *v, *v, 255]).collect(),
    }
}
