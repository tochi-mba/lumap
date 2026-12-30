//! Core source-owning registry shared between direct `SourceSet` execution and `lumap-content`.

use crate::live_input::camera::CameraBackend;
use crate::{
    ambient_post, generator, live_input, open_source_with, pool, room_light, AudioPulse, Frame,
    FrameSource, ShowHour, SongPlace, SourceError,
};
use lumap_core::project::{Project, SourceKind};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// Draw duration (ms) above which a source is reported as late on direct polls, matching
/// `content_thread::BATCH_COALESCE`.
pub(crate) const LATE_MS: f32 = 8.0;

/// Core source-owning state shared between direct [`crate::SourceSet`] execution and
/// `lumap-content`.
pub(crate) struct SourceCore {
    pub sources: HashMap<String, Box<dyn FrameSource>>,
    pub time: f64,
    pub cameras: HashMap<String, String>,
    pub opened_kinds: HashMap<String, SourceKind>,
    pub backend: Arc<dyn CameraBackend>,
    pub screens: Arc<live_input::screens::ScreenRuntime>,
    pub source_ms: HashMap<String, f32>,
    pub late_sources: Vec<String>,
    pub room_light: Option<room_light::LightAdaptation>,
    pub style_pack: Option<lumap_core::style_pack::PackStyle>,
    pub source_style_overrides: HashMap<String, lumap_core::style_pack::PackStyle>,
    pub pulse: AudioPulse,
    pub song_place: Option<SongPlace>,
    pub hour: Option<ShowHour>,
    pub last_light_room: Arc<crate::last_light_src::LastLightRoom>,
    pub light_room: crate::light_shapes::LightRoom,
    pub bands: Option<crate::bands::Bands>,
    pub post_memo: HashMap<String, Option<ambient_post::PostMemo>>,
    /// The ffmpeg tools films open with: the ones lumap finds when `None`.
    pub video_tools: Option<crate::video::Tools>,
    /// Waited for before each photo or picture sequence decodes on its thread (a test's).
    pub picture_hold: Option<crate::Hold>,
    /// When true, direct polls emit [`generator::LookPicture`] descriptions instead of drawing
    /// CPU frames for sources that provide one.
    pub gpu_looks: bool,
    /// Requested `(width, height)` per look source id when [`Self::gpu_looks`] is enabled.
    pub look_sizes: HashMap<String, (u32, u32)>,
    /// Optional per-source update-rate divisor (`2` = half rate, `4` = quarter rate) applied on
    /// both CPU and GPU polls while a cached frame already exists.
    pub rate_divisors: HashMap<String, u32>,
    /// Monotonic poll counter used with [`Self::rate_divisors`].
    pub poll_seq: u64,
}

/// The camera a camera source shows: the one it names, or the show's camera when it names none
/// (the camera chosen in Setup). Still empty when the show has chosen none either, which opens
/// the first camera the system lists.
pub(crate) fn camera_shown(project: &Project, device: &str) -> String {
    if device.is_empty() {
        project.camera.main_camera()
    } else {
        device.to_string()
    }
}

struct PollJob {
    id: String,
    src: Box<dyn FrameSource>,
    memo: Option<ambient_post::PostMemo>,
    pack: Option<lumap_core::style_pack::PackStyle>,
    room_light: Option<room_light::LightAdaptation>,
    kind: Option<SourceKind>,
    time: f64,
    look_size: Option<(u32, u32)>,
}

struct PollResult {
    id: String,
    src: Box<dyn FrameSource>,
    memo: Option<ambient_post::PostMemo>,
    frame: Option<Arc<Frame>>,
    look: Option<generator::LookPicture>,
    elapsed_ms: f32,
}

impl SourceCore {
    pub(crate) fn empty(backend: Arc<dyn CameraBackend>) -> Self {
        Self::new_core(backend, live_input::screens::runtime())
    }

    fn new_core(
        backend: Arc<dyn CameraBackend>,
        screens: Arc<live_input::screens::ScreenRuntime>,
    ) -> Self {
        Self {
            sources: HashMap::new(),
            time: 0.0,
            cameras: HashMap::new(),
            opened_kinds: HashMap::new(),
            backend,
            screens,
            source_ms: HashMap::new(),
            late_sources: Vec::new(),
            room_light: None,
            style_pack: None,
            source_style_overrides: HashMap::new(),
            pulse: AudioPulse::QUIET,
            song_place: None,
            hour: None,
            last_light_room: Arc::default(),
            light_room: crate::light_shapes::LightRoom::default(),
            bands: None,
            post_memo: HashMap::new(),
            video_tools: None,
            picture_hold: None,
            gpu_looks: false,
            look_sizes: HashMap::new(),
            rate_divisors: HashMap::new(),
            poll_seq: 0,
        }
    }

