//! Project source registry and frame polling.

use crate::live_input::camera::CameraBackend;
use crate::{
    ambient_post, instep, live_input, open_source_with, room_light, AudioPulse, Frame, FrameSource,
    SongPlace, SourceError, Standby, StaticSource,
};
use lumap_core::project::{Project, SourceKind};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// All of a project's sources, opened and ready to be polled each frame.
pub struct SourceSet {
    sources: HashMap<String, Box<dyn FrameSource>>,
    pub(crate) cache: HashMap<String, Arc<Frame>>,
    time: f64,
    /// The camera each camera source shows, by source id.
    cameras: HashMap<String, String>,
    /// Last opened [`SourceKind`] by source id, used by [`SourceSet::reload_diff`].
    opened_kinds: HashMap<String, SourceKind>,
    /// Where cameras are reached, for a camera source that has to change camera.
    backend: Arc<dyn CameraBackend>,
    /// Each scanned projector's share of the room view, by output id (see
    /// [`SourceSet::set_room_mesh`]).
    room_meshes: HashMap<String, Arc<lumap_core::warp::WarpMesh>>,
    /// Smoothed frame-render time in milliseconds per source id.
    source_ms: HashMap<String, f32>,
    /// Active ambient room-light adaptation (`None` when disabled or unmeasured).
    room_light: Option<room_light::LightAdaptation>,
    /// Cohesive ambient style pack across widgets (`None` disables).
    style_pack: Option<lumap_core::style_pack::PackStyle>,
    /// Per-source style pack overrides keyed by source id.
    source_style_overrides: HashMap<String, lumap_core::style_pack::PackStyle>,
    /// What the music is doing this frame (see [`SourceSet::set_audio_pulse`]).
    pulse: AudioPulse,
    /// Where the song that is heard is (see [`SourceSet::set_song_place`]).
    song_place: Option<SongPlace>,
    /// How loud each band of the music is this frame (see [`SourceSet::set_audio_bands`]).
    bands: Option<crate::bands::Bands>,
    /// The last restyle of each ambient widget, so an unchanged frame keeps its `Arc`.
    post_memo: HashMap<String, Option<ambient_post::PostMemo>>,
    /// The computer's sound meter read without a widget, while the show asks for it (see
    /// [`SourceSet::listen_outside`]).
    outside: crate::now_playing::OutsideMeter,
}

/// The camera a camera source shows: the one it names, or the show's camera when it names none
/// (the camera chosen in Setup). Still empty when the show has chosen none either, which opens
/// the first camera the system lists.
fn camera_shown<'a>(project: &'a Project, device: &'a str) -> &'a str {
    if device.is_empty() {
        &project.camera.device
    } else {
        device
    }
}

impl SourceSet {
    /// Opens every source in the project. Sources that fail to open are reported and
    /// replaced with a magenta "missing" frame so the show keeps running.
    ///
    /// Cameras are the exception: one can take seconds to answer, so it is opened on a thread
    /// of its own once the set is polled, shows black until its first picture arrives, and is
    /// tried again by itself for as long as it will not open. It is never reported here. A
    /// camera source that names no camera shows the show's camera (`project.camera.device`),
    /// and [`SourceSet::sync`] moves it along when the show chooses another.
    pub fn open(project: &Project, base_dir: &Path) -> (Self, Vec<SourceError>) {
        Self::open_with(project, base_dir, &live_input::camera::backend())
    }

