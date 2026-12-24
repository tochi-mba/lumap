//! Background content-drawing thread decoupling slow frame drawing from the editor frame loop.
//!
//! When enabled on a [`crate::SourceSet`], `ContentMirror` moves the live [`FrameSource`] objects
//! onto a dedicated `lumap-content` thread with its own small worker pool so a slow look or file
//! open slows only itself and never stalls other looks or the frame loop.

use crate::live_input::camera::CameraBackend;
use crate::source_set::{camera_shown, SourceCore};
#[path = "content_thread_meta.rs"]
mod meta;
use crate::{
    ambient_post, room_light, solid_soft, AudioPulse, Frame, FrameSource, ShowHour, SongPlace,
    SourceError, Standby,
};
use lumap_core::illusion::IllusionViewpoint;
use lumap_core::last_light::LastLightConfig;
use lumap_core::project::{Output, Project, Source, SourceKind, Surface};
use lumap_core::sun::SunLocation;
use meta::SourceMeta;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const BATCH_COALESCE: Duration = Duration::from_millis(8);

fn lock_unpoison<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wait_unpoison<'a, T>(cv: &Condvar, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(g).unwrap_or_else(PoisonError::into_inner)
}

fn send_reply<T>(reply: &(Mutex<Option<T>>, Condvar), val: T) {
    *lock_unpoison(&reply.0) = Some(val);
    reply.1.notify_one();
}

#[derive(Clone, PartialEq)]
pub(crate) struct SyncStamp {
    camera_device: String,
    sources: Vec<Source>,
    surfaces: Vec<Surface>,
    outputs: Vec<Output>,
    viewpoints: Vec<IllusionViewpoint>,
    location: Option<SunLocation>,
    /// Which sources are a Last Light, and its settings: both kept beside the show's own fields.
    last_light: Option<(Vec<bool>, LastLightConfig)>,
    borrow: [Option<serde_json::Value>; 2],
    extra: lumap_core::lamps::ExtraTable,
    night: Option<f32>,
}

impl SyncStamp {
    pub(crate) fn of(project: &Project) -> Self {
        Self {
            camera_device: project.camera.main_camera(),
            sources: project.sources.clone(),
            surfaces: project.surfaces.clone(),
            outputs: project.outputs.clone(),
            viewpoints: project.viewpoints.clone(),
            location: project.ambient.location,
            last_light: last_light_of(project),
            borrow: crate::borrow_colour_src::stamp(project),
            extra: crate::light_shapes::drawn_from_extra(project),
            night: crate::light_shapes::project_night(project),
        }
    }
}

fn last_light_of(project: &Project) -> Option<(Vec<bool>, LastLightConfig)> {
    let is = |s: &Source| crate::last_light_src::is_last_light_source(project, &s.id);
    let which: Vec<bool> = project.sources.iter().map(is).collect();
    let config = || LastLightConfig::from_project_extra(project);
    which.contains(&true).then(|| (which, config()))
}

#[derive(Clone)]
pub(crate) struct TickRequest {
    pub time: f64,
    pub shown: Option<HashSet<String>>,
    pub pulse: AudioPulse,
    pub song_place: Option<SongPlace>,
    pub hour: Option<ShowHour>,
    pub last_light_room: Arc<crate::last_light_src::LastLightRoom>,
    pub light_room: crate::light_shapes::LightRoom,
    pub bands: Option<crate::bands::Bands>,
    pub room_light: Option<room_light::LightAdaptation>,
    pub style_pack: Option<lumap_core::style_pack::PackStyle>,
    pub source_style_overrides: HashMap<String, lumap_core::style_pack::PackStyle>,
    pub look_epoch: u64, // of this light and style: no picture drawn before them is shown
}

#[derive(Default)]
pub(crate) struct MirrorState {
    pub known_ids: HashSet<String>,
    pub live_ids: HashSet<String>,
    pub behind_map: HashMap<String, f64>,
    pub standby_map: HashMap<String, Standby>,
    pub playhead_map: HashMap<String, (f64, Option<f64>)>,
    pub outside_peak_val: Option<f32>,
    pub late_sources: Vec<String>,
    pub buffering_ids: HashSet<String>,
    pub error_map: HashMap<String, String>,
}