    pub(crate) fn mirror_shell(&self) -> Self {
        let mut s = Self::new_core(Arc::clone(&self.backend), Arc::clone(&self.screens));
        (s.time, s.room_light, s.style_pack) = (self.time, self.room_light, self.style_pack);
        (s.pulse, s.song_place, s.bands) = (self.pulse, self.song_place, self.bands);
        (s.hour, s.last_light_room) = (self.hour, Arc::clone(&self.last_light_room));
        s.light_room = self.light_room;
        s.gpu_looks = self.gpu_looks;
        s.look_sizes.clone_from(&self.look_sizes);
        s.rate_divisors.clone_from(&self.rate_divisors);
        s.poll_seq = self.poll_seq;
        s.cameras.clone_from(&self.cameras);
        s.opened_kinds.clone_from(&self.opened_kinds);
        s.source_ms.clone_from(&self.source_ms);
        s.source_style_overrides
            .clone_from(&self.source_style_overrides);
        s
    }

    pub(crate) fn drop_local(&mut self, id: &str, cache: &mut HashMap<String, Arc<Frame>>) {
        self.sources.remove(id);
        cache.remove(id);
        self.cameras.remove(id);
        self.screens.detach(id);
        self.opened_kinds.remove(id);
        self.source_ms.remove(id);
        self.late_sources.retain(|s| s != id);
        self.post_memo.remove(id);
        self.look_sizes.remove(id);
        self.rate_divisors.remove(id);
    }

    pub(crate) fn reload_diff(
        &mut self,
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
        cache: &mut HashMap<String, Arc<Frame>>,
    ) -> Vec<SourceError> {
        self.reload_diff_with(project, base_dir, cameras, cache, true)
    }

    pub(crate) fn reload_diff_with(
        &mut self,
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
        cache: &mut HashMap<String, Arc<Frame>>,
        background_video: bool,
    ) -> Vec<SourceError> {
        self.backend = Arc::clone(cameras);
        let stale: Vec<String> = self
            .opened_kinds
            .keys()
            .filter(|id| project.sources.iter().all(|s| &s.id != *id))
            .cloned()
            .collect();
        for id in &stale {
            self.drop_local(id, cache);
        }
        let mut errors = Vec::new();
        for s in &project.sources {
            let same_kind =
                self.opened_kinds.get(&s.id) == Some(&s.kind) && self.sources.contains_key(&s.id);
            let same_cam = match &s.kind {
                SourceKind::Camera { device } => {
                    self.cameras.get(&s.id).map(String::as_str)
                        == Some(camera_shown(project, device).as_str())
                }
                _ => true,
            };
            if same_kind && same_cam {
                continue;
            }
            self.opened_kinds.insert(s.id.clone(), s.kind.clone());
            self.source_ms.remove(&s.id);
            let late = background_video && crate::source_set_late::opens_late(&s.kind);
            if !late {
                cache.remove(&s.id);
            }
            if let SourceKind::Camera { device } = &s.kind {
                let dev: &str = &camera_shown(project, device);
                self.cameras.insert(s.id.clone(), dev.to_string());
                let src = live_input::camera::open_source_with(Arc::clone(cameras), dev);
                self.sources.insert(s.id.clone(), src);
                continue;
            }
            self.cameras.remove(&s.id);
            match &s.kind {
                SourceKind::Screen(share) => {
                    let s_id = &s.id;
                    let src = live_input::screens::open_source_with(
                        Arc::clone(&self.screens),
                        s_id,
                        share.clone(),
                    );
                    self.sources.insert(s.id.clone(), src);
                }
                // Films and pictures open on threads (keeping any previous frame in `cache`
                // until they deliver); a path that is not here is refused at once below.
                _ => match late
                    .then(|| self.open_late(s, base_dir))
                    .flatten()
                    .map_or_else(|| open_source_with(s, base_dir, cameras), Ok)
                {
                    Ok(src) => {
                        let src = self.mending(src, s, base_dir);
                        self.insert_configured(&s.id, src, project);
                    }
                    Err(e) => {
                        log::warn!(event = lumap_core::flight::SOURCE_FAILED, source = s.id.as_str(); "source {:?}: {e}", s.id);
                        // Its surface keeps the picture it had, if any: an error is told to
                        // the person at the computer, never shown on the wall.
                        let refused = self.refused(&e, s, base_dir);
                        self.sources.insert(s.id.clone(), refused);
                        errors.push(e);
                    }
                },
            }
        }
        errors
    }

