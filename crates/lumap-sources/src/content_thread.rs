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

pub(super) const BATCH_COALESCE: Duration = Duration::from_millis(8);

/// Media streams (video, camera, Spout, screen shares) run on their own dedicated worker queue
/// so slow procedural looks cannot starve real-time playback or live inputs.
pub(super) fn is_media_kind(kind: Option<&SourceKind>) -> bool {
    matches!(
        kind,
        Some(
            SourceKind::Video { .. }
                | SourceKind::Camera { .. }
                | SourceKind::Spout { .. }
                | SourceKind::Screen(_)
        )
    )
}

pub(super) fn lock_unpoison<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn wait_unpoison<'a, T>(cv: &Condvar, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(g).unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn send_reply<T>(reply: &(Mutex<Option<T>>, Condvar), val: T) {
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
    pub gpu_looks: bool,
    pub look_sizes: HashMap<String, (u32, u32)>,
    pub rate_divisors: HashMap<String, u32>,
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
    pub looks: HashMap<String, crate::generator::LookPicture>,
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
    AcknowledgeLate {
        id: String,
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

pub(super) struct WorkerResult {
    job_id: u64,
    id: String,
    src: Box<dyn FrameSource>,
    memo: Option<ambient_post::PostMemo>,
    frame: Option<Arc<Frame>>,
    look: Option<crate::generator::LookPicture>,
    elapsed_ms: f32,
}

pub(super) struct InFlightMeta {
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

pub(super) struct JobQueue {
    jobs: VecDeque<Box<dyn FnOnce() + Send>>,
    shutdown: bool,
}

pub(super) struct Shared {
    inbox: Mutex<Inbox>,
    wake: Condvar,
    latest: Mutex<Option<ContentSnapshot>>,
    errors: Mutex<Vec<SourceError>>,
    in_flight_count: AtomicUsize,
    unread_snapshot: AtomicBool,
    job_q: Mutex<JobQueue>,
    job_wake: Condvar,
    media_q: Mutex<JobQueue>,
    media_wake: Condvar,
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
            media_q: Mutex::new(JobQueue {
                jobs: VecDeque::new(),
                shutdown: false,
            }),
            media_wake: Condvar::new(),
        });
        let cores = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        for i in 0..cores.clamp(2, 4) {
            let s = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name(format!("lumap-content-w-{i}"))
                .spawn(move || run_sub_worker(&s.job_q, &s.job_wake));
        }
        for i in 0..cores.clamp(1, 2) {
            let s = Arc::clone(&shared);
            let _ = std::thread::Builder::new()
                .name(format!("lumap-content-media-{i}"))
                .spawn(move || run_sub_worker(&s.media_q, &s.media_wake));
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
        self.state.late_sources.retain(|s| s != id);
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
        looks: &mut HashMap<String, crate::generator::LookPicture>,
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
            for (id, look) in &snap.looks {
                if self
                    .min_source_epoch
                    .get(id)
                    .is_some_and(|&req| snap.applied_epoch < req)
                {
                    continue;
                }
                looks.insert(id.clone(), *look);
            }
            cache.retain(|id, _| {
                snap.state.known_ids.contains(id)
                    || self
                        .min_source_epoch
                        .get(id)
                        .is_some_and(|&req| snap.applied_epoch < req)
            });
            looks.retain(|id, _| {
                snap.looks.contains_key(id)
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

    pub(crate) fn drain(
        &mut self,
        core: &mut SourceCore,
        cache: &mut HashMap<String, Arc<Frame>>,
        looks: &mut HashMap<String, crate::generator::LookPicture>,
    ) {
        self.open_errors
            .append(&mut lock_unpoison(&self.shared.errors));
        self.shared.unread_snapshot.store(false, Ordering::Release);
        let snap = lock_unpoison(&self.shared.latest).take();
        if let Some(snap) = snap {
            self.apply_snapshot(snap, core, cache, looks);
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
        {
            let mut q = lock_unpoison(&self.shared.job_q);
            q.shutdown = true;
            q.jobs.clear();
        }
        self.shared.job_wake.notify_all();
        {
            let mut q = lock_unpoison(&self.shared.media_q);
            q.shutdown = true;
            q.jobs.clear();
        }
        self.shared.media_wake.notify_all();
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

fn run_sub_worker(queue: &Mutex<JobQueue>, wake: &Condvar) {
    loop {
        let job = {
            let mut q = lock_unpoison(queue);
            while q.jobs.is_empty() && !q.shutdown {
                q = wait_unpoison(wake, q);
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

#[path = "content_thread_state.rs"]
mod state;
use state::WorkerState;

#[path = "content_thread_worker.rs"]
mod worker;
use worker::{run_worker, ControlFlow};

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;
    use crate::SourceSet;
    use lumap_core::project::{GeneratorKind, ScreenShare};
    use std::path::Path;
    use std::sync::atomic::AtomicU32;
    use std::sync::mpsc;

    struct BlockingLook(Arc<AtomicU32>, Mutex<mpsc::Receiver<()>>);
    impl FrameSource for BlockingLook {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            self.0.fetch_add(1, Ordering::Relaxed);
            let _ = lock_unpoison(&self.1).recv_timeout(Duration::from_secs(5));
            Some(Arc::new(Frame::solid(4, 4, [20, 20, 20, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    struct FastMedia(Arc<AtomicU32>);
    impl FrameSource for FastMedia {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
            Some(Arc::new(Frame::solid(
                4,
                4,
                [(n & 0xff) as u8, 120, 40, 255],
            )))
        }
        fn is_live(&self) -> bool {
            true
        }
    }

    #[test]
    fn media_kind_routes_only_streams_and_live_inputs() {
        let video = SourceKind::Video {
            path: "a.mp4".into(),
            playback: lumap_core::project::Playback::default(),
        };
        let camera = SourceKind::Camera {
            device: String::new(),
        };
        let spout = SourceKind::Spout {
            sender: String::new(),
        };
        let screen = SourceKind::Screen(ScreenShare::default());
        let gen = SourceKind::Generator {
            pattern: GeneratorKind::Aurora,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        };
        let solid = SourceKind::Solid { color: [1.0; 4] };

        assert!(is_media_kind(Some(&video)));
        assert!(is_media_kind(Some(&camera)));
        assert!(is_media_kind(Some(&spout)));
        assert!(is_media_kind(Some(&screen)));
        assert!(!is_media_kind(Some(&gen)));
        assert!(!is_media_kind(Some(&solid)));
        assert!(!is_media_kind(None));
    }

    #[test]
    fn slow_looks_cannot_starve_media_workers_and_late_sources_are_reported() {
        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let cores = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        let look_workers = cores.clamp(2, 4);

        let started = Arc::new(AtomicU32::new(0));
        let mut releases = Vec::new();
        for i in 0..look_workers {
            let (tx, rx) = mpsc::channel();
            releases.push(tx);
            let id = format!("slow_look_{i}");
            set.core.opened_kinds.insert(
                id.clone(),
                SourceKind::Generator {
                    pattern: GeneratorKind::Plasma,
                    speed: 1.0,
                    color: [1.0; 4],
                    audio_reactive: false,
                    beats_per_cycle: None,
                    dial: None,
                    restart_token: 0,
                    own: lumap_core::project::LookTuning::default(),
                },
            );
            set.insert(
                id,
                Box::new(BlockingLook(Arc::clone(&started), Mutex::new(rx))),
            );
        }

        let media_hits = Arc::new(AtomicU32::new(0));
        set.core.opened_kinds.insert(
            "cam".into(),
            SourceKind::Camera {
                device: String::new(),
            },
        );
        set.insert("cam".into(), Box::new(FastMedia(Arc::clone(&media_hits))));

        set.enable_content_thread();
        set.set_time(0.0);
        set.poll();

        // Wait until all look workers are pinned inside BlockingLook.
        let pin_deadline = Instant::now() + Duration::from_secs(3);
        while started.load(Ordering::Relaxed) < look_workers as u32 && Instant::now() < pin_deadline
        {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(started.load(Ordering::Relaxed), look_workers as u32);

        // Even with every look worker blocked, the camera source on media_q keeps delivering frames.
        for i in 1..=6u32 {
            set.set_time(f64::from(i) * 0.016);
            set.poll();
            std::thread::sleep(Duration::from_millis(16));
        }
        set.poll();

        assert!(
            media_hits.load(Ordering::Relaxed) >= 2,
            "media worker starved while look workers were blocked: {}",
            media_hits.load(Ordering::Relaxed)
        );
        assert!(set.frame("cam").is_some(), "camera frame should arrive");
        assert!(
            set.late_sources().iter().any(|s| s == "slow_look_0"),
            "late_sources should list blocked look, got {:?}",
            set.late_sources()
        );
        assert!(set.is_late("slow_look_0"));
        assert!(!set.is_late("cam"));

        set.acknowledge_late("slow_look_0");
        assert!(!set.is_late("slow_look_0"));

        for tx in releases {
            let _ = tx.send(());
        }
    }

    #[test]
    fn direct_poll_reports_and_clears_late_sources() {
        struct SleepOnce {
            slow: bool,
        }
        impl FrameSource for SleepOnce {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                if self.slow {
                    std::thread::sleep(Duration::from_millis(20));
                    self.slow = false;
                }
                Some(Arc::new(Frame::solid(2, 2, [0, 0, 0, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        set.insert("heavy".into(), Box::new(SleepOnce { slow: true }));
        set.poll();
        assert_eq!(set.late_sources(), ["heavy".to_string()]);
        assert!(set.is_late("heavy"));

        set.poll();
        assert!(set.late_sources().is_empty());
        assert!(!set.is_late("heavy"));
    }

    #[test]
    fn rate_divisors_throttle_cpu_polls_and_keep_cached_frame() {
        struct CountingLook {
            draws: Arc<AtomicU32>,
            slow_first: bool,
        }
        impl FrameSource for CountingLook {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                let n = self.draws.fetch_add(1, Ordering::Relaxed) + 1;
                if self.slow_first {
                    std::thread::sleep(Duration::from_millis(18));
                    self.slow_first = false;
                }
                Some(Arc::new(Frame::solid(2, 2, [(n & 0xff) as u8, 0, 0, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        let draws = Arc::new(AtomicU32::new(0));
        set.insert(
            "winter".into(),
            Box::new(CountingLook {
                draws: Arc::clone(&draws),
                slow_first: true,
            }),
        );
        set.set_rate_divisors(HashMap::from([("winter".into(), 2)]));
        assert_eq!(set.rate_divisor("winter"), 2);

        // First poll must still draw so the surface is never blank even on an odd poll_seq.
        set.poll();
        assert_eq!(draws.load(Ordering::Relaxed), 1);
        assert!(set.frame("winter").is_some());
        assert!(set.is_late("winter"));

        // Poll 2 (even): draws again and clears late status.
        set.poll();
        assert_eq!(draws.load(Ordering::Relaxed), 2);
        assert!(!set.is_late("winter"));

        // Poll 3 (odd): skipped, cached frame stays intact.
        set.poll();
        assert_eq!(draws.load(Ordering::Relaxed), 2);
        assert!(set.frame("winter").is_some());

        // Poll 4 (even): draws again.
        set.poll();
        assert_eq!(draws.load(Ordering::Relaxed), 3);

        // QuarterRate (divisor 4) skips 3 of 4 polls.
        set.set_rate_divisors(HashMap::from([("winter".into(), 4)]));
        assert_eq!(set.rate_divisor("winter"), 4);
        let before = draws.load(Ordering::Relaxed);
        for _ in 0..4 {
            set.poll();
        }
        assert_eq!(draws.load(Ordering::Relaxed), before + 1);
    }

    #[test]
    fn rate_divisors_carry_late_flag_across_skipped_polls_until_acknowledged() {
        struct AlwaysSlow;
        impl FrameSource for AlwaysSlow {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                std::thread::sleep(Duration::from_millis(16));
                Some(Arc::new(Frame::solid(2, 2, [10, 20, 30, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        let (mut set, _) = SourceSet::open(&Project::default(), Path::new("."));
        set.insert("winter".into(), Box::new(AlwaysSlow));
        set.set_rate_divisors(HashMap::from([("winter".into(), 2)]));
        set.poll(); // poll 1: uncached, renders and is marked late
        assert!(set.is_late("winter"));
        set.poll(); // poll 2: even, renders and stays late
        assert!(set.is_late("winter"));
        set.poll(); // poll 3: odd, skipped -> late flag is carried forward
        assert!(set.is_late("winter"));
        set.acknowledge_late("winter");
        assert!(!set.is_late("winter"));
    }
}