pub(crate) struct ContentSnapshot {
    pub frames: HashMap<String, Arc<Frame>>,
    pub source_ms: HashMap<String, f32>,
    pub opened_kinds: HashMap<String, SourceKind>,
    pub cameras: HashMap<String, String>,
    pub state: MirrorState,
    pub applied_epoch: u64,
}

type ReplySlot<T> = Arc<(Mutex<Option<T>>, Condvar)>;

pub(crate) enum ContentCmd {
    Insert {
        id: String,
        source: Box<dyn FrameSource>,
        epoch: u64,
    },
    Remove {
        id: String,
        epoch: u64,
    },
    SyncProject {
        project: Box<Project>,
        epoch: u64,
    },
    Reload {
        project: Box<Project>,
        base_dir: PathBuf,
        cameras: Arc<dyn CameraBackend>,
        epoch: u64,
    },
    Seek {
        id: String,
        seconds: f64,
    },
    PollNow {
        req: Box<TickRequest>,
        only: Option<String>,
        reply: ReplySlot<ContentSnapshot>,
    },
    Extract {
        reply: ReplySlot<(SourceCore, HashMap<String, Arc<Frame>>)>,
    },
    Shutdown,
}

impl ContentCmd {
    fn is_urgent(&self) -> bool {
        matches!(
            self,
            Self::Shutdown | Self::PollNow { .. } | Self::Extract { .. }
        )
    }
}

struct WorkerResult {
    job_id: u64,
    id: String,
    src: Box<dyn FrameSource>,
    memo: Option<ambient_post::PostMemo>,
    frame: Option<Arc<Frame>>,
    elapsed_ms: f32,
}

struct InFlightMeta {
    id: String,
    batch: u64,
    pending_remove: bool,
    pending_sync: bool,
    pending_seek: Option<f64>,
    meta: SourceMeta,
}

struct Inbox {
    pending_tick: Option<TickRequest>,
    cmds: VecDeque<ContentCmd>,
    done_q: VecDeque<WorkerResult>,
}

struct JobQueue {
    jobs: VecDeque<Box<dyn FnOnce() + Send>>,
    shutdown: bool,
}

struct Shared {
    inbox: Mutex<Inbox>,
    wake: Condvar,
    latest: Mutex<Option<ContentSnapshot>>,
    errors: Mutex<Vec<SourceError>>,
    in_flight_count: AtomicUsize,
    unread_snapshot: AtomicBool,
    job_q: Mutex<JobQueue>,
    job_wake: Condvar,
}

/// App-side mirror + handle to the `lumap-content` background thread.
pub(crate) struct ContentMirror {
    shared: Arc<Shared>,
    handle: Option<std::thread::JoinHandle<()>>,
    pub state: MirrorState,
    pub open_errors: Vec<SourceError>,
    pub local_epoch: u64,
    pub min_global_epoch: u64,
    pub min_source_epoch: HashMap<String, u64>,
    pub last_sync: Option<SyncStamp>,
}

impl ContentMirror {
    pub(crate) fn start(core: SourceCore, cache: HashMap<String, Arc<Frame>>) -> Self {
        let mut state = MirrorState::default();
        for (id, s) in &core.sources {
            SourceMeta::of(&**s).record_into(&mut state, id);
        }

        let shared = Arc::new(Shared {
            inbox: Mutex::new(Inbox {
                pending_tick: None,
                cmds: VecDeque::new(),
                done_q: VecDeque::new(),
            }),
            wake: Condvar::new(),
            latest: Mutex::new(None),
            errors: Mutex::new(Vec::new()),
            in_flight_count: AtomicUsize::new(0),
            unread_snapshot: AtomicBool::new(false),
            job_q: Mutex::new(JobQueue {
                jobs: VecDeque::new(),
                shutdown: false,
            }),
            job_wake: Condvar::new(),
        });
        let cores = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        for i in 0..cores.clamp(2, 4) {
            let s = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name(format!("lumap-content-w-{i}"))
                .spawn(move || run_sub_worker(&s));
        }
        let s = Arc::clone(&shared);
        let handle = std::thread::Builder::new()
            .name("lumap-content".into())
            .spawn(move || run_worker(&s, core, cache))
            .ok();

        Self {
            shared,
            handle,
            state,
            open_errors: Vec::new(),
            local_epoch: 0,
            min_global_epoch: 0,
            min_source_epoch: HashMap::new(),
            last_sync: None,
        }
    }