    fn insert_configured(&mut self, id: &str, mut src: Box<dyn FrameSource>, project: &Project) {
        src.set_room_light(self.room_light);
        src.set_last_light_room(&self.last_light_room);
        src.set_light_room(self.light_room);
        src.set_shown_fit(crate::chosen_fit(project, id));
        src.set_shown_place(crate::shown_place(project, id));
        // A light opens as the light it is, never as one frame of its flat colour; and at once,
        // not at the next sync: until it is told, it is a plain solid, and a lamp that lights a
        // dark bedroom for a frame wakes whoever sleeps there.
        if crate::light_shapes::draws_a_picture(project, id) {
            src.configure_project(project);
            src.set_hour(self.hour);
        }
        self.sources.insert(id.to_string(), src);
    }

    fn record_ms(&mut self, id: &str, elapsed_ms: f32) {
        self.source_ms
            .entry(id.to_string())
            .and_modify(|prev| *prev = *prev * 0.8 + elapsed_ms * 0.2)
            .or_insert(elapsed_ms);
    }

    pub(crate) fn sync_one(
        id: &str,
        src: &mut Box<dyn FrameSource>,
        project: &Project,
        opened_kinds: &mut HashMap<String, SourceKind>,
        cache: &mut HashMap<String, Arc<Frame>>,
        time: f64,
    ) {
        let Some(s) = project.sources.iter().find(|s| s.id == id) else {
            return;
        };
        let kind_changed = opened_kinds.get(id) != Some(&s.kind);
        if kind_changed {
            opened_kinds.insert(id.to_string(), s.kind.clone());
        }
        if let Some(pb) = s.kind.playback() {
            src.set_playback(pb);
        }
        if kind_changed {
            src.configure(&s.kind);
        }
        // Configure project settings and shown place before drawing or caching so a sync that
        // brings both a new colour and a first light setting never caches a flat frame.
        let project_changed = src.configure_project_changed(project);
        let shaped = matches!(
            s.kind,
            SourceKind::Generator { .. }
                | SourceKind::TestPattern { .. }
                | SourceKind::Clock { .. }
                | SourceKind::Widget(_)
                | SourceKind::Solid { .. }
                | SourceKind::Pet(_)
        );
        let place_changed = if shaped {
            let fit_changed = matches!(s.kind, SourceKind::Generator { .. })
                && src.set_shown_fit(crate::chosen_fit(project, id));
            src.set_shown_place(crate::shown_place(project, id)) || fit_changed
        } else {
            false
        };
        if kind_changed {
            if matches!(s.kind, SourceKind::Spout { .. }) {
                cache.remove(id);
            }
            if !src.is_live() && src.buffer_error().is_none() {
                cache.remove(id);
                if let Some(frame) = src.frame(time) {
                    cache.insert(id.to_string(), frame);
                }
            }
        } else if (place_changed || project_changed) && !src.is_live() {
            if let Some(frame) = src.frame(time) {
                cache.insert(id.to_string(), frame);
            }
        }
    }

    pub(crate) fn sync(&mut self, project: &Project, cache: &mut HashMap<String, Arc<Frame>>) {
        for s in &project.sources {
            if let SourceKind::Camera { device } = &s.kind {
                let device: &str = &camera_shown(project, device);
                if self.cameras.get(&s.id).is_some_and(|shown| shown != device) {
                    self.cameras.insert(s.id.clone(), device.to_string());
                    self.sources.insert(
                        s.id.clone(),
                        live_input::camera::open_source_with(Arc::clone(&self.backend), device),
                    );
                }
                continue;
            }
            if let Some(src) = self.sources.get_mut(&s.id) {
                Self::sync_one(
                    &s.id,
                    src,
                    project,
                    &mut self.opened_kinds,
                    cache,
                    self.time,
                );
            }
        }
    }

    pub(crate) fn should_skip_for_rate(&self, id: &str, has_cached: bool) -> bool {
        if !has_cached {
            return false;
        }
        let divisor = self.rate_divisors.get(id).copied().unwrap_or(1);
        divisor > 1 && !self.poll_seq.is_multiple_of(u64::from(divisor))
    }

    pub(crate) fn look_size_for(&self, id: &str) -> Option<(u32, u32)> {
        self.gpu_looks.then(|| {
            self.look_sizes
                .get(id)
                .copied()
                .unwrap_or((generator::GENERATOR_SIZE, generator::GENERATOR_SIZE))
        })
    }

