//! Worker-side state machine for the `lumap-content` background thread.

use super::{
    ambient_post, camera_shown, is_media_kind, lock_unpoison, send_reply, wait_unpoison, Arc,
    ContentCmd, ContentSnapshot, ControlFlow, Frame, HashMap, HashSet, InFlightMeta, Instant,
    MirrorState, Ordering, PoisonError, Project, Shared, SourceCore, SourceKind, SourceMeta,
    TickRequest, VecDeque, WorkerResult, BATCH_COALESCE,
};

pub(super) struct WorkerState {
    core: SourceCore,
    cache: HashMap<String, Arc<Frame>>,
    looks: HashMap<String, crate::generator::LookPicture>,
    in_flight: HashMap<u64, InFlightMeta>,
    applied_epoch: u64,
    last_project: Option<Box<Project>>,
    batch_seq: u64,
    next_job_id: u64,
    late_sources: Vec<String>,
}

impl WorkerState {
    pub(super) fn new(core: SourceCore, cache: HashMap<String, Arc<Frame>>) -> Self {
        Self {
            core,
            cache,
            looks: HashMap::new(),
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

    pub(super) fn drain_done(&mut self, done: VecDeque<WorkerResult>, shared: &Shared) -> bool {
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
            if let Some(pic) = res.look {
                self.core
                    .source_ms
                    .entry(res.id.clone())
                    .and_modify(|prev| *prev = *prev * 0.8 + res.elapsed_ms * 0.2)
                    .or_insert(res.elapsed_ms);
                self.looks.insert(res.id, pic);
            } else {
                self.looks.remove(&res.id);
                if let Some(f) = res.frame {
                    self.core
                        .source_ms
                        .entry(res.id.clone())
                        .and_modify(|prev| *prev = *prev * 0.8 + res.elapsed_ms * 0.2)
                        .or_insert(res.elapsed_ms);
                    self.cache.insert(res.id, f);
                }
            }
        }
        had
    }

    fn apply_tick_settings(&mut self, req: &TickRequest) {
        self.core.time = req.time;
        self.core.gpu_looks = req.gpu_looks;
        self.core.look_sizes.clone_from(&req.look_sizes);
        self.core.rate_divisors.clone_from(&req.rate_divisors);
        if !req.gpu_looks {
            self.looks.clear();
        }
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
            looks: self.looks.clone(),
            source_ms: self.core.source_ms.clone(),
            opened_kinds: self.core.opened_kinds.clone(),
            cameras: self.core.cameras.clone(),
            state,
            applied_epoch: self.applied_epoch,
        }
    }

    pub(super) fn publish(&self, shared: &Shared) {
        *lock_unpoison(&shared.latest) = Some(self.snapshot());
        shared.unread_snapshot.store(true, Ordering::Release);
    }