    /// [`SourceSet::open`] with cameras reached through `cameras` instead of the platform's own.
    pub fn open_with(
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> (Self, Vec<SourceError>) {
        let mut sources: HashMap<String, Box<dyn FrameSource>> = HashMap::new();
        let mut errors = Vec::new();
        let mut shown = HashMap::new();
        let mut opened_kinds = HashMap::new();
        for s in &project.sources {
            opened_kinds.insert(s.id.clone(), s.kind.clone());
            let opened = if let SourceKind::Camera { device } = &s.kind {
                let device = camera_shown(project, device);
                shown.insert(s.id.clone(), device.to_string());
                Ok(live_input::camera::open_source_with(
                    Arc::clone(cameras),
                    device,
                ))
            } else {
                open_source_with(s, base_dir, cameras)
            };
            match opened {
                Ok(mut src) => {
                    src.set_shown_aspect(crate::shown_aspect(project, &s.id));
                    sources.insert(s.id.clone(), src);
                }
                Err(e) => {
                    log::warn!("source {:?}: {e}", s.id);
                    errors.push(e);
                    sources.insert(
                        s.id.clone(),
                        Box::new(StaticSource(Arc::new(missing_frame()))),
                    );
                }
            }
        }
        (
            Self {
                sources,
                cache: HashMap::new(),
                time: 0.0,
                cameras: shown,
                opened_kinds,
                backend: Arc::clone(cameras),
                room_meshes: HashMap::new(),
                source_ms: HashMap::new(),
                room_light: None,
                style_pack: None,
                source_style_overrides: HashMap::new(),
                pulse: AudioPulse::QUIET,
                song_place: None,
                bands: None,
                post_memo: HashMap::new(),
                outside: crate::now_playing::OutsideMeter::default(),
            },
            errors,
        )
    }

    /// Removes a source and its cached frame, timing stats, and camera binding.
    pub fn remove(&mut self, id: &str) {
        self.sources.remove(id);
        self.cache.remove(id);
        self.cameras.remove(id);
        self.opened_kinds.remove(id);
        self.source_ms.remove(id);
    }

    /// Incrementally updates this [`SourceSet`] to match `project`, keeping unchanged open sources
    /// (preserving running video decoders, cameras, generators, and widgets) and only opening
    /// sources whose id or [`SourceKind`] changed.
    pub fn reload_diff(
        &mut self,
        project: &Project,
        base_dir: &Path,
        cameras: &Arc<dyn CameraBackend>,
    ) -> Vec<SourceError> {
        self.backend = Arc::clone(cameras);
        let stale_ids: Vec<String> = self
            .opened_kinds
            .keys()
            .filter(|id| project.sources.iter().all(|s| &s.id != *id))
            .cloned()
            .collect();
        for id in stale_ids {
            self.remove(&id);
        }

        let mut errors = Vec::new();
        for s in &project.sources {
            if let SourceKind::Camera { device } = &s.kind {
                let device = camera_shown(project, device);
                if self.opened_kinds.get(&s.id) == Some(&s.kind)
                    && self.cameras.get(&s.id).map(String::as_str) == Some(device)
                    && self.sources.contains_key(&s.id)
                {
                    continue;
                }
                self.cameras.insert(s.id.clone(), device.to_string());
                self.opened_kinds.insert(s.id.clone(), s.kind.clone());
                self.cache.remove(&s.id);
                self.source_ms.remove(&s.id);
                self.sources.insert(
                    s.id.clone(),
                    live_input::camera::open_source_with(Arc::clone(cameras), device),
                );
                continue;
            }

            if self.opened_kinds.get(&s.id) == Some(&s.kind) && self.sources.contains_key(&s.id) {
                continue;
            }

            self.cameras.remove(&s.id);
            self.cache.remove(&s.id);
            self.source_ms.remove(&s.id);
            self.opened_kinds.insert(s.id.clone(), s.kind.clone());
            match open_source_with(s, base_dir, cameras) {
                Ok(mut src) => {
                    src.set_room_light(self.room_light);
                    src.set_shown_aspect(crate::shown_aspect(project, &s.id));
                    self.sources.insert(s.id.clone(), src);
                }
                Err(e) => {
                    log::warn!("source {:?}: {e}", s.id);
                    errors.push(e);
                    self.sources.insert(
                        s.id.clone(),
                        Box::new(StaticSource(Arc::new(missing_frame()))),
                    );
                }
            }
        }
        errors
    }

    /// Takes over from `old`, the set this one replaces, every camera source this set shows the
    /// same way (same source id, same camera): its running stream and its last picture move
    /// across, so reopening a show's sources after an edit elsewhere does not restart a camera
    /// that is already sending pictures.
    pub fn keep_cameras(&mut self, old: &mut Self) {
        for (id, device) in &self.cameras {
            if old.cameras.get(id) != Some(device) {
                continue;
            }
            if let Some(source) = old.sources.remove(id) {
                old.cameras.remove(id);
                self.sources.insert(id.clone(), source);
                if let Some(frame) = old.cache.remove(id) {
                    self.cache.insert(id.clone(), frame);
                }
            }
        }
    }

    /// Why a source shows a stand-in instead of its own picture: a camera that is still
    /// starting, or one that is away and being tried again. `None` for every source that has
    /// its picture, and for unknown ids.
    pub fn standby(&self, id: &str) -> Option<Standby> {
        self.sources.get(id).and_then(|s| s.standby())
    }

    /// How late a source's picture is, in seconds (see [`FrameSource::behind`]); zero for
    /// unknown ids.
    pub fn behind(&self, id: &str) -> f64 {
        self.sources.get(id).map_or(0.0, |s| s.behind())
    }

    /// Sources whose picture is more than [`instep::LATE`] seconds behind their clock, sorted
    /// worst-first as `(id, behind_seconds)`.
    #[must_use]
    pub fn lagging_videos(&self) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = self
            .sources
            .iter()
            .filter_map(|(id, src)| {
                let behind = src.behind();
                (behind > instep::LATE).then(|| (id.clone(), behind))
            })
            .collect();
        out.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        out
    }

