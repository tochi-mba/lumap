//! A scan's worker threads: each projector's photos are decoded, analysed and saved on a thread
//! of its own while the next projector is photographed. A careful scan is decoded with the
//! careful thresholds and laid over the projector's earlier scan (see `careful`).

use super::{DriftReport, Finished, Kind, Phase, Purpose, ScanSession};
use crate::scan::multicam::MultiCamCapture;
use crate::scan::reorient::seen_as;
use crate::scan::times::How;
use crate::scan::ScanData;
use crate::state::Editor;
use lumap_core::camview::CameraView;
use lumap_vision::graycode::{DecodeSettings, Decoder};
use lumap_vision::{realign, Rgba};
use std::sync::mpsc::channel;
use std::sync::Arc;

/// Said when a scan read too little to tell where the projector's light ends
/// ([`lumap_vision::reach::READ_SHARE`]).
const LIGHT_END: &str = "The camera read too little to tell where the projector's light ends, so \
     effects may show the edge of its picture. Darken the room or face the wall more squarely, \
     then scan again.";

impl ScanSession {
    /// Sends the finished projector's photos to a worker.
    pub(super) fn dispatch(&mut self, editor: &Editor, id: &str) {
        let (Some(decoder), Some(color)) = (self.decoder.take(), self.white_color.take()) else {
            return;
        };
        let (tx, rx) = channel();
        self.workers.push(rx);
        let folder = match self.folder_for(&decoder, id) {
            Ok(folder) => folder,
            Err(why) => {
                self.tape_gone();
                let _ = tx.send(Err(why));
                return;
            }
        };
        let kind = self.kind;
        let spot = matches!(self.purpose, Purpose::Spot(_));
        let (taken, staged) = match self.tape_taken() {
            // Its photos are in the folder already.
            Some((taken, staged)) => (Some(taken), Some(staged)),
            None if spot || kind == Kind::Drift => (None, None),
            None => (None, Some(self.write_beside(&folder))),
        };
        let folder = staged.clone().unwrap_or(folder);
        let leave = staged.map(|staged| (staged, self.root.clone()));
        let careful = !spot && self.careful && kind != Kind::Drift;
        if careful {
            self.carefully.push(id.to_string());
        }
        let (camera, upright) = (self.camera.clone(), self.upright);
        let id = id.to_string();
        let old = editor.scans.to_be_seen_as(&id, upright.0);
        let multicam = self.multicam.take();
        let colour_photos = self.colour_probe.take_photos();
        let metric_depth = self.metric_depth.clone();
        let walk_ran =
            self.walk.one_place_only_line().is_some() || !self.walk.finished_views().is_empty();
        let walk_views = if !spot && kind == Kind::Full && walk_ran {
            self.walk.finished_views().to_vec()
        } else {
            Vec::new()
        };
        std::thread::spawn(move || {
            // Compared by camera pixel: in the picture this scan was taken in.
            let old = old.and_then(|old| seen_as(&old, upright.0));
            let result = match (kind, old) {
                (Kind::Drift, Some(old)) => {
                    let scan = decoder.finish(&DecodeSettings::default());
                    Ok(finish_drift(id, &old, &scan, multicam))
                }
                (Kind::Drift, None) => Err(format!("{id} has no scan to compare with.")),
                (Kind::Full | Kind::Realign, old) => {
                    let scan = read(Reading {
                        id,
                        folder,
                        camera,
                        upright,
                        decoder,
                        color: &color,
                        careful,
                        // A re-align is for a projector that moved: its old readings are wrong
                        // now.
                        earlier: old.filter(|_| careful && kind == Kind::Full),
                        colour_photos,
                    });
                    match (scan, taken) {
                        (Ok(mut data), taken) => {
                            if let Some(depth) = metric_depth {
                                data.set_metric_depth(Some(depth));
                            }
                            data.views = multicam.map(MultiCamCapture::finish).unwrap_or_default();
                            if walk_ran && !spot && kind == Kind::Full {
                                if walk_views.len() <= 1 {
                                    data.set_walk_one_place(true);
                                } else {
                                    data.set_walk_one_place(false);
                                    if let Ok(pose) =
                                        crate::scan::walk_views::solve_with_scan(&data, &walk_views)
                                    {
                                        data.set_walk_pose(pose);
                                    }
                                }
                            }
                            // On the disk, or given up, before the folder may be moved.
                            if let Some(taken) = taken {
                                // One time for the scan and its photos: read again, they give
                                // the same scan.
                                data.stats.taken = taken.when();
                                taken.keep(data.stats.merged);
                            }
                            save_whole(&data, &color, spot).map(|()| landed(data))
                        }
                        (Err(why), taken) => {
                            if let Some(taken) = taken {
                                taken.discard();
                            }
                            Err(why)
                        }
                    }
                }
            };
            hand_back(&tx, result, leave);
        });
    }