    pub(crate) fn bump_epoch(&mut self) -> u64 {
        self.local_epoch += 1;
        self.local_epoch
    }

    pub(crate) fn forget_source(&mut self, id: &str) {
        self.state.known_ids.remove(id);
        self.state.live_ids.remove(id);
        self.state.behind_map.remove(id);
        self.state.standby_map.remove(id);
        self.state.playhead_map.remove(id);
        self.state.buffering_ids.remove(id);
        self.state.error_map.remove(id);
    }

    pub(crate) fn prepare_reload(
        &mut self,
        project: &Project,
        core: &mut SourceCore,
        cache: &mut HashMap<String, Arc<Frame>>,
    ) -> u64 {
        let epoch = self.bump_epoch();
        let stale: Vec<String> = core
            .opened_kinds
            .keys()
            .filter(|id| project.sources.iter().all(|s| &s.id != *id))
            .cloned()
            .collect();
        for id in stale {
            self.min_source_epoch.insert(id.clone(), epoch);
            cache.remove(&id);
            core.cameras.remove(&id);
            core.opened_kinds.remove(&id);
            core.source_ms.remove(&id);
            self.forget_source(&id);
        }
        for s in &project.sources {
            self.state.known_ids.insert(s.id.clone());
            let changed = if let SourceKind::Camera { device } = &s.kind {
                let dev: &str = &camera_shown(project, device);
                let diff = core.opened_kinds.get(&s.id) != Some(&s.kind)
                    || core.cameras.get(&s.id).map(String::as_str) != Some(dev);
                if diff {
                    core.cameras.insert(s.id.clone(), dev.to_string());
                    self.state.live_ids.insert(s.id.clone());
                }
                diff
            } else {
                let diff = core.opened_kinds.get(&s.id) != Some(&s.kind);
                if diff {
                    core.cameras.remove(&s.id);
                }
                diff
            };
            if changed {
                self.min_source_epoch.insert(s.id.clone(), epoch);
                core.opened_kinds.insert(s.id.clone(), s.kind.clone());
                // A film or a picture opens on a thread: until it arrives, and if it never
                // does, its surface keeps what it showed.
                if !crate::source_set_late::opens_late(&s.kind) {
                    cache.remove(&s.id);
                }
                core.source_ms.remove(&s.id);
            }
        }
        self.last_sync = Some(SyncStamp::of(project));
        epoch
    }

    pub(crate) fn prepare_sync(
        &mut self,
        project: &Project,
        core: &mut SourceCore,
        cache: &mut HashMap<String, Arc<Frame>>,
    ) -> u64 {
        let epoch = self.bump_epoch();
        for s in &project.sources {
            if let SourceKind::Camera { device } = &s.kind {
                let dev: &str = &camera_shown(project, device);
                if core.cameras.get(&s.id).is_some_and(|shown| shown != dev) {
                    core.cameras.insert(s.id.clone(), dev.to_string());
                    self.min_source_epoch.insert(s.id.clone(), epoch);
                }
                continue;
            }
            if core.opened_kinds.get(&s.id) != Some(&s.kind) {
                core.opened_kinds.insert(s.id.clone(), s.kind.clone());
                if matches!(s.kind, SourceKind::Spout { .. }) {
                    cache.remove(&s.id);
                    self.min_source_epoch.insert(s.id.clone(), epoch);
                }
                match &s.kind {
                    SourceKind::Solid { color } if solid_soft::is_flat(project, &s.id) => {
                        let col = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                        cache.insert(s.id.clone(), Arc::new(Frame::solid(16, 16, col)));
                        self.min_source_epoch.insert(s.id.clone(), epoch);
                    }
                    SourceKind::TestPattern { pattern } => {
                        let (w, h) = crate::PATTERN_SIZE;
                        cache.insert(
                            s.id.clone(),
                            Arc::new(crate::pattern::generate(*pattern, w, h)),
                        );
                        self.min_source_epoch.insert(s.id.clone(), epoch);
                    }
                    _ => {}
                }
            }
        }
        epoch
    }