    pub(crate) fn poll_one_with_looks(
        &mut self,
        id: &str,
        cache: &mut HashMap<String, Arc<Frame>>,
        looks: &mut HashMap<String, generator::LookPicture>,
    ) {
        let look_size = self.look_size_for(id);
        let Some(src) = self.sources.get_mut(id) else {
            return;
        };
        if !src.is_live() && !src.rests() && cache.contains_key(id) {
            self.source_ms.remove(id);
            return;
        }
        let started = std::time::Instant::now();
        if let Some((w, h)) = look_size {
            if let Some(pic) = src.look_picture(self.time, w, h) {
                self.record_ms(id, started.elapsed().as_secs_f32() * 1000.0);
                looks.insert(id.to_string(), pic);
                return;
            }
        }
        looks.remove(id);
        if let Some(mut f) = src.frame(self.time) {
            let pack = self
                .source_style_overrides
                .get(id)
                .or(self.style_pack.as_ref());
            let memo = self.post_memo.entry(id.to_string()).or_default();
            f = ambient_post::post_process(
                self.opened_kinds.get(id),
                f,
                pack,
                self.room_light,
                self.time,
                memo,
            );
            // The style and the room light are part of what it costs to show.
            self.record_ms(id, started.elapsed().as_secs_f32() * 1000.0);
            cache.insert(id.to_string(), f);
        }
    }

    pub(crate) fn poll_shown_with_looks(
        &mut self,
        cache: &mut HashMap<String, Arc<Frame>>,
        looks: &mut HashMap<String, generator::LookPicture>,
        shown: impl Fn(&str) -> bool,
    ) {
        self.poll_seq = self.poll_seq.wrapping_add(1);
        let ids: Vec<String> = self.sources.keys().cloned().collect();
        let mut jobs = Vec::with_capacity(ids.len());
        let mut skipped_late = Vec::new();
        for id in ids {
            let is_shown = shown(&id);
            let look_size = self.look_size_for(&id);
            let has_cached = cache.contains_key(&id) || looks.contains_key(&id);
            if self.should_skip_for_rate(&id, has_cached) {
                if self.late_sources.iter().any(|late| late == &id) {
                    skipped_late.push(id);
                }
                continue;
            }
            let Some(src) = self.sources.get_mut(&id) else {
                continue;
            };
            if !src.is_live() && !src.rests() && cache.contains_key(&id) {
                self.source_ms.remove(&id);
                continue;
            }
            if src.rests() && has_cached && !is_shown {
                src.rest(self.time);
                self.source_ms.remove(&id);
                continue;
            }
            if let Some(src) = self.sources.remove(&id) {
                let memo = self.post_memo.remove(&id).flatten();
                let pack = self
                    .source_style_overrides
                    .get(&id)
                    .or(self.style_pack.as_ref())
                    .copied();
                let kind = self.opened_kinds.get(&id).cloned();
                jobs.push(PollJob {
                    id,
                    src,
                    memo,
                    pack,
                    room_light: self.room_light,
                    kind,
                    time: self.time,
                    look_size,
                });
            }
        }

        let results = pool::run_batch(jobs, run_poll_job);

        let mut late = skipped_late;
        for res in results {
            if (res.frame.is_some() || res.look.is_some()) && res.elapsed_ms > LATE_MS {
                late.push(res.id.clone());
            }
            self.sources.insert(res.id.clone(), res.src);
            self.post_memo.insert(res.id.clone(), res.memo);
            if let Some(pic) = res.look {
                self.record_ms(&res.id, res.elapsed_ms);
                looks.insert(res.id, pic);
            } else {
                looks.remove(&res.id);
                if let Some(f) = res.frame {
                    self.record_ms(&res.id, res.elapsed_ms);
                    cache.insert(res.id, f);
                }
            }
        }
        late.sort();
        late.dedup();
        self.late_sources = late;
    }
}

fn run_poll_job(mut job: PollJob) -> PollResult {
    let started = std::time::Instant::now();
    let look = job
        .look_size
        .and_then(|(w, h)| job.src.look_picture(job.time, w, h));
    let frame = if look.is_some() {
        None
    } else {
        job.src.frame(job.time).map(|f| {
            ambient_post::post_process(
                job.kind.as_ref(),
                f,
                job.pack.as_ref(),
                job.room_light,
                job.time,
                &mut job.memo,
            )
        })
    };
    let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
    PollResult {
        id: job.id,
        src: job.src,
        memo: job.memo,
        frame,
        look,
        elapsed_ms,
    }
}