    /// Moves a source's playhead (see [`FrameSource::seek`]); `None` for an unknown id or a
    /// source that cannot seek.
    pub fn seek(&mut self, id: &str, seconds: f64) -> Option<f64> {
        if !seconds.is_finite() {
            return None;
        }
        self.sources.get_mut(id)?.seek(seconds)
    }

    /// A source's playhead and length, in seconds (see [`FrameSource::playhead`]).
    pub fn playhead(&self, id: &str) -> Option<(f64, Option<f64>)> {
        self.sources.get(id)?.playhead()
    }

    /// Sets the frame-clock time (seconds) that the next poll renders at.
    pub fn set_time(&mut self, t: f64) {
        self.time = t;
    }

    /// Frame-clock time of the last poll.
    pub fn time(&self) -> f64 {
        self.time
    }

    /// Polls every source once; call at the start of each rendered frame.
    pub fn poll(&mut self) {
        self.poll_shown(|_| true);
    }

    /// Polls the sources `shown` says are on show, and every source that has to be kept going
    /// whether it is seen or not, or has no picture yet. A source that
    /// [rests](FrameSource::rests) while nothing shows it keeps its last picture: a show with
    /// dozens of looks stacked dark on a surface only pays for the ones that are lit.
    pub fn poll_shown(&mut self, shown: impl Fn(&str) -> bool) {
        let ids: Vec<String> = self.sources.keys().cloned().collect();
        for id in ids {
            let is_shown = shown(&id);
            self.poll_entry(&id, is_shown);
        }
    }

    /// Polls a single named source in place without touching unrelated sources.
    pub fn poll_one(&mut self, id: &str) {
        if self.sources.contains_key(id) {
            self.poll_entry(id, true);
        }
    }

    /// Removes a runtime source and clears its cached frame/timing state.
    pub fn remove_source(&mut self, id: &str) -> bool {
        self.cache.remove(id);
        self.source_ms.remove(id);
        self.opened_kinds.remove(id);
        self.sources.remove(id).is_some()
    }

    fn poll_entry(&mut self, id: &str, shown_flag: bool) {
        let Some(src) = self.sources.get_mut(id) else {
            return;
        };
        if !src.is_live() && !src.rests() && self.cache.contains_key(id) {
            self.source_ms.remove(id);
            return;
        }
        if src.rests() && self.cache.contains_key(id) && !shown_flag {
            src.rest(self.time);
            self.source_ms.remove(id);
            return;
        }
        let started = std::time::Instant::now();
        if let Some(mut f) = src.frame(self.time) {
            let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
            self.source_ms
                .entry(id.to_string())
                .and_modify(|prev| *prev = *prev * 0.8 + elapsed_ms * 0.2)
                .or_insert(elapsed_ms);
            let pack = self
                .source_style_overrides
                .get(id)
                .or(self.style_pack.as_ref());
            let memo = self.post_memo.entry(id.to_string()).or_default();
            let kind = self.opened_kinds.get(id);
            f = ambient_post::post_process(kind, f, pack, self.room_light, self.time, memo);
            self.cache.insert(id.to_string(), f);
        }
    }