    /// The folder beside projector folder `home` where its new room scan is written whole: it
    /// takes `home`'s place only when it is taken into the show (`adopt`), so until then the
    /// scan the show has stays. Half-written ones left from before are cleared first.
    pub(super) fn write_beside(&mut self, home: &std::path::Path) -> std::path::PathBuf {
        crate::scan::folders::clear_staging(home, &self.root);
        let staged = crate::scan::folders::staging(home);
        self.staged.push(staged.clone());
        staged
    }

    /// Where projector `id`'s decoded scan goes, or why it cannot be decoded.
    fn folder_for(&self, decoder: &Decoder, id: &str) -> Result<std::path::PathBuf, String> {
        // A photo of another size was left out, or one never came: the stripes cannot be read.
        if !decoder.is_complete() {
            return Err(format!(
                "Some photos of {id} are missing, so its stripes were not read. The previous \
                 calibration is unchanged: scan again."
            ));
        }
        match &self.purpose {
            Purpose::Spot(spot_id) => {
                Ok(crate::scan::walkaround_store::folder(&self.root).join(spot_id))
            }
            Purpose::Room => crate::scan::folders::folder_of(&self.root, id)
                .ok_or_else(|| crate::scan::folders::odd_id(id)),
        }
    }

    pub(super) fn collect_workers(&mut self, editor: &mut Editor) {
        let mut pending = Vec::new();
        for rx in std::mem::take(&mut self.workers) {
            match rx.try_recv() {
                Ok(Ok(Finished::Scan(mut d, unknown))) => {
                    if unknown {
                        self.note_of(&d.projector, LIGHT_END.into());
                    }
                    if self.attach_scan_troubles(&mut d) {
                        let path = d.folder.join("scan.toml");
                        if path.exists() {
                            if let Ok(text) = toml::to_string_pretty(&d.stats) {
                                let _ = crate::settings::write_whole(&path, &text);
                            }
                        }
                    }
                    if let Some(pose) = d.walk_pose().cloned() {
                        self.walk.set_solved_pose(pose);
                    }
                    self.scans.push(*d);
                }
                Ok(Ok(Finished::Drift(r, views))) => {
                    if !views.is_empty() {
                        editor
                            .scans
                            .put_coarse(&r.projector, views, std::time::Instant::now());
                    }
                    self.drifts.push(r);
                }
                Ok(Err(e)) => self.problems.push(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(rx),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.problems.push("Decoding a scan failed.".into());
                }
            }
        }
        self.workers = pending;
        if self.workers.is_empty() && !self.hold_decoding_for_test {
            self.note_lags(editor);
            self.note_lost_photos();
            // One projector the camera cannot see does not cost the others their scans.
            if self.kind == Kind::Full
                && self.scans.is_empty()
                && self.drifts.is_empty()
                && !self.problems.is_empty()
            {
                let why = self.problems.join(" ");
                self.fail(editor, &why);
            } else {
                self.phase = Phase::Done;
                self.restore(editor);
            }
        }
    }

    /// Keeps each camera's measured lag for Camera Setup's lag readouts.
    fn note_lags(&self, editor: &mut Editor) {
        if let Some(lag) = self.lag {
            editor.scans.note_lag(&self.camera, lag, How::Scan);
        }
        for (key, lag) in self.extras.lags() {
            editor.scans.note_lag(&key, lag, How::Scan);
        }
    }
}

/// The answer of a thread that read a scan.
pub(super) fn landed(data: ScanData) -> Finished {
    let unknown = data.light_end_unknown();
    Finished::Scan(Box::new(data), unknown)
}

/// What one projector's scan is read from.
pub(super) struct Reading<'a> {
    pub id: String,
    /// The folder its files are written to afterwards.
    pub folder: std::path::PathBuf,
    pub camera: String,
    /// How the camera's picture was set upright for the photos, and the size of the picture the
    /// camera itself sent.
    pub upright: (CameraView, Option<(u32, u32)>),
    /// Every pattern's photo.
    pub decoder: Decoder,
    /// The white photo in colour.
    pub color: &'a Rgba,
    pub careful: bool,
    /// The scan a careful one is laid over.
    pub earlier: Option<Arc<ScanData>>,
    /// Six plain colour photos captured at the end of a full room scan.
    pub colour_photos: Option<[Rgba; crate::scan::wall_return_io::COLOUR_SHOTS]>,
}

/// From this spread on, white minus black says little of how bright a place is.
const UNSURE_EXPOSURE: f64 = 0.10;

