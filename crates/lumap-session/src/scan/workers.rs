//! A scan's worker threads: each projector's photos are decoded, analysed and saved on a thread
//! of its own while the next projector is photographed. A careful scan is decoded with the
//! careful thresholds and laid over the projector's earlier scan (see `careful`).

use super::{DriftReport, Finished, Kind, Phase, Purpose, ScanSession};
use crate::scan::multicam::MultiCamCapture;
use crate::scan::times::How;
use crate::scan::ScanData;
use crate::state::Editor;
use lumap_vision::graycode::DecodeSettings;
use lumap_vision::realign;
use std::sync::mpsc::channel;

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
                let _ = tx.send(Err(why));
                return;
            }
        };
        let kind = self.kind;
        let spot_id = match &self.purpose {
            Purpose::Room => None,
            Purpose::Spot(id) => Some(id.clone()),
        };
        let spot = spot_id.is_some();
        let careful = !spot && self.careful && kind != Kind::Drift;
        if careful {
            self.carefully.push(id.to_string());
        }
        let camera = self.camera.clone();
        let id = id.to_string();
        let old = editor.scans.get(&id);
        let multicam = self.multicam.take();
        std::thread::spawn(move || {
            let settings = if careful {
                lumap_vision::careful::settings()
            } else {
                DecodeSettings::default()
            };
            let mut scan = decoder.finish(&settings);
            // The readings each error was measured for: laying over an earlier scan and the
            // median filter replace some, whose errors then fall back to their bands.
            let decoded = scan.correspondence.proj.clone();
            let result = match (kind, old) {
                (Kind::Drift, Some(old)) => Ok(finish_drift(id, &old, &scan, multicam)),
                (Kind::Drift, None) => Err(format!("{id} has no scan to compare with.")),
                (Kind::Full | Kind::Realign, old) => {
                    // A re-align is for a projector that moved: its old readings are wrong now.
                    let merged = careful
                        && kind == Kind::Full
                        && old.is_some_and(|old| super::careful::lay_over(&old, &mut scan, &id));
                    if scan.stats.valid_fraction < 0.02 {
                        Err(format!(
                            "The camera could not see {id}'s stripes. Point it at the wall where \
                             {id} shines, and check the camera is in focus."
                        ))
                    } else {
                        if scan.exposure.fallback {
                            log::warn!(
                                target: "lumap::scan",
                                "{id}: anchor {:.1}% < 1% and sum-rule spread {:.1}% > 10%; \
                                 falling back to balanced-pair exposure gains",
                                scan.exposure.anchor_fraction * 100.0,
                                scan.exposure.spread * 100.0
                            );
                        }
                        let [g_w, g_b] = [
                            scan.exposure.gains.first().copied().unwrap_or(1.0),
                            scan.exposure.gains.get(1).copied().unwrap_or(1.0),
                        ];
                        // Areas where bounced light flipped wide stripes are named too, so the
                        // person learns why a glowing place was left unread.
                        let troubles = lumap_vision::trouble::troubles_with_glow(
                            &scan.raw_white,
                            &scan.raw_black,
                            &scan.unread,
                            g_w,
                            g_b,
                            &scan.glow.data,
                        );
                        let mut data = ScanData::build(
                            &id,
                            folder,
                            &camera,
                            scan.correspondence,
                            scan.white,
                            scan.black,
                            &color,
                            &scan.stats,
                        );
                        data.stats.troubles = troubles.iter().map(Into::into).collect();
                        data.stats.careful = careful;
                        data.stats.merged = merged;
                        data.stats.gains = scan.exposure.gains;
                        data.set_sharp(scan.sharp);
                        // Direct light decides what the projector reaches: a shadow that only
                        // glows with bounced light is not reached. Saved with the scan.
                        // So is how far off each reading may be (`cam2proj-error.png`).
                        let light = crate::scan::ScanLight {
                            direct: scan.direct,
                            glow: scan.glow,
                            error: scan.error,
                        };
                        data.set_light(light.forget_moved(&decoded, &data.corr.proj));
                        data.views = multicam.map(MultiCamCapture::finish).unwrap_or_default();
                        for t in &data.stats.troubles {
                            log::warn!("{id}'s scan: {}", t.text);
                        }
                        if spot { Ok(()) } else { data.save(&color) }
                            .map(|()| Finished::Scan(Box::new(data)))
                    }
                }
            };
            let _ = tx.send(result);
        });
    }

    /// Where projector `id`'s decoded scan goes, or why it cannot be decoded.
    fn folder_for(
        &self,
        decoder: &lumap_vision::graycode::Decoder,
        id: &str,
    ) -> Result<std::path::PathBuf, String> {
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
                Ok(Ok(Finished::Scan(d))) => self.scans.push(*d),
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
        if self.workers.is_empty() {
            self.note_lags(editor);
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