    /// Returns the heaviest polled sources `(id, ms_per_frame)` sorted slowest-first (minimum
    /// `0.5 ms` so trivial static/resting sources stay quiet).
    #[must_use]
    pub fn heaviest_sources(&self, limit: usize) -> Vec<(&str, f32)> {
        let mut ranked: Vec<(&str, f32)> = self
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

    /// Pushes the project's current transport and generator settings into every live
    /// source, so inspector, OSC and cue changes take effect without reopening files.
    ///
    /// Camera content follows its camera here too: when the show chooses another camera (or
    /// the source names another), the source lets the old one go and starts the new one, on a
    /// thread of its own like any camera, black until its first picture arrives.
    pub fn sync(&mut self, project: &Project) {
        for s in &project.sources {
            if let SourceKind::Camera { device } = &s.kind {
                let device = camera_shown(project, device);
                if self.cameras.get(&s.id).is_some_and(|shown| shown != device) {
                    self.cameras.insert(s.id.clone(), device.to_string());
                    self.sources.insert(
                        s.id.clone(),
                        live_input::camera::open_source_with(Arc::clone(&self.backend), device),
                    );
                }
                continue;
            }
            let kind_changed = self.opened_kinds.get(&s.id) != Some(&s.kind);
            if kind_changed {
                self.opened_kinds.insert(s.id.clone(), s.kind.clone());
            }
            if let Some(src) = self.sources.get_mut(&s.id) {
                if let Some(pb) = s.kind.playback() {
                    src.set_playback(pb);
                }
                if kind_changed {
                    src.configure(&s.kind);
                    // A live input that now listens to another sender must not go on showing
                    // the last picture the old one sent.
                    if matches!(s.kind, SourceKind::Spout { .. }) {
                        self.cache.remove(&s.id);
                    }
                    if !src.is_live() {
                        self.cache.remove(&s.id);
                        if let Some(frame) = src.frame(self.time) {
                            self.cache.insert(s.id.clone(), frame);
                        }
                    }
                }
                src.configure_project(project);
                // A picture that takes the shape of the place it is shown in follows it as
                // its surface is reshaped; a still one is drawn again at once.
                if matches!(
                    s.kind,
                    SourceKind::Generator { .. } | SourceKind::TestPattern { .. }
                ) && src.set_shown_aspect(crate::shown_aspect(project, &s.id))
                    && !src.is_live()
                {
                    if let Some(frame) = src.frame(self.time) {
                        self.cache.insert(s.id.clone(), frame);
                    }
                }
            }
        }
    }

    /// Latest frame for a source id, if it has produced one.
    pub fn frame(&self, id: &str) -> Option<&Arc<Frame>> {
        self.cache.get(id)
    }

    /// Ids of sources that change over time.
    pub fn live_ids(&self) -> Vec<String> {
        self.sources
            .iter()
            .filter(|(_, s)| s.is_live())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Zero-allocation check for whether any open source changes over time.
    #[must_use]
    pub fn has_live(&self) -> bool {
        self.sources.values().any(|s| s.is_live())
    }

    /// True when the source changes over time by itself (a film, a camera, a generator).
    #[must_use]
    pub fn is_live(&self, id: &str) -> bool {
        self.sources.get(id).is_some_and(|s| s.is_live())
    }

    /// True when the source exists in this set.
    pub fn contains(&self, id: &str) -> bool {
        self.sources.contains_key(id)
    }

    /// Sets the mesh a room view draws through on output `output`: projector positions with
    /// camera texture coordinates, built from that projector's scan. `None` forgets it, and a
    /// room view then shows nothing there.
    pub fn set_room_mesh(&mut self, output: &str, mesh: Option<Arc<lumap_core::warp::WarpMesh>>) {
        match mesh {
            Some(m) => {
                self.room_meshes.insert(output.to_string(), m);
            }
            None => {
                self.room_meshes.remove(output);
            }
        }
    }

    /// The mesh a room view draws through on output `output`, once its scan is in.
    pub fn room_mesh(&self, output: &str) -> Option<&Arc<lumap_core::warp::WarpMesh>> {
        self.room_meshes.get(output)
    }

    /// Replaces or adds a source at runtime (used by the editor when a source is edited).
    pub fn insert(&mut self, id: String, mut source: Box<dyn FrameSource>) {
        self.cache.remove(&id);
        self.cameras.remove(&id);
        self.source_ms.remove(&id);
        source.set_room_light(self.room_light);
        source.set_audio_pulse(self.pulse);
        source.set_song_place(self.song_place);
        source.set_audio_bands(self.bands);
        self.sources.insert(id, source);
    }

    /// Tells every source what the music is doing this frame, before it is polled:
    /// [`AudioPulse::QUIET`] while nothing plays. Only a generator whose `audio_reactive`
    /// switch is on draws anything different for it. Every source is told every time, so one
    /// opened since the last pulse hears the music too.
    pub fn set_audio_pulse(&mut self, pulse: AudioPulse) {
        let pulse = pulse.clamped();
        self.pulse = pulse;
        for src in self.sources.values_mut() {
            src.set_audio_pulse(pulse);
        }
    }

    /// Tells every source where the song that is heard is, in beats, before it is polled:
    /// `None` while no song with known beats is heard. The looks that keep the song's beat
    /// take their place from it.
    pub fn set_song_place(&mut self, place: Option<SongPlace>) {
        self.song_place = place;
        for src in self.sources.values_mut() {
            src.set_song_place(place);
        }
    }

    /// Where the song was at the last [`SourceSet::set_song_place`].
    #[must_use]
    pub fn song_place(&self) -> Option<SongPlace> {
        self.song_place
    }

    /// Tells every source how loud each frequency band of the music is this frame: `None`
    /// while only a level meter is known (music played outside lumap, a player with no
    /// samples) or nothing plays. Only the Audio scope draws anything different for it.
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
        self.bands = bands;
        for src in self.sources.values_mut() {
            src.set_audio_bands(bands);
        }
    }

    /// How loud the computer's sound output is as the operating system meters it, from the
    /// louder of the sources that already read that meter (a Now Playing widget being drawn);
    /// `None` when none does. Music played outside lumap reaches the beat bus through it.
    #[must_use]
    pub fn outside_peak(&self) -> Option<f32> {
        self.sources
            .values()
            .filter_map(|s| s.outside_peak())
            .reduce(f32::max)
    }

    /// Keeps the computer's sound meter open (`on`) for [`SourceSet::hear_outside`] even
    /// when no Now Playing widget is drawn, or closes it. The meter shares the one system
    /// reader the widgets use (see [`crate::now_playing::OutsideMeter`]).
    pub fn listen_outside(&mut self, on: bool) {
        self.outside.set_open(on);
    }

    /// Opens the meter [`SourceSet::listen_outside`] keeps on `feed` instead of the system's
    /// (a test's fake). [`SourceSet::listen_outside`] with `true` keeps it.
    pub fn listen_outside_with(&mut self, feed: Box<dyn live_input::now_playing::MediaFeed>) {
        self.outside.open_with(feed);
    }

    /// True while the meter [`SourceSet::listen_outside`] keeps is open.
    #[must_use]
    pub fn listens_outside(&self) -> bool {
        self.outside.is_open()
    }

    /// How loud the computer's sound output is: from a Now Playing widget being drawn (see
    /// [`SourceSet::outside_peak`]), else from the meter [`SourceSet::listen_outside`] keeps
    /// open, else `None`. The meter is not read while a widget is, so one reading serves.
    pub fn hear_outside(&mut self) -> Option<f32> {
        if let Some(peak) = self.outside_peak() {
            return Some(peak);
        }
        self.outside.read()
    }

    /// What the music was doing at the last [`SourceSet::set_audio_pulse`].
    #[must_use]
    pub fn audio_pulse(&self) -> AudioPulse {
        self.pulse
    }

    /// Sets the active room-light adaptation across clocks and ambient widgets (`None` disables).
    pub fn set_room_light(&mut self, adapt: Option<room_light::LightAdaptation>) {
        let adapt = adapt.filter(|a| !a.is_neutral());
        if self.room_light == adapt {
            return;
        }
        self.room_light = adapt;
        for src in self.sources.values_mut() {
            src.set_room_light(adapt);
        }
        self.cache.clear();
    }

    /// Sets the active ambient style pack (plus any per-source overrides) and invalidates cached widgets.
    pub fn set_style_pack(
        &mut self,
        pack: Option<lumap_core::style_pack::PackStyle>,
        overrides: HashMap<String, lumap_core::style_pack::PackStyle>,
    ) {
        if self.style_pack == pack && self.source_style_overrides == overrides {
            return;
        }
        self.style_pack = pack;
        self.source_style_overrides = overrides;
        let widget_ids: Vec<String> = self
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

/// The frame shown for a source that failed to open: an unmistakable magenta/black checker.
pub fn missing_frame() -> Frame {
    Frame::from_fn(64, 64, |x, y| {
        if ((x / 8) + (y / 8)) % 2 == 0 {
            [255, 0, 255, 255]
        } else {
            [0, 0, 0, 255]
        }
    })
}