/// Reads a projector's photos: where each of the camera's pixels lands, what is wrong with the
/// picture, and what is on the wall. The same photos give the same scan.
pub(super) fn read(job: Reading<'_>) -> Result<ScanData, String> {
    let Reading { id, careful, .. } = job;
    let settings = if careful {
        lumap_vision::careful::settings()
    } else {
        DecodeSettings::default()
    };
    let mut scan = job.decoder.finish(&settings);
    // The readings each error was measured for: laying over an earlier scan and the median
    // filter replace some, whose errors then fall back to their bands.
    let decoded = scan.correspondence.proj.clone();
    let (view, raw_size) = job.upright;
    let merged = job
        .earlier
        .and_then(|earlier| seen_as(&earlier, view))
        .is_some_and(|earlier| super::careful::lay_over(&earlier, &mut scan, &id));
    if scan.stats.valid_fraction < 0.02 {
        return Err(format!(
            "The camera could not see {id}'s stripes. Point it at the wall where {id} shines, and \
             check the camera is in focus."
        ));
    }
    if scan.exposure.fallback {
        log::warn!(
            target: "lumap::scan",
            "{id}: anchor {:.1}% < 1% and sum-rule spread {:.1}% > 10%; falling back to \
             balanced-pair exposure gains",
            scan.exposure.anchor_fraction * 100.0,
            scan.exposure.spread * 100.0
        );
    } else if scan.exposure.spread > UNSURE_EXPOSURE {
        log::warn!(
            target: "lumap::scan",
            "{id}: the camera's exposure is only known to {:.0}%: the room is very dark, or the \
             phone treats parts of its picture differently",
            scan.exposure.spread * 100.0
        );
    }
    let [g_w, g_b] = [
        scan.exposure.gains.first().copied().unwrap_or(1.0),
        scan.exposure.gains.get(1).copied().unwrap_or(1.0),
    ];
    // Areas where bounced light flipped wide stripes are named too, so the person learns why a
    // glowing place was left unread.
    let troubles = lumap_vision::trouble::troubles_with_glow(
        &scan.raw_white,
        &scan.raw_black,
        &scan.unread,
        g_w,
        g_b,
        &scan.glow.data,
    );
    // Direct light decides what the projector reaches: a shadow that only glows with bounced
    // light is not reached. Errors are forgotten for moved readings before fitting the wall.
    let clean = scan.clean.map(|c| crate::scan::light::CleanRgb16 {
        width: c.width,
        height: c.height,
        rgb16: c.clean_rgb16,
    });
    let light = crate::scan::ScanLight {
        direct: scan.direct,
        glow: scan.glow,
        error: scan.error,
        clean,
    };
    let mut data = ScanData::build_with_light(
        &id,
        job.folder,
        &job.camera,
        scan.correspondence,
        scan.white,
        scan.black,
        job.color,
        &scan.stats,
        &light,
        &decoded,
    );
    data.taken_through(view, raw_size);
    data.stats.troubles = troubles.iter().map(Into::into).collect();
    let has_fit = data.stats.lens.is_some() || data.wall.is_some();
    let quality = lumap_vision::trouble::scan_quality_troubles(
        &scan.exposure.gains,
        &scan.raw_black,
        scan.stats.valid_fraction,
        has_fit,
    );
    data.stats.troubles.extend(quality.iter().map(Into::into));
    data.stats.careful = careful;
    data.stats.merged = merged;
    data.stats.gains = scan.exposure.gains;
    data.stats.response = scan
        .response
        .as_ref()
        .map(crate::scan::data::ResponseInfo::from);
    data.stats.steady = scan
        .steady
        .as_ref()
        .map(crate::scan::data::SteadyInfo::from);
    data.set_sharp(scan.sharp);
    if let Some(photos) = job.colour_photos {
        data.gives_back =
            crate::scan::wall_return_io::measure(&photos, &data.white, &data.black, &data.map);
    }
    for t in &data.stats.troubles {
        log::warn!("{id}'s scan: {}", t.text);
    }
    Ok(data)
}

/// Gives a worker's answer to its scan. Nobody waits for a scan that failed, was stopped or
/// was put away: the folder it was written in (`staged`, inside the root) goes too.
pub(super) fn hand_back(
    tx: &std::sync::mpsc::Sender<super::WorkerResult>,
    result: super::WorkerResult,
    staged: Option<(std::path::PathBuf, std::path::PathBuf)>,
) {
    let failed = result.is_err();
    if tx.send(result).is_err() || failed {
        if let Some((staged, root)) = staged {
            let _ = crate::scan::folders::remove_inside(&staged, &root);
        }
    }
}

/// Writes a new scan's files into its own folder and makes sure they are on the disk. A
/// spot's map is not written.
pub(super) fn save_whole(data: &ScanData, color: &Rgba, spot: bool) -> Result<(), String> {
    if spot {
        return Ok(());
    }
    data.save(color)?;
    crate::scan::folders::sync_files(&data.folder).map_err(|e| e.to_string())
}

fn finish_drift(
    id: String,
    old: &ScanData,
    scan: &lumap_vision::graycode::Scan,
    multicam: Option<MultiCamCapture>,
) -> Finished {
    let drift = realign::drift(&old.map, &scan.correspondence);
    // The extra cameras' coarse readings: Place by light judges a new spot by them.
    let views = multicam.map(MultiCamCapture::finish).unwrap_or_default();
    Finished::Drift(
        DriftReport {
            projector: id,
            mean: drift.mean,
            max: drift.max,
            camera_moved: realign::camera_moved(&old.white, &scan.white),
        },
        views,
    )
}