    pub(crate) fn apply_snapshot(
        &mut self,
        snap: ContentSnapshot,
        core: &mut SourceCore,
        cache: &mut HashMap<String, Arc<Frame>>,
    ) {
        if snap.applied_epoch >= self.min_global_epoch {
            for (id, frame) in snap.frames {
                if self
                    .min_source_epoch
                    .get(&id)
                    .is_some_and(|&req| snap.applied_epoch < req)
                {
                    continue;
                }
                cache.insert(id, frame);
            }
            cache.retain(|id, _| {
                snap.state.known_ids.contains(id)
                    || self
                        .min_source_epoch
                        .get(id)
                        .is_some_and(|&req| snap.applied_epoch < req)
            });
        }
        core.source_ms = snap.source_ms;
        core.opened_kinds = snap.opened_kinds;
        core.cameras = snap.cameras;
        self.state = snap.state;
        self.min_source_epoch
            .retain(|_, req| snap.applied_epoch < *req);
    }

    pub(crate) fn drain(&mut self, core: &mut SourceCore, cache: &mut HashMap<String, Arc<Frame>>) {
        self.open_errors
            .append(&mut lock_unpoison(&self.shared.errors));
        self.shared.unread_snapshot.store(false, Ordering::Release);
        let snap = lock_unpoison(&self.shared.latest).take();
        if let Some(snap) = snap {
            self.apply_snapshot(snap, core, cache);
        }
    }

    pub(crate) fn post_tick(&self, req: TickRequest) {
        lock_unpoison(&self.shared.inbox).pending_tick = Some(req);
        self.shared.wake.notify_one();
    }

    pub(crate) fn send_cmd(&self, cmd: ContentCmd) {
        lock_unpoison(&self.shared.inbox).cmds.push_back(cmd);
        self.shared.wake.notify_one();
    }

    pub(crate) fn poll_now(
        &self,
        req: TickRequest,
        only: Option<String>,
    ) -> Option<ContentSnapshot> {
        self.handle.as_ref()?;
        let reply = Arc::new((Mutex::new(None), Condvar::new()));
        self.send_cmd(ContentCmd::PollNow {
            req: Box::new(req),
            only,
            reply: Arc::clone(&reply),
        });
        wait_reply(&reply)
    }

    pub(crate) fn take_errors(&mut self) -> Vec<SourceError> {
        self.open_errors
            .append(&mut lock_unpoison(&self.shared.errors));
        std::mem::take(&mut self.open_errors)
    }

    pub(crate) fn has_pending_work(&self) -> bool {
        if self.shared.in_flight_count.load(Ordering::Acquire) > 0
            || self.shared.unread_snapshot.load(Ordering::Acquire)
        {
            return true;
        }
        let inbox = lock_unpoison(&self.shared.inbox);
        inbox.pending_tick.is_some() || !inbox.cmds.is_empty() || !inbox.done_q.is_empty()
    }

    pub(crate) fn extract(mut self) -> Option<(SourceCore, HashMap<String, Arc<Frame>>)> {
        let handle = self.handle.take()?;
        let reply = Arc::new((Mutex::new(None), Condvar::new()));
        self.send_cmd(ContentCmd::Extract {
            reply: Arc::clone(&reply),
        });
        let extracted = wait_reply(&reply);
        self.shutdown_sub_workers();
        let _ = handle.join();
        extracted
    }

    fn shutdown_sub_workers(&self) {
        let mut q = lock_unpoison(&self.shared.job_q);
        q.shutdown = true;
        q.jobs.clear();
        self.shared.job_wake.notify_all();
    }
}

impl Drop for ContentMirror {
    fn drop(&mut self) {
        self.shutdown_sub_workers();
        if let Some(handle) = self.handle.take() {
            self.send_cmd(ContentCmd::Shutdown);
            let _ = handle.join();
        }
    }
}

