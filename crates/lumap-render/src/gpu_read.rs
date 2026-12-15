//! Pictures read back from the graphics card without anybody waiting on the frame loop.
//!
//! The app's one [`GpuRenderer`] belongs to its windows and is only at hand while a frame is
//! drawn, but the room view and the companion want a scene as pixels, on a worker. A
//! [`SceneReader`] is the counter between them: anyone asks it for a scene
//! ([`SceneReader::ask`]), the app serves what is waiting once a frame
//! ([`GpuRenderer::serve`], which starts the work and returns at once), and the worker waits
//! for its picture ([`PendingPicture::wait`]). A scene a window already shows costs no
//! composite pass, only the post pass at the size asked for.
//!
//! Where no renderer serves (the command line, the tests, a minimised window, a graphics card
//! that went away) the worker draws the picture itself with [`crate::software`].

use crate::gpu::{GpuError, GpuRenderer, COMPOSITE_FORMAT};
use crate::scene::Scene;
use crate::software;
use image::RgbaImage;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

/// How long a worker waits for a frame to serve it before it draws the picture itself.
const SERVED_WITHIN: Duration = Duration::from_millis(500);
/// How long a worker waits for the graphics card to finish a picture it was given.
const READ_WITHIN: Duration = Duration::from_secs(2);
/// How often a waiting worker looks whether the card is done.
const LOOK_EVERY: Duration = Duration::from_millis(2);

struct Request {
    scene: Arc<Scene>,
    size: (u32, u32),
    reply: Sender<Reading>,
    /// Gone when nobody waits for the picture any more.
    wanted: Weak<()>,
}

#[derive(Default)]
struct Counter {
    waiting: Mutex<Vec<Request>>,
    served: AtomicBool,
}

/// Where pictures are asked for. Clones share one queue.
#[derive(Clone, Default)]
pub struct SceneReader {
    counter: Arc<Counter>,
}

impl std::fmt::Debug for SceneReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SceneReader")
            .field("waiting", &self.is_waiting())
            .finish_non_exhaustive()
    }
}

impl SceneReader {
    /// Asks for `scene` at `width × height`. Returns at once.
    #[must_use]
    pub fn ask(&self, scene: Arc<Scene>, width: u32, height: u32) -> PendingPicture {
        let size = (width.max(1), height.max(1));
        let wanted = Arc::new(());
        // Without a renderer that has ever served there is nothing to wait for.
        let reply = self.counter.served.load(Ordering::Acquire).then(|| {
            let (tx, rx) = mpsc::channel();
            let mut waiting = self.lock();
            waiting.retain(|r| r.wanted.strong_count() > 0);
            waiting.push(Request {
                scene: Arc::clone(&scene),
                size,
                reply: tx,
                wanted: Arc::downgrade(&wanted),
            });
            rx
        });
        PendingPicture {
            scene,
            size,
            reply,
            _wanted: wanted,
        }
    }

    /// Whether somebody is waiting for [`GpuRenderer::serve`].
    #[must_use]
    pub fn is_waiting(&self) -> bool {
        !self.lock().is_empty()
    }

