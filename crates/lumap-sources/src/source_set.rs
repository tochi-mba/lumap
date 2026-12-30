//! Project source registry and frame polling.

#[path = "source_set_core.rs"]
pub(crate) mod core;
pub(crate) use core::{camera_shown, SourceCore};

use crate::content_thread::{ContentCmd, ContentMirror, SyncStamp, TickRequest};
use crate::live_input::camera::CameraBackend;
use crate::{
    ambient_post, generator, instep, live_input, room_light, AudioPulse, Frame, FrameSource,
    ShowHour, SongPlace, SourceError, Standby,
};
use lumap_core::project::Project;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// All of a project's sources, opened and ready to be polled each frame.
pub struct SourceSet {
    pub(crate) core: SourceCore,
    pub(crate) cache: HashMap<String, Arc<Frame>>,
    /// Latest shader descriptions for looks when GPU-look mode is opted in.
    pub(crate) looks: HashMap<String, generator::LookPicture>,
    /// Each scanned projector's share of the room view, by output id (see
    /// [`SourceSet::set_room_mesh`]).
    pub(crate) room_meshes: HashMap<String, Arc<lumap_core::warp::WarpMesh>>,
    /// The computer's sound meter read without a widget, while the show asks for it (see
    /// [`SourceSet::listen_outside`]).
    pub(crate) outside: crate::now_playing::OutsideMeter,
    /// Optional background `lumap-content` thread owning `core` off the frame loop.
    pub(crate) content: Option<ContentMirror>,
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
                looks: HashMap::new(),
                room_meshes: HashMap::new(),
                outside: crate::now_playing::OutsideMeter::default(),
                content: None,
            },
            errors,
        )
    }

    /// Enables or disables emitting [`generator::LookPicture`] descriptions on direct polls so
    /// the graphics card draws supported looks instead of the CPU. Off by default.
    pub fn set_gpu_looks(&mut self, enabled: bool) {
        self.core.gpu_looks = enabled;
        if !enabled {
            self.looks.clear();
        }
    }

    /// True when GPU-look mode is opted in on this source set.
    #[must_use]
    pub fn gpu_looks_enabled(&self) -> bool {
        self.core.gpu_looks
    }

    /// Sets the requested `(width, height)` per look source id for GPU-look rendering.
    pub fn set_look_sizes(&mut self, sizes: HashMap<String, (u32, u32)>) {
        self.core.look_sizes = sizes;
    }

    /// Sets per-source update-rate divisors (`2` = half rate, `4` = quarter rate) used to ease
    /// slow CPU and GPU sources while keeping their last frame visible.
    pub fn set_rate_divisors(&mut self, divisors: HashMap<String, u32>) {
        self.core.rate_divisors = divisors
            .into_iter()
            .filter_map(|(id, d)| (d > 1).then_some((id, d.min(4))))
            .collect();
    }

    /// Current update-rate divisor for `id` (`1` when running at full rate).
    #[must_use]
    pub fn rate_divisor(&self, id: &str) -> u32 {
        self.core.rate_divisors.get(id).copied().unwrap_or(1)
    }

    /// Latest look description for a source id when GPU-look mode produced one.
    #[must_use]
    pub fn look(&self, id: &str) -> Option<&generator::LookPicture> {
        self.looks.get(id)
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

    /// Sources that were still drawing past the last batch deadline on `lumap-content` (or took
    /// longer than `core::LATE_MS` on a direct poll).
    #[must_use]
    pub fn late_sources(&self) -> &[String] {
        self.content
            .as_ref()
            .map_or(self.core.late_sources.as_slice(), |c| {
                c.state.late_sources.as_slice()
            })
    }

    /// Whether `id` is currently listed in [`Self::late_sources`].
    #[must_use]
    pub fn is_late(&self, id: &str) -> bool {
        self.late_sources().iter().any(|s| s == id)
    }

    /// Clears `id` from [`Self::late_sources`] after a step-down so the notice resets until the
    /// next slow tick.
    pub fn acknowledge_late(&mut self, id: &str) {
        self.core.late_sources.retain(|s| s != id);
        if let Some(c) = &mut self.content {
            c.state.late_sources.retain(|s| s != id);
            c.send_cmd(ContentCmd::AcknowledgeLate { id: id.to_string() });
        }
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
            gpu_looks: self.core.gpu_looks,
            look_sizes: self.core.look_sizes.clone(),
            rate_divisors: self.core.rate_divisors.clone(),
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
        self.looks.remove(id);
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
        let errors = self
            .core
            .reload_diff(project, base_dir, cameras, &mut self.cache);
        self.looks
            .retain(|id, _| self.core.opened_kinds.contains_key(id));
        errors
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
                c.drain(&mut self.core, &mut self.cache, &mut self.looks);
                // An empty tick publishes an unread snapshot, which schedules another
                // frame even when the project has no content to draw.
                if !c.state.known_ids.is_empty() {
                    c.post_tick(req);
                }
            }
            return;
        }
        self.core
            .poll_shown_with_looks(&mut self.cache, &mut self.looks, shown);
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
                c.apply_snapshot(snap, &mut self.core, &mut self.cache, &mut self.looks);
            }
            return;
        }
        self.core
            .poll_shown_with_looks(&mut self.cache, &mut self.looks, shown);
    }

    /// Polls a single named source in place without touching unrelated sources.
    pub fn poll_one(&mut self, id: &str) {
        if let Some(c) = &self.content {
            if c.state.known_ids.contains(id) {
                let req = self.tick_request(None);
                let snap = c.poll_now(req, Some(id.to_string()));
                if let (Some(snap), Some(c)) = (snap, &mut self.content) {
                    c.apply_snapshot(snap, &mut self.core, &mut self.cache, &mut self.looks);
                }
            }
            return;
        }
        self.core
            .poll_one_with_looks(id, &mut self.cache, &mut self.looks);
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
        self.looks.remove(&id);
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

/// Unmistakable magenta/black checker for content that cannot be shown on screen.
pub fn missing_frame() -> Frame {
    Frame::from_fn(64, 64, |x, y| {
        if ((x / 8) + (y / 8)) % 2 == 0 {
            [255, 0, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}
