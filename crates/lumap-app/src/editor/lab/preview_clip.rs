//! `POST /lab/preview_clip`: show a source on a projector over a window of seconds and
//! capture 3 to 5 fresh camera photos spread over the motion (`motion-preview`).

use super::images::png_reply;
use super::photo::Taker;
use super::progress::TaskProgress;
use crate::editor::assistant_loop::encode_base64;
use crate::editor::LumapApp;
use lumap_control::lab::Reply;
use lumap_sources::Frame;
use std::time::{Duration, Instant};

/// One captured clip frame with timestamp and base64 PNG bytes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClipShot {
    pub index: usize,
    pub at_seconds: f64,
    pub width: u32,
    pub height: u32,
    pub png_base64: String,
}

/// Active multi-frame clip preview run.
pub(crate) struct Run {
    projector: String,
    source: String,
    seconds: f64,
    frames_needed: usize,
    interval: Duration,
    taker: Taker,
    captured: Vec<ClipShot>,
}

impl Run {
    /// Validates projector, source, and wall lock, then prepares the first interval capture.
    pub(crate) fn start(
        app: &LumapApp,
        projector: &str,
        source: &str,
        seconds: f64,
        frames: u8,
    ) -> Result<Self, String> {
        if !app.editor.wall_can_be_borrowed() {
            return Err(
                "A show is running: wait for it to end, or leave show mode, to preview a clip."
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
        if app.editor.project.source(source).is_none() {
            return Err(format!("No source {source:?}."));
        }
        let frames_needed = usize::from(frames.clamp(3, 5));
        let secs = seconds.clamp(0.5, 15.0);
        let interval = Duration::from_secs_f64(secs / frames_needed as f64);
        Ok(Self {
            projector: projector.to_string(),
            source: source.to_string(),
            seconds: secs,
            frames_needed,
            interval,
            taker: Taker::patient(1, interval),
            captured: Vec::with_capacity(frames_needed),
        })
    }

    /// Progress card summary while the clip plays and photographs.
    #[must_use]
    pub(crate) fn progress(&self) -> TaskProgress {
        let done = self.captured.len();
        let total = self.frames_needed;
        TaskProgress {
            title: format!("Lab: previewing clip {} on {}", self.source, self.projector),
            step_label: format!("frame {done} of {total}"),
            eta_seconds: Some(
                ((total.saturating_sub(done)) as f64 * self.interval.as_secs_f64()).ceil() as u32,
            ),
        }
    }

    /// Steps one frame, capturing `frames_needed` spaced photos before clearing the projector.
    pub(crate) fn tick(
        &mut self,
        app: &mut LumapApp,
        now: Instant,
    ) -> Option<Result<serde_json::Value, String>> {
        let proj = self.projector.clone();
        let preview_frame = app
            .editor
            .sources
            .frame(&self.source)
            .map(|f| (**f).clone())
            .unwrap_or_else(|| Frame::solid(64, 36, [215, 255, 63, 255]));
        let shot = self
            .taker
            .take_frame(app, now, &proj, || preview_frame.clone())
            .transpose()?;

        let img = match shot {
            Ok(img) => img,
            Err(e) => {
                app.editor.scan_pattern = None;
                return Some(Err(e));
            }
        };
        let png_base64 = match png_reply(img.width, img.height, img.data) {
            Reply::Png(bytes) => encode_base64(&bytes),
            Reply::Error(_, e) => {
                app.editor.scan_pattern = None;
                return Some(Err(e));
            }
            _ => {
                app.editor.scan_pattern = None;
                return Some(Err("unexpected reply from png_reply".into()));
            }
        };
        let index = self.captured.len();
        let at_seconds = ((index + 1) as f64 / self.frames_needed as f64) * self.seconds;
        self.captured.push(ClipShot {
            index,
            at_seconds: (at_seconds * 100.0).round() / 100.0,
            width: img.width,
            height: img.height,
            png_base64,
        });

        if self.captured.len() < self.frames_needed {
            self.taker = Taker::patient(1, self.interval);
            return None;
        }

        app.editor.scan_pattern = None;
        let frames_json: Vec<serde_json::Value> = self
            .captured
            .iter()
            .map(|c| {
                serde_json::json!({
                    "index": c.index,
                    "at_seconds": c.at_seconds,
                    "width": c.width,
                    "height": c.height,
                    "png_base64": c.png_base64,
                })
            })
            .collect();
        Some(Ok(serde_json::json!({
            "projector": self.projector,
            "source": self.source,
            "seconds": self.seconds,
            "frames": frames_json,
        })))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::camera::CameraHub;
    use crate::editor::Editor;
    use eframe::egui;
    use lumap_control::lab::LabRequest;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, FakeCamera};
    use std::sync::Arc;

    #[test]
    fn preview_clip_captures_multiple_fresh_photos_across_clip_duration() {
        let mut editor = Editor::new(demo_project(), None);
        let proj = editor.project.outputs[0].id.clone();
        let src = editor.project.sources[0].id.clone();
        let _ = &mut editor;
        let mut app = crate::editor::ui_tests::app(editor);
        app.editor.open_outputs = vec![proj.clone()];

        let fake = FakeCamera::new(
            vec![CameraInfo::new("Test camera", "Test camera")],
            60,
            Arc::new(|n| {
                let v = ((n * 17) % 180 + 40) as u8;
                Frame::from_fn(64, 36, |x, _| {
                    if x % 8 < 4 {
                        [v, 180, 120, 255]
                    } else {
                        [40, 60, 80, 255]
                    }
                })
            }),
        );
        let backend: Arc<dyn CameraBackend> = Arc::new(fake);
        app.editor.cameras = Arc::clone(&backend);
        app.camera = crate::editor::camera::fakes::listed(CameraHub::new(backend));
        let cam_dev = app.camera_device().unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        while app.camera.ensure(&cam_dev, Instant::now()).is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }

        let ctx = egui::Context::default();
        let rx = app.lab.submit(LabRequest::PreviewClip {
            projector: proj.clone(),
            source: src.clone(),
            seconds: 0.5,
            frames: 3,
        });

        let t0 = Instant::now();
        let mut reply = None;
        for step in 0..200 {
            let now = t0 + Duration::from_millis(step * 40);
            let mut lab = std::mem::take(&mut app.lab);
            lab.tick(&mut app, &ctx, now);
            app.lab = lab;
            if let Ok(r) = rx.try_recv() {
                reply = Some(r);
                break;
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        let reply = reply.unwrap();

        let Reply::Json(json) = reply else {
            panic!("expected JSON reply, got {reply:?}");
        };
        assert_eq!(json["projector"], proj);
        assert_eq!(json["source"], src);
        let arr = json["frames"].as_array().unwrap();
        assert_eq!(arr.len(), 3);
        assert!(app.editor.scan_pattern.is_none());
    }
}