fn wait_reply<T>(reply: &(Mutex<Option<T>>, Condvar)) -> Option<T> {
    let mut g = lock_unpoison(&reply.0);
    while g.is_none() {
        g = wait_unpoison(&reply.1, g);
    }
    g.take()
}

fn run_sub_worker(shared: &Shared) {
    loop {
        let job = {
            let mut q = lock_unpoison(&shared.job_q);
            while q.jobs.is_empty() && !q.shutdown {
                q = wait_unpoison(&shared.job_wake, q);
            }
            if q.shutdown {
                return;
            }
            q.jobs.pop_front()
        };
        if let Some(job) = job {
            job();
        }
    }
}

struct WorkerState {
    core: SourceCore,
    cache: HashMap<String, Arc<Frame>>,
    in_flight: HashMap<u64, InFlightMeta>,
    applied_epoch: u64,
    last_project: Option<Box<Project>>,
    batch_seq: u64,
    next_job_id: u64,
    late_sources: Vec<String>,
}

impl WorkerState {
    fn new(core: SourceCore, cache: HashMap<String, Arc<Frame>>) -> Self {
        Self {
            core,
            cache,
            in_flight: HashMap::new(),
            applied_epoch: 0,
            last_project: None,
            batch_seq: 0,
            next_job_id: 0,
            late_sources: Vec::new(),
        }
    }

    fn mark_pending_remove(&mut self, id: &str) {
        for meta in self.in_flight.values_mut() {
            if meta.id == id {
                meta.pending_remove = true;
            }
        }
    }

    fn drain_done(&mut self, done: VecDeque<WorkerResult>, shared: &Shared) -> bool {
        let had = !done.is_empty();
        for res in done {
            let meta = self.in_flight.remove(&res.job_id);
            shared
                .in_flight_count
                .store(self.in_flight.len(), Ordering::Release);
            if meta.as_ref().is_some_and(|m| m.pending_remove) {
                continue;
            }
            let mut src = res.src;
            src.set_room_light(self.core.room_light);
            src.set_audio_pulse(self.core.pulse);
            src.set_song_place(self.core.song_place);
            src.set_hour(self.core.hour);
            src.set_last_light_room(&self.core.last_light_room);
            src.set_light_room(self.core.light_room);
            src.set_audio_bands(self.core.bands);
            if let Some(secs) = meta.as_ref().and_then(|m| m.pending_seek) {
                src.seek(secs);
            }
            if meta.as_ref().is_some_and(|m| m.pending_sync) {
                if let Some(proj) = &self.last_project {
                    SourceCore::sync_one(
                        &res.id,
                        &mut src,
                        proj,
                        &mut self.core.opened_kinds,
                        &mut self.cache,
                        self.core.time,
                    );
                }
            }
            self.core.sources.insert(res.id.clone(), src);
            self.core.post_memo.insert(res.id.clone(), res.memo);
            if let Some(f) = res.frame {
                self.core
                    .source_ms
                    .entry(res.id.clone())
                    .and_modify(|prev| *prev = *prev * 0.8 + res.elapsed_ms * 0.2)
                    .or_insert(res.elapsed_ms);
                self.cache.insert(res.id, f);
            }
        }
        had
    }