    #[allow(clippy::too_many_lines)]
    pub(super) fn apply_cmd(&mut self, cmd: ContentCmd, shared: &Shared) -> ControlFlow {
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
                self.looks.remove(&id);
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
                self.looks.remove(&id);
                self.core.cameras.remove(&id);
                self.core.opened_kinds.remove(&id);
                self.core.source_ms.remove(&id);
                self.core.post_memo.remove(&id);
                self.core.rate_divisors.remove(&id);
                self.late_sources.retain(|s| s != &id);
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
                self.looks
                    .retain(|id, _| self.core.opened_kinds.contains_key(id));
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
            ContentCmd::AcknowledgeLate { id } => {
                self.late_sources.retain(|s| s != &id);
                ControlFlow::Dirty
            }
            ContentCmd::PollNow { req, only, reply } => {
                let single = only.as_ref().map(|id| HashSet::from([id.clone()]));
                self.wait_for_in_flight(shared, single.as_ref().or(req.shown.as_ref()));
                self.apply_tick_settings(&req);
                if let Some(id) = only {
                    self.core
                        .poll_one_with_looks(&id, &mut self.cache, &mut self.looks);
                } else {
                    self.core
                        .poll_shown_with_looks(&mut self.cache, &mut self.looks, |id| {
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
    pub(super) fn dispatch_tick(&mut self, req: &TickRequest, shared: &Arc<Shared>) {
        self.apply_tick_settings(req);
        self.core.poll_seq = self.core.poll_seq.wrapping_add(1);
        self.batch_seq += 1;
        let batch = self.batch_seq;
        let ids: Vec<String> = self.core.sources.keys().cloned().collect();
        let mut look_jobs = Vec::new();
        let mut media_jobs = Vec::new();
        let mut skipped_late = Vec::new();
        for id in ids {
            let shown_flag = req.shown.as_ref().is_none_or(|s| s.contains(&id));
            let has_cached = self.cache.contains_key(&id) || self.looks.contains_key(&id);
            if self.core.should_skip_for_rate(&id, has_cached) {
                if self.late_sources.iter().any(|late| late == &id) {
                    skipped_late.push(id);
                }
                continue;
            }
            let Some(src) = self.core.sources.get_mut(&id) else {
                continue;
            };
            if !src.is_live() && !src.rests() && self.cache.contains_key(&id) {
                self.core.source_ms.remove(&id);
                continue;
            }
            if src.rests() && has_cached && !shown_flag {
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
            let look_size = self.core.gpu_looks.then(|| {
                self.core.look_sizes.get(&id).copied().unwrap_or((
                    crate::generator::GENERATOR_SIZE,
                    crate::generator::GENERATOR_SIZE,
                ))
            });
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
                let item = (job_id, id, src, memo, pack, kind, look_size);
                if is_media_kind(item.5.as_ref()) {
                    media_jobs.push(item);
                } else {
                    look_jobs.push(item);
                }
            }
        }
        shared
            .in_flight_count
            .store(self.in_flight.len(), Ordering::Release);

        let room_light = self.core.room_light;
        let time = self.core.time;
        enqueue_jobs(
            shared,
            &shared.media_q,
            &shared.media_wake,
            media_jobs,
            room_light,
            time,
        );
        enqueue_jobs(
            shared,
            &shared.job_q,
            &shared.job_wake,
            look_jobs,
            room_light,
            time,
        );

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
            .filter(|m| m.batch <= batch && !m.pending_remove)
            .map(|m| m.id.clone())
            .chain(skipped_late)
            .collect();
        self.late_sources.sort();
        self.late_sources.dedup();
        self.publish(shared);
    }
}

type PendingJob = (
    u64,
    String,
    Box<dyn crate::FrameSource>,
    Option<ambient_post::PostMemo>,
    Option<lumap_core::style_pack::PackStyle>,
    Option<SourceKind>,
    Option<(u32, u32)>,
);

fn enqueue_jobs(
    shared: &Arc<Shared>,
    queue: &std::sync::Mutex<super::JobQueue>,
    wake: &std::sync::Condvar,
    jobs: Vec<PendingJob>,
    room_light: Option<crate::room_light::LightAdaptation>,
    time: f64,
) {
    if jobs.is_empty() {
        return;
    }
    let mut q = lock_unpoison(queue);
    for (job_id, id, mut src, mut memo, pack, kind, look_size) in jobs {
        let shared_w = Arc::clone(shared);
        q.jobs.push_back(Box::new(move || {
            let started = Instant::now();
            let look = look_size.and_then(|(w, h)| src.look_picture(time, w, h));
            let frame = if look.is_some() {
                None
            } else {
                src.frame(time).map(|f| {
                    ambient_post::post_process(
                        kind.as_ref(),
                        f,
                        pack.as_ref(),
                        room_light,
                        time,
                        &mut memo,
                    )
                })
            };
            let elapsed_ms = started.elapsed().as_secs_f32() * 1000.0;
            let mut inbox = lock_unpoison(&shared_w.inbox);
            inbox.done_q.push_back(WorkerResult {
                job_id,
                id,
                src,
                memo,
                frame,
                look,
                elapsed_ms,
            });
            shared_w.wake.notify_all();
        }));
    }
    drop(q);
    wake.notify_all();
}
