//! Project source registry and frame polling.

use crate::content_thread::{ContentCmd, ContentMirror, SyncStamp, TickRequest};
use crate::live_input::camera::CameraBackend;
use crate::{
    ambient_post, instep, live_input, open_source_with, pool, room_light, AudioPulse, Frame,
    FrameSource, ShowHour, SongPlace, SourceError, Standby,
};
use lumap_core::project::{Project, SourceKind};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// Core source-owning state shared between direct [`SourceSet`] execution and `lumap-content`.
pub(crate) struct SourceCore {
    pub sources: HashMap<String, Box<dyn FrameSource>>,
    pub time: f64,
    pub cameras: HashMap<String, String>,
    pub opened_kinds: HashMap<String, SourceKind>,
    pub backend: Arc<dyn CameraBackend>,
    pub screens: Arc<live_input::screens::ScreenRuntime>,
    pub source_ms: HashMap<String, f32>,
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
}

/// All of a project's sources, opened and ready to be polled each frame.
pub struct SourceSet {
    pub(crate) core: SourceCore,
    pub(crate) cache: HashMap<String, Arc<Frame>>,
    /// Each scanned projector's share of the room view, by output id (see
    /// [`SourceSet::set_room_mesh`]).
    pub(crate) room_meshes: HashMap<String, Arc<lumap_core::warp::WarpMesh>>,
    /// The computer's sound meter read without a widget, while the show asks for it (see
    /// [`SourceSet::listen_outside`]).
    pub(crate) outside: crate::now_playing::OutsideMeter,
    /// Optional background `lumap-content` thread owning `core` off the frame loop.
    pub(crate) content: Option<ContentMirror>,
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
}

struct PollResult {
    id: String,
    src: Box<dyn FrameSource>,
    memo: Option<ambient_post::PostMemo>,
    frame: Option<Arc<Frame>>,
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
        }
    }

    pub(crate) fn mirror_shell(&self) -> Self {
        let mut s = Self::new_core(Arc::clone(&self.backend), Arc::clone(&self.screens));
        (s.time, s.room_light, s.style_pack) = (self.time, self.room_light, self.style_pack);
        (s.pulse, s.song_place, s.bands) = (self.pulse, self.song_place, self.bands);
        (s.hour, s.last_light_room) = (self.hour, Arc::clone(&self.last_light_room));
        s.light_room = self.light_room;
        s.cameras.clone_from(&self.cameras);
        s.opened_kinds.clone_from(&self.opened_kinds);
        s.source_ms.clone_from(&self.source_ms);
        s.source_style_overrides
            .clone_from(&self.source_style_overrides);
        s
    }

    fn drop_local(&mut self, id: &str, cache: &mut HashMap<String, Arc<Frame>>) {
        self.sources.remove(id);
        cache.remove(id);
        self.cameras.remove(id);
        self.screens.detach(id);
        self.opened_kinds.remove(id);
        self.source_ms.remove(id);
        self.post_memo.remove(id);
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
        src.set_shown_place(crate::shown_place(project, id));
        src.set_place(id, crate::shown_round(project, id));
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
            if matches!(s.kind, SourceKind::Spout { .. }) {
                cache.remove(id);
            }
            if !src.is_live() && src.buffer_error().is_none() {
                cache.remove(id);
                if let Some(frame) = src.frame(time) {
                    cache.insert(id.to_string(), frame);
                }
            }
        }
        src.configure_project(project);
        src.set_place(id, crate::shown_round(project, id));
        let shaped = matches!(
            s.kind,
            SourceKind::Generator { .. }
                | SourceKind::TestPattern { .. }
                | SourceKind::Clock { .. }
                | SourceKind::Widget(_)
                | SourceKind::Solid { .. }
                | SourceKind::Pet(_)
        );
        if shaped && src.set_shown_place(crate::shown_place(project, id)) && !src.is_live() {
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

    pub(crate) fn poll_one(&mut self, id: &str, cache: &mut HashMap<String, Arc<Frame>>) {
        let Some(src) = self.sources.get_mut(id) else {
            return;
        };
        if !src.is_live() && !src.rests() && cache.contains_key(id) {
            self.source_ms.remove(id);
            return;
        }
        let started = std::time::Instant::now();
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

    pub(crate) fn poll_shown(
        &mut self,
        cache: &mut HashMap<String, Arc<Frame>>,
        shown: impl Fn(&str) -> bool,
    ) {
        let ids: Vec<String> = self.sources.keys().cloned().collect();
        let mut jobs = Vec::with_capacity(ids.len());
        for id in ids {
            let is_shown = shown(&id);
            let Some(src) = self.sources.get_mut(&id) else {
                continue;
            };
            if !src.is_live() && !src.rests() && cache.contains_key(&id) {
                self.source_ms.remove(&id);
                continue;
            }
            if src.rests() && cache.contains_key(&id) && !is_shown {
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
                });
            }
        }

        let results = pool::run_batch(jobs, |mut job| {
            let started = std::time::Instant::now();
            let frame = job.src.frame(job.time).map(|f| {
                ambient_post::post_process(
                    job.kind.as_ref(),
                    f,
                    job.pack.as_ref(),
                    job.room_light,
                    job.time,
                    &mut job.memo,
                )
            });
            let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
            PollResult {
                id: job.id,
                src: job.src,
                memo: job.memo,
                frame,
                elapsed_ms,
            }
        });

        for res in results {
            self.sources.insert(res.id.clone(), res.src);
            self.post_memo.insert(res.id.clone(), res.memo);
            if let Some(f) = res.frame {
                self.record_ms(&res.id, res.elapsed_ms);
                cache.insert(res.id, f);
            }
        }
    }
}