    fn apply_tick_settings(&mut self, req: &TickRequest) {
        self.core.time = req.time;
        self.applied_epoch = self.applied_epoch.max(req.look_epoch);
        if !Arc::ptr_eq(&self.core.last_light_room, &req.last_light_room) {
            self.core.last_light_room = Arc::clone(&req.last_light_room);
            for src in self.core.sources.values_mut() {
                src.set_last_light_room(&req.last_light_room);
            }
        }
        if self.core.light_room != req.light_room {
            self.core.light_room = req.light_room;
            for src in self.core.sources.values_mut() {
                src.set_light_room(req.light_room);
            }
        }
        let pulse_changed = self.core.pulse != req.pulse;
        let song_changed = self.core.song_place != req.song_place;
        let hour_changed = self.core.hour != req.hour;
        let bands_changed = self.core.bands != req.bands;
        let light_changed = self.core.room_light != req.room_light;
        self.core.pulse = req.pulse;
        self.core.song_place = req.song_place;
        self.core.hour = req.hour;
        self.core.bands = req.bands;
        self.core.room_light = req.room_light;
        if pulse_changed || song_changed || hour_changed || bands_changed || light_changed {
            for src in self.core.sources.values_mut() {
                if pulse_changed {
                    src.set_audio_pulse(req.pulse);
                }
                if song_changed {
                    src.set_song_place(req.song_place);
                }
                if hour_changed {
                    src.set_hour(req.hour);
                }
                if bands_changed {
                    src.set_audio_bands(req.bands);
                }
                if light_changed {
                    src.set_room_light(req.room_light);
                }
            }
            if light_changed {
                self.core.forget_pictures(&mut self.cache);
            }
        }
        if self.core.style_pack != req.style_pack
            || self.core.source_style_overrides != req.source_style_overrides
        {
            self.core.style_pack = req.style_pack;
            self.core
                .source_style_overrides
                .clone_from(&req.source_style_overrides);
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

    fn snapshot(&self) -> ContentSnapshot {
        let mut state = MirrorState {
            late_sources: self.late_sources.clone(),
            ..MirrorState::default()
        };
        for (id, src) in &self.core.sources {
            SourceMeta::of(&**src).record_into(&mut state, id);
        }
        for m in self.in_flight.values().filter(|m| !m.pending_remove) {
            m.meta.record_into(&mut state, &m.id);
        }
        ContentSnapshot {
            frames: self.cache.clone(),
            source_ms: self.core.source_ms.clone(),
            opened_kinds: self.core.opened_kinds.clone(),
            cameras: self.core.cameras.clone(),
            state,
            applied_epoch: self.applied_epoch,
        }
    }

    fn publish(&self, shared: &Shared) {
        *lock_unpoison(&shared.latest) = Some(self.snapshot());
        shared.unread_snapshot.store(true, Ordering::Release);
    }

    #[allow(clippy::too_many_lines)]
    fn apply_cmd(&mut self, cmd: ContentCmd, shared: &Shared) -> ControlFlow {
        match cmd {
            ContentCmd::Shutdown => ControlFlow::Shutdown,
            ContentCmd::Insert {
                id,
                mut source,
                epoch,
            } => {
                self.applied_epoch = self.applied_epoch.max(epoch);
                self.mark_pending_remove(&id);
                self.cache.remove(&id);
                self.core.cameras.remove(&id);
                self.core.source_ms.remove(&id);
                self.core.post_memo.remove(&id);
                source.set_room_light(self.core.room_light);
                source.set_audio_pulse(self.core.pulse);
                source.set_song_place(self.core.song_place);
                source.set_hour(self.core.hour);
                source.set_last_light_room(&self.core.last_light_room);
                source.set_light_room(self.core.light_room);
                source.set_audio_bands(self.core.bands);
                self.core.sources.insert(id, source);
                ControlFlow::Dirty
            }
            ContentCmd::Remove { id, epoch } => {
                self.applied_epoch = self.applied_epoch.max(epoch);
                self.mark_pending_remove(&id);
                self.core.sources.remove(&id);
                self.cache.remove(&id);
                self.core.cameras.remove(&id);
                self.core.opened_kinds.remove(&id);
                self.core.source_ms.remove(&id);
                self.core.post_memo.remove(&id);
                ControlFlow::Dirty
            }
            ContentCmd::SyncProject { project, epoch } => {
                self.applied_epoch = self.applied_epoch.max(epoch);
                for s in &project.sources {
                    for meta in self
                        .in_flight
                        .values_mut()
                        .filter(|m| m.id == s.id && !m.pending_remove)
                    {
                        if let SourceKind::Camera { device } = &s.kind {
                            let dev: &str = &camera_shown(&project, device);
                            if self
                                .core
                                .cameras
                                .get(&s.id)
                                .is_some_and(|shown| shown != dev)
                            {
                                meta.pending_remove = true;
                                self.core.cameras.insert(s.id.clone(), dev.to_string());
                                self.core.sources.insert(
                                    s.id.clone(),
                                    crate::live_input::camera::open_source_with(
                                        Arc::clone(&self.core.backend),
                                        dev,
                                    ),
                                );
                            }
                        } else {
                            meta.pending_sync = true;
                        }
                    }
                }
                self.core.sync(&project, &mut self.cache);
                self.last_project = Some(project);
                ControlFlow::Dirty
            }
            ContentCmd::Reload {
                project,
                base_dir,
                cameras,
                epoch,
            } => {
                self.applied_epoch = self.applied_epoch.max(epoch);
                for meta in self.in_flight.values_mut() {
                    let s = project.sources.iter().find(|s| s.id == meta.id);
                    let changed = s.is_none_or(|s| {
                        self.core.opened_kinds.get(&meta.id) != Some(&s.kind)
                            || matches!(&s.kind, SourceKind::Camera { device } if self.core.cameras.get(&meta.id).map(String::as_str) != Some(camera_shown(&project, device).as_str()))
                    });
                    if changed {
                        meta.pending_remove = true;
                    }
                }
                let errs = self
                    .core
                    .reload_diff(&project, &base_dir, &cameras, &mut self.cache);
                if !errs.is_empty() {
                    lock_unpoison(&shared.errors).extend(errs);
                }
                self.last_project = Some(project);
                ControlFlow::Dirty
            }
            ContentCmd::Seek { id, seconds } => {
                if let Some(src) = self.core.sources.get_mut(&id) {
                    src.seek(seconds);
                } else {
                    for meta in self
                        .in_flight
                        .values_mut()
                        .filter(|m| m.id == id && !m.pending_remove)
                    {
                        meta.pending_seek = Some(seconds);
                    }
                }
                ControlFlow::Continue
            }
            ContentCmd::PollNow { req, only, reply } => {
                let single = only.as_ref().map(|id| HashSet::from([id.clone()]));
                self.wait_for_in_flight(shared, single.as_ref().or(req.shown.as_ref()));
                self.apply_tick_settings(&req);
                if let Some(id) = only {
                    self.core.poll_one(&id, &mut self.cache);
                } else {
                    self.core.poll_shown(&mut self.cache, |id| {
                        req.shown.as_ref().is_none_or(|s| s.contains(id))
                    });
                }
                let snap = self.snapshot();
                *lock_unpoison(&shared.latest) = Some(self.snapshot());
                shared.unread_snapshot.store(false, Ordering::Release);
                send_reply(&reply, snap);
                ControlFlow::Continue
            }
            ContentCmd::Extract { reply } => {
                self.wait_for_in_flight(shared, None);
                let backend = Arc::clone(&self.core.backend);
                let extracted = (
                    std::mem::replace(&mut self.core, SourceCore::empty(backend)),
                    std::mem::take(&mut self.cache),
                );
                send_reply(&reply, extracted);
                ControlFlow::Shutdown
            }
        }
    }

    fn wait_for_in_flight(&mut self, shared: &Shared, filter: Option<&HashSet<String>>) {
        loop {
            let waiting = self
                .in_flight
                .values()
                .any(|m| !m.pending_remove && filter.is_none_or(|s| s.contains(&m.id)));
            if !waiting && (self.in_flight.is_empty() || filter.is_some()) {
                break;
            }
            let done = {
                let mut inbox = lock_unpoison(&shared.inbox);
                while inbox.done_q.is_empty() {
                    inbox = wait_unpoison(&shared.wake, inbox);
                }
                std::mem::take(&mut inbox.done_q)
            };
            self.drain_done(done, shared);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn dispatch_tick(&mut self, req: &TickRequest, shared: &Arc<Shared>) {
        self.apply_tick_settings(req);
        self.batch_seq += 1;
        let batch = self.batch_seq;
        let ids: Vec<String> = self.core.sources.keys().cloned().collect();
        let mut to_draw = Vec::new();
        for id in ids {
            let shown_flag = req.shown.as_ref().is_none_or(|s| s.contains(&id));
            let Some(src) = self.core.sources.get_mut(&id) else {
                continue;
            };
            if !src.is_live() && !src.rests() && self.cache.contains_key(&id) {
                self.core.source_ms.remove(&id);
                continue;
            }
            if src.rests() && self.cache.contains_key(&id) && !shown_flag {
                src.rest(self.core.time);
                self.core.source_ms.remove(&id);
                continue;
            }
            self.next_job_id += 1;
            let job_id = self.next_job_id;
            let meta = InFlightMeta {
                id: id.clone(),
                batch,
                pending_remove: false,
                pending_sync: false,
                pending_seek: None,
                meta: SourceMeta::of(&**src),
            };
            if let Some(src) = self.core.sources.remove(&id) {
                self.in_flight.insert(job_id, meta);
                let memo = self.core.post_memo.remove(&id).flatten();
                let pack = self
                    .core
                    .source_style_overrides
                    .get(&id)
                    .or(self.core.style_pack.as_ref())
                    .copied();
                let kind = self.core.opened_kinds.get(&id).cloned();
                to_draw.push((job_id, id, src, memo, pack, kind));
            }
        }
        shared
            .in_flight_count
            .store(self.in_flight.len(), Ordering::Release);

        let room_light = self.core.room_light;
        let time = self.core.time;
        if !to_draw.is_empty() {
            let mut q = lock_unpoison(&shared.job_q);
            for (job_id, id, mut src, mut memo, pack, kind) in to_draw {
                let shared_w = Arc::clone(shared);
                q.jobs.push_back(Box::new(move || {
                    let started = Instant::now();
                    let frame = src.frame(time).map(|f| {
                        ambient_post::post_process(
                            kind.as_ref(),
                            f,
                            pack.as_ref(),
                            room_light,
                            time,
                            &mut memo,
                        )
                    });
                    let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
                    let mut inbox = lock_unpoison(&shared_w.inbox);
                    inbox.done_q.push_back(WorkerResult {
                        job_id,
                        id,
                        src,
                        memo,
                        frame,
                        elapsed_ms,
                    });
                    shared_w.wake.notify_all();
                }));
            }
            shared.job_wake.notify_all();
        }

        let deadline = Instant::now() + BATCH_COALESCE;
        loop {
            let rem_count = self
                .in_flight
                .values()
                .filter(|m| m.batch == batch && !m.pending_remove)
                .count();
            if rem_count == 0 {
                break;
            }
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            let rem = deadline.saturating_duration_since(now);
            let done = {
                let mut inbox = lock_unpoison(&shared.inbox);
                if inbox.cmds.front().is_some_and(ContentCmd::is_urgent) {
                    break;
                }
                if inbox.done_q.is_empty() {
                    let (g, _) = shared
                        .wake
                        .wait_timeout(inbox, rem)
                        .unwrap_or_else(PoisonError::into_inner);
                    inbox = g;
                }
                std::mem::take(&mut inbox.done_q)
            };
            self.drain_done(done, shared);
        }

        self.late_sources = self
            .in_flight
            .values()
            .filter(|m| m.batch == batch && !m.pending_remove)
            .map(|m| m.id.clone())
            .collect();
        self.late_sources.sort();
        self.publish(shared);
    }
}

enum ControlFlow {
    Continue,
    Dirty,
    Shutdown,
}

fn run_worker(shared: &Arc<Shared>, core: SourceCore, cache: HashMap<String, Arc<Frame>>) {
    let mut state = WorkerState::new(core, cache);
    let doing = lumap_core::flight::thread("content", "starting");
    loop {
        doing.now("waiting for work");
        let (done, cmds, tick) = {
            let mut inbox = lock_unpoison(&shared.inbox);
            while inbox.done_q.is_empty() && inbox.cmds.is_empty() && inbox.pending_tick.is_none() {
                inbox = wait_unpoison(&shared.wake, inbox);
            }
            (
                std::mem::take(&mut inbox.done_q),
                std::mem::take(&mut inbox.cmds),
                inbox.pending_tick.take(),
            )
        };
        doing.now("drawing sources");
        let mut dirty = state.drain_done(done, shared);
        for cmd in cmds {
            match state.apply_cmd(cmd, shared) {
                ControlFlow::Continue => {}
                ControlFlow::Dirty => dirty = true,
                ControlFlow::Shutdown => return,
            }
        }
        if let Some(req) = tick {
            state.dispatch_tick(&req, shared);
        } else if dirty {
            state.publish(shared);
        }
    }
}