    /// Says a renderer will serve from now on: until then pictures are drawn by the worker.
    pub fn open(&self) {
        self.counter.served.store(true, Ordering::Release);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Request>> {
        self.counter
            .waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// A picture asked for with [`SceneReader::ask`].
pub struct PendingPicture {
    scene: Arc<Scene>,
    size: (u32, u32),
    reply: Option<Receiver<Reading>>,
    _wanted: Arc<()>,
}

impl PendingPicture {
    /// The picture, read back from the graphics card or drawn here when that does not come.
    /// Waits for it: for a worker thread, never the frame loop.
    #[must_use]
    pub fn wait(self) -> RgbaImage {
        self.read().unwrap_or_else(|| {
            let (w, h) = self.size;
            software::render_at(&self.scene, w, h)
        })
    }

    fn read(&self) -> Option<RgbaImage> {
        let reading = self.reply.as_ref()?.recv_timeout(SERVED_WITHIN).ok()?;
        match reading.finish(READ_WITHIN) {
            Ok(img) => Some(img),
            Err(e) => {
                log::warn!("a picture could not be read back, drawing it instead: {e}");
                None
            }
        }
    }
}

/// A picture on its way back from the graphics card.
pub(crate) struct Reading {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    mapped: Receiver<Result<(), wgpu::BufferAsyncError>>,
    width: u32,
    height: u32,
    row: u32,
}

impl Reading {
    /// Submits `encoder` followed by a copy of `texture` (RGBA8, `width × height`) into a
    /// buffer, and asks for the buffer. Does not wait.
    pub(crate) fn start(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mut encoder: wgpu::CommandEncoder,
        texture: &wgpu::Texture,
    ) -> Self {
        let (width, height) = (texture.width(), texture.height());
        let row = (width * 4).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lumap readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let (tx, mapped) = mpsc::channel();
        // Runs on whichever thread next looks at the device, maybe the frame loop: it only
        // passes the word on.
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        Self {
            device: device.clone(),
            buffer,
            mapped,
            width,
            height,
            row,
        }
    }

    /// Waits up to `within` for the picture. It looks again and again rather than sleep in the
    /// device, whose locks the frame loop needs to draw.
    pub(crate) fn finish(&self, within: Duration) -> Result<RgbaImage, GpuError> {
        let failed = |e: String| GpuError::Readback(e);
        let until = Instant::now() + within;
        loop {
            self.device
                .poll(wgpu::PollType::Poll)
                .map_err(|e| failed(e.to_string()))?;
            match self.mapped.recv_timeout(LOOK_EVERY) {
                Ok(r) => {
                    r.map_err(|e| failed(e.to_string()))?;
                    break;
                }
                Err(RecvTimeoutError::Disconnected) => return Err(failed("no answer".into())),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= until => {
                    return Err(failed("the graphics card took too long".into()));
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
        self.pixels()
    }

    /// Waits in the device until the picture is there: for a renderer nothing else shares.
    pub(crate) fn finish_alone(&self) -> Result<RgbaImage, GpuError> {
        let failed = |e: String| GpuError::Readback(e);
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| failed(e.to_string()))?;
        match self.mapped.try_recv() {
            Ok(r) => r.map_err(|e| failed(e.to_string()))?,
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => {
                return Err(failed("no answer".into()));
            }
        }
        self.pixels()
    }

    fn pixels(&self) -> Result<RgbaImage, GpuError> {
        let data = self
            .buffer
            .slice(..)
            .get_mapped_range()
            .map_err(|e| GpuError::Readback(e.to_string()))?;
        let mut pixels = Vec::with_capacity((self.width * self.height * 4) as usize);
        for y in 0..self.height {
            let start = (y * self.row) as usize;
            pixels.extend_from_slice(&data[start..start + (self.width * 4) as usize]);
        }
        drop(data);
        self.buffer.unmap();
        RgbaImage::from_raw(self.width, self.height, pixels)
            .ok_or_else(|| GpuError::Readback("size mismatch".into()))
    }
}

impl GpuRenderer {
    /// Starts every picture waiting at `reader` and returns without waiting for any.
    pub fn serve(&mut self, reader: &SceneReader) {
        let waiting = std::mem::take(&mut *reader.lock());
        for r in waiting {
            if r.wanted.strong_count() == 0 {
                continue;
            }
            let key = format!("read:{}", r.scene.output_id);
            let (w, h) = r.size;
            let _ = r.reply.send(self.start_read(&key, &r.scene, w, h, true));
        }
    }

    /// Draws `scene` at `width × height` into a texture of its own and starts reading it
    /// back. With `shrink` a larger composite that holds the scene will do.
    pub(crate) fn start_read(
        &mut self,
        key: &str,
        scene: &Scene,
        width: u32,
        height: u32,
        shrink: bool,
    ) -> Reading {
        let max_dim = self.device.limits().max_texture_dimension_2d.max(1);
        let (width, height) = (width.clamp(1, max_dim), height.clamp(1, max_dim));
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("lumap readback target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COMPOSITE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let size = (width, height);
        let encoder = self.post_to(key, scene, &view, COMPOSITE_FORMAT, size, shrink);
        Reading::start(&self.device, &self.queue, encoder, &texture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compare::{diff, Thresholds};
    use lumap_core::project::demo_project;
    use lumap_sources::SourceSet;

    fn scene() -> Arc<Scene> {
        let project = demo_project();
        let (mut sources, _) = SourceSet::open(&project, std::path::Path::new("."));
        sources.poll_at(0.0);
        let id = &project.outputs[1].id;
        #[allow(clippy::unwrap_used)]
        Arc::new(Scene::build(&project, id, &sources, 16).unwrap())
    }

    #[test]
    fn with_no_renderer_the_worker_draws_the_picture_itself_at_once() {
        let reader = SceneReader::default();
        let scene = scene();
        let asked = reader.ask(Arc::clone(&scene), 32, 18);
        assert!(!reader.is_waiting(), "nobody will serve it");
        assert_eq!(asked.wait(), software::render_at(&scene, 32, 18));
    }

    #[test]
    fn a_picture_nobody_waits_for_is_forgotten() {
        let reader = SceneReader::default();
        reader.open();
        drop(reader.ask(scene(), 8, 8));
        let second = reader.ask(scene(), 8, 8);
        assert_eq!(reader.lock().len(), 1, "the dropped one is gone");
        // A window that stopped painting serves nobody: the worker stops waiting.
        let scene = Arc::clone(&second.scene);
        assert_eq!(second.wait(), software::render_at(&scene, 8, 8));
    }

    #[test]
    #[allow(clippy::unwrap_used, clippy::print_stderr)]
    fn a_worker_gets_the_picture_the_window_already_drew() {
        let ctx = match crate::gpu::GpuContext::headless() {
            Ok(ctx) => ctx,
            Err(e) => {
                let require =
                    std::env::var("LUMAP_REQUIRE_GPU").is_ok_and(|v| !v.trim().is_empty());
                assert!(!require, "LUMAP_REQUIRE_GPU is set but: {e}");
                eprintln!("skipping the readback: {e}");
                return;
            }
        };
        let mut gpu = GpuRenderer::new(ctx.device, ctx.queue);
        let reader = SceneReader::default();
        reader.open();
        let scene = scene();
        gpu.prepare("output:right", &scene, 128, 72, COMPOSITE_FORMAT);
        let asked = reader.ask(Arc::clone(&scene), 128, 72);
        let worker = std::thread::spawn(move || {
            let reading = asked.reply.as_ref().unwrap().recv().unwrap();
            reading.finish(Duration::from_secs(60)).unwrap()
        });
        gpu.serve(&reader);
        assert!(!reader.is_waiting());
        assert_eq!(gpu.composite_passes(), 1, "the window's composite was used");
        let img = worker.join().unwrap();
        let oracle = software::render_at(&scene, 128, 72);
        let d = diff(&oracle, &img, Thresholds::GPU.tolerance).unwrap();
        assert!(Thresholds::GPU.accepts(&d), "{d:?}");
    }
}