impl SourceSet {
    /// Opens every source in the project. Sources that fail to open are reported and give no
    /// picture, so their surfaces are not drawn and the show keeps running (see
    /// [`SourceSet::trouble`]).
    pub fn open(project: &Project, base_dir: &Path) -> (Self, Vec<SourceError>) {
        Self::open_with(project, base_dir, &live_input::camera::backend())
    }

    /// [`SourceSet::open`] with cameras reached through `cameras` instead of the platform's own.
    pub fn open_with(
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> (Self, Vec<SourceError>) {
        Self::open_with_screens(project, base_dir, cameras, &live_input::screens::runtime())
    }

    /// [`SourceSet::open_with`] using a caller-supplied [`live_input::screens::ScreenRuntime`].
    pub fn open_with_screens(
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
        screens: &Arc<live_input::screens::ScreenRuntime>,
    ) -> (Self, Vec<SourceError>) {
        let mut core = SourceCore::empty(Arc::clone(cameras));
        core.screens = Arc::clone(screens);
        let mut cache = HashMap::new();
        let errors = core.reload_diff_with(project, base_dir, cameras, &mut cache, false);
        (
            Self {
                core,
                cache,
                room_meshes: HashMap::new(),
                outside: crate::now_playing::OutsideMeter::default(),
                content: None,
            },
            errors,
        )
    }

    /// Moves source drawing onto a dedicated `lumap-content` thread so [`Self::poll`] and
    /// [`Self::poll_shown`] never stall the frame loop. Idempotent.
    pub fn enable_content_thread(&mut self) {
        if self.content.is_some() {
            return;
        }
        let shell = self.core.mirror_shell();
        let moved = std::mem::replace(&mut self.core, shell);
        self.content = Some(ContentMirror::start(moved, self.cache.clone()));
    }

    /// True when content is drawn on the dedicated `lumap-content` thread.
    #[must_use]
    pub fn content_thread_enabled(&self) -> bool {
        self.content.is_some()
    }

    /// True when the background content thread is still drawing or has an unread snapshot.
    #[must_use]
    pub fn has_pending_content(&self) -> bool {
        self.content
            .as_ref()
            .is_some_and(ContentMirror::has_pending_work)
    }

    /// Sources that were still drawing past the last batch deadline on `lumap-content`.
    #[must_use]
    pub fn late_sources(&self) -> &[String] {
        self.content
            .as_ref()
            .map_or(&[], |c| c.state.late_sources.as_slice())
    }

    /// Drains any asynchronous source-open errors reported by the background content thread.
    pub fn take_open_errors(&mut self) -> Vec<SourceError> {
        self.content
            .as_mut()
            .map_or_else(Vec::new, ContentMirror::take_errors)
    }

    fn disable_content_thread(&mut self) {
        if let Some(c) = self.content.take() {
            if let Some((mut core, cache)) = c.extract() {
                core.time = self.core.time;
                self.core = core;
                self.cache = cache;
            }
        }
    }

    fn tick_request(&self, shown: Option<HashSet<String>>) -> TickRequest {
        TickRequest {
            time: self.core.time,
            shown,
            pulse: self.core.pulse,
            song_place: self.core.song_place,
            hour: self.core.hour,
            last_light_room: Arc::clone(&self.core.last_light_room),
            light_room: self.core.light_room,
            bands: self.core.bands,
            room_light: self.core.room_light,
            style_pack: self.core.style_pack,
            source_style_overrides: self.core.source_style_overrides.clone(),
            look_epoch: self.content.as_ref().map_or(0, |c| c.min_global_epoch),
        }
    }

    /// Shared screen-capture runtime for this source set.
    #[must_use]
    pub fn screens(&self) -> &Arc<live_input::screens::ScreenRuntime> {
        &self.core.screens
    }

    /// Removes a source and its cached frame, timing stats, and camera binding.
    pub fn remove(&mut self, id: &str) {
        self.core.drop_local(id, &mut self.cache);
        if let Some(c) = &mut self.content {
            c.forget_source(id);
            let epoch = c.bump_epoch();
            c.min_source_epoch.insert(id.to_string(), epoch);
            let id = id.to_string();
            c.send_cmd(ContentCmd::Remove { id, epoch });
        }
    }

    /// Incrementally updates this [`SourceSet`] to match `project`, keeping unchanged open sources.
    pub fn reload_diff(
        &mut self,
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> Vec<SourceError> {
        self.core.backend = Arc::clone(cameras);
        if let Some(c) = &mut self.content {
            let epoch = c.prepare_reload(project, &mut self.core, &mut self.cache);
            c.send_cmd(ContentCmd::Reload {
                project: Box::new(project.clone()),
                base_dir: base_dir.to_path_buf(),
                cameras: Arc::clone(cameras),
                epoch,
            });
            return Vec::new();
        }
        self.core
            .reload_diff(project, base_dir, cameras, &mut self.cache)
    }

    /// Takes over from `old`, the set this one replaces, every camera source this set shows the
    /// same way (same source id, same camera).
    pub fn keep_cameras(&mut self, old: &mut Self) {
        if old.content.is_some() {
            old.disable_content_thread();
        }
        let self_threaded = self.content.is_some();
        if self_threaded {
            self.disable_content_thread();
        }
        for (id, device) in &self.core.cameras {
            if old.core.cameras.get(id) != Some(device) {
                continue;
            }
            if let Some(source) = old.core.sources.remove(id) {
                old.core.cameras.remove(id);
                self.core.sources.insert(id.clone(), source);
                if let Some(frame) = old.cache.remove(id) {
                    self.cache.insert(id.clone(), frame);
                }
            }
        }
        if self_threaded {
            self.enable_content_thread();
        }
    }

    /// Why a source shows a stand-in instead of its own picture.
    pub fn standby(&self, id: &str) -> Option<Standby> {
        if let Some(c) = &self.content {
            c.state.standby_map.get(id).cloned()
        } else {
            self.core.sources.get(id).and_then(|s| s.standby())
        }
    }

    /// How late a source's picture is, in seconds (see [`FrameSource::behind`]).
    pub fn behind(&self, id: &str) -> f64 {
        if let Some(c) = &self.content {
            c.state.behind_map.get(id).copied().unwrap_or(0.0)
        } else {
            self.core.sources.get(id).map_or(0.0, |s| s.behind())
        }
    }

    /// Sources whose picture is more than [`instep::LATE`] seconds behind their clock.
    #[must_use]
    pub fn lagging_videos(&self) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = if let Some(c) = &self.content {
            c.state
                .behind_map
                .iter()
                .filter(|&(_, &behind)| behind > instep::LATE)
                .map(|(id, &behind)| (id.clone(), behind))
                .collect()
        } else {
            self.core
                .sources
                .iter()
                .filter_map(|(id, src)| {
                    let behind = src.behind();
                    (behind > instep::LATE).then(|| (id.clone(), behind))
                })
                .collect()
        };
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Moves a source's playhead (see [`FrameSource::seek`]).
    pub fn seek(&mut self, id: &str, seconds: f64) -> Option<f64> {
        if !seconds.is_finite() {
            return None;
        }
        if let Some(c) = &mut self.content {
            c.send_cmd(ContentCmd::Seek {
                id: id.to_string(),
                seconds,
            });
            if let Some((pos, dur)) = c.state.playhead_map.get_mut(id) {
                let max_pos = dur.map_or(f64::MAX, |d| (d - 1e-6).max(0.0));
                let clamped = seconds.clamp(0.0, max_pos);
                *pos = clamped;
                return Some(clamped);
            }
            return None;
        }
        self.core.sources.get_mut(id)?.seek(seconds)
    }

    /// A source's playhead and length, in seconds (see [`FrameSource::playhead`]).
    pub fn playhead(&self, id: &str) -> Option<(f64, Option<f64>)> {
        if let Some(c) = &self.content {
            c.state.playhead_map.get(id).copied()
        } else {
            self.core.sources.get(id)?.playhead()
        }
    }

    /// Sets the frame-clock time (seconds) that the next poll renders at.
    pub fn set_time(&mut self, t: f64) {
        self.core.time = t;
    }

    /// Frame-clock time of the last poll.
    pub fn time(&self) -> f64 {
        self.core.time
    }

    /// Polls every source once; call at the start of each rendered frame.
    pub fn poll(&mut self) {
        self.poll_shown(|_| true);
    }

    fn shown_set(&self, shown: impl Fn(&str) -> bool) -> HashSet<String> {
        self.content
            .as_ref()
            .map(|c| {
                c.state
                    .known_ids
                    .iter()
                    .filter(|id| shown(id))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Polls the sources `shown` says are on show, and every source that has to be kept going.
    pub fn poll_shown(&mut self, shown: impl Fn(&str) -> bool) {
        if self.content.is_some() {
            let req = self.tick_request(Some(self.shown_set(shown)));
            if let Some(c) = &mut self.content {
                c.drain(&mut self.core, &mut self.cache);
                // An empty tick publishes an unread snapshot, which schedules another
                // frame even when the project has no content to draw.
                if !c.state.known_ids.is_empty() {
                    c.post_tick(req);
                }
            }
            return;
        }
        self.core.poll_shown(&mut self.cache, shown);
    }

    /// Synchronous waiting poll of all sources at [`Self::time`] for tests, headless renders, and
    /// optical captures that need this exact time.
    pub fn poll_now(&mut self) {
        self.poll_shown_now(|_| true);
    }

    /// Synchronous waiting variant of [`Self::poll_shown`] for callers that need frames at this
    /// exact time.
    pub fn poll_shown_now(&mut self, shown: impl Fn(&str) -> bool) {
        if self.content.is_some() {
            let req = self.tick_request(Some(self.shown_set(shown)));
            let snap = self.content.as_ref().and_then(|c| c.poll_now(req, None));
            if let (Some(snap), Some(c)) = (snap, &mut self.content) {
                c.apply_snapshot(snap, &mut self.core, &mut self.cache);
            }
            return;
        }
        self.core.poll_shown(&mut self.cache, shown);
    }

    /// Polls a single named source in place without touching unrelated sources.
    pub fn poll_one(&mut self, id: &str) {
        if let Some(c) = &self.content {
            if c.state.known_ids.contains(id) {
                let req = self.tick_request(None);
                let snap = c.poll_now(req, Some(id.to_string()));
                if let (Some(snap), Some(c)) = (snap, &mut self.content) {
                    c.apply_snapshot(snap, &mut self.core, &mut self.cache);
                }
            }
            return;
        }
        self.core.poll_one(id, &mut self.cache);
    }

    /// Removes a runtime source and clears its cached frame/timing state.
    pub fn remove_source(&mut self, id: &str) -> bool {
        let existed = if let Some(c) = &self.content {
            c.state.known_ids.contains(id)
        } else {
            self.core.sources.contains_key(id)
        };
        self.remove(id);
        existed
    }

    /// Returns the heaviest polled sources `(id, ms_per_frame)` sorted slowest-first.
    #[must_use]
    pub fn heaviest_sources(&self, limit: usize) -> Vec<(&str, f32)> {
        let mut ranked: Vec<(&str, f32)> = self
            .core
            .source_ms
            .iter()
            .filter_map(|(id, &ms)| (ms >= 0.5).then_some((id.as_str(), ms)))
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        ranked.truncate(limit);
        ranked
    }

    /// Advances the clock to `t` and polls.
    pub fn poll_at(&mut self, t: f64) {
        self.set_time(t);
        self.poll();
    }

    /// Pushes the project's current transport and generator settings into every live source.
    pub fn sync(&mut self, project: &Project) {
        if let Some(c) = &mut self.content {
            let stamp = SyncStamp::of(project);
            if c.last_sync.as_ref() == Some(&stamp) {
                return;
            }
            c.last_sync = Some(stamp);
            let epoch = c.prepare_sync(project, &mut self.core, &mut self.cache);
            c.send_cmd(ContentCmd::SyncProject {
                project: Box::new(project.clone()),
                epoch,
            });
            return;
        }
        self.core.sync(project, &mut self.cache);
    }

    /// Latest frame for a source id, if it has produced one.
    pub fn frame(&self, id: &str) -> Option<&Arc<Frame>> {
        self.cache.get(id)
    }

    /// Ids of sources that change over time.
    pub fn live_ids(&self) -> Vec<String> {
        if let Some(c) = &self.content {
            c.state.live_ids.iter().cloned().collect()
        } else {
            self.core
                .sources
                .iter()
                .filter(|(_, s)| s.is_live())
                .map(|(id, _)| id.clone())
                .collect()
        }
    }

    /// Zero-allocation check for whether any open source changes over time.
    #[must_use]
    pub fn has_live(&self) -> bool {
        if let Some(c) = &self.content {
            !c.state.live_ids.is_empty()
        } else {
            self.core.sources.values().any(|s| s.is_live())
        }
    }

    /// True when the source changes over time by itself (a film, a camera, a generator).
    #[must_use]
    pub fn is_live(&self, id: &str) -> bool {
        if let Some(c) = &self.content {
            c.state.live_ids.contains(id)
        } else {
            self.core.sources.get(id).is_some_and(|s| s.is_live())
        }
    }

    /// True when the source exists in this set.
    pub fn contains(&self, id: &str) -> bool {
        if let Some(c) = &self.content {
            c.state.known_ids.contains(id)
        } else {
            self.core.sources.contains_key(id)
        }
    }

    /// Replaces or adds a source at runtime (used by the editor when a source is edited).
    pub fn insert(&mut self, id: String, mut source: Box<dyn FrameSource>) {
        self.cache.remove(&id);
        self.core.cameras.remove(&id);
        self.core.source_ms.remove(&id);
        source.set_room_light(self.core.room_light);
        source.set_audio_pulse(self.core.pulse);
        source.set_song_place(self.core.song_place);
        source.set_hour(self.core.hour);
        source.set_last_light_room(&self.core.last_light_room);
        source.set_light_room(self.core.light_room);
        source.set_audio_bands(self.core.bands);
        if let Some(c) = &mut self.content {
            c.forget_source(&id);
            let epoch = c.bump_epoch();
            c.state.known_ids.insert(id.clone());
            if source.is_live() {
                c.state.live_ids.insert(id.clone());
            }
            c.min_source_epoch.insert(id.clone(), epoch);
            c.send_cmd(ContentCmd::Insert { id, source, epoch });
        } else {
            self.core.sources.insert(id, source);
        }
    }

    /// Tells every source what the music is doing this frame, before it is polled.
    pub fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        let pulse = pulse.clamped();
        self.core.pulse = pulse;
        for src in self.core.sources.values_mut() {
            src.set_audio_pulse(pulse);
        }
    }

    /// Tells every source where the song that is heard is, in beats, before it is polled.
    pub fn set_song_place(&mut self, place: Option<SongPlace>) {
        self.core.song_place = place;
        for src in self.core.sources.values_mut() {
            src.set_song_place(place);
        }
    }

    /// Tells every source what time it is in the show, before it is polled.
    pub fn set_hour(&mut self, hour: Option<ShowHour>) {
        self.core.hour = hour;
        for src in self.core.sources.values_mut() {
            src.set_hour(hour);
        }
    }

    /// Where the song was at the last [`SourceSet::set_song_place`].
    #[must_use]
    pub fn song_place(&self) -> Option<SongPlace> {
        self.core.song_place
    }

    /// Tells every source how loud each frequency band of the music is this frame.
    pub fn set_audio_bands(&mut self, bands: Option<crate::bands::Bands>) {
        let bands = bands.map(|b| {
            b.map(|v| {
                if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
        });
        self.core.bands = bands;
        for src in self.core.sources.values_mut() {
            src.set_audio_bands(bands);
        }
    }

    /// How loud the computer's sound output is as the operating system meters it.
    #[must_use]
    pub fn outside_peak(&self) -> Option<f32> {
        if let Some(c) = &self.content {
            c.state.outside_peak_val
        } else {
            self.core
                .sources
                .values()
                .filter_map(|s| s.outside_peak())
                .reduce(f32::max)
        }
    }

    /// What the music was doing at the last [`SourceSet::set_audio_pulse`].
    #[must_use]
    pub fn audio_pulse(&self) -> AudioPulse {
        self.core.pulse
    }

    /// Sets the active room-light adaptation across clocks and ambient widgets (`None` disables).
    pub fn set_room_light(&mut self, adapt: Option<room_light::LightAdaptation>) {
        let adapt = adapt.filter(|a| !a.is_neutral());
        if self.core.room_light == adapt {
            return;
        }
        self.core.room_light = adapt;
        if let Some(c) = &mut self.content {
            // What is on the wall stays until the thread has drawn it in the new light.
            c.min_global_epoch = c.bump_epoch();
        } else {
            for src in self.core.sources.values_mut() {
                src.set_room_light(adapt);
            }
            self.core.forget_pictures(&mut self.cache);
        }
    }

    /// Sets the active ambient style pack and invalidates cached widgets.
    pub fn set_style_pack(
        &mut self,
        pack: Option<lumap_core::style_pack::PackStyle>,
        overrides: HashMap<String, lumap_core::style_pack::PackStyle>,
    ) {
        if self.core.style_pack == pack && self.core.source_style_overrides == overrides {
            return;
        }
        self.core.style_pack = pack;
        self.core.source_style_overrides = overrides;
        if let Some(c) = &mut self.content {
            c.min_global_epoch = c.bump_epoch();
            return;
        }
        let widget_ids: Vec<String> = self
            .core
            .opened_kinds
            .iter()
            .filter(|(_, kind)| ambient_post::restyled(kind))
            .map(|(id, _)| id.clone())
            .collect();
        for id in widget_ids {
            self.cache.remove(&id);
        }
    }
}

/// The editor's own sign for content that cannot be shown: an unmistakable magenta/black
/// checker, for a tile or a preview on the computer's screen. No source ever gives it, so it
/// never reaches a projector.
pub fn missing_frame() -> Frame {
    Frame::from_fn(64, 64, |x, y| {
        if ((x / 8) + (y / 8)) % 2 == 0 {
            [255, 0, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}
