//! The editor's side of the flight recorder: what the frame loop tells the log about itself.
//!
//! Each frame adds its time and its parts to a few counters; a sampler thread turns them into
//! one `heartbeat` event a second, together with the processor and memory lumap and the whole
//! machine use. A frame over its budget is written as `frame.slow` with its parts and its
//! heaviest sources (one a second at most). Every picture a projector is given goes into the
//! ledger of missed pictures. A frame that stands still is written as `run.hang`, with what
//! every other thread was doing, by a thread that still runs. See `docs/developers/logs.md`.

use super::pace::{self, Part};
use super::LumapApp;
use crate::logging::machine::{Load, Machine};
use crate::watchdog::{
    hang_began_line, hang_ended_line, Hang, Heartbeat, Watchdog, BETWEEN_FRAMES, HANG,
};
use lumap_core::flight;
use lumap_render::gpu_time::CardTime;
use lumap_session::flight::{slow_budget, Idle, SlowFrames, Stats, HEARTBEAT_EVERY};
use lumap_session::missed::refresh_of;
use lumap_session::recover::{DeviceLost, LostWatch};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long one frame may go on before the log says the app has frozen, and where.
const FREEZE: Duration = Duration::from_secs(5);

/// What each display said its refresh rate is, in millihertz, by the display's name.
static REFRESH: Mutex<Option<HashMap<String, u32>>> = Mutex::new(None);

/// The displays were listed: keeps the refresh rate of each that told one.
pub(super) fn displays_listed(rates: impl Iterator<Item = (String, Option<u32>)>) {
    let rates: HashMap<String, u32> = rates
        .filter_map(|(name, mhz)| mhz.map(|mhz| (name, mhz)))
        .collect();
    *REFRESH.lock().unwrap_or_else(PoisonError::into_inner) = Some(rates);
}

/// The refresh rate the display called `name` told, if it told one.
fn refresh_mhz(name: &str) -> Option<u32> {
    REFRESH
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|rates| rates.get(name).copied())
}

/// The two watchers of a frame that stands still: the freeze log, as ever, after five
/// seconds, and the hang watch, which writes `run.hang` after two and `run.hang_ended` when
/// the frame is back. Neither does anything about it; `Watchdog::guard` does, for a live show.
pub(super) fn freeze_log(heartbeat: &Heartbeat) -> [Watchdog; 2] {
    let frozen = heartbeat.clone();
    let freeze = Watchdog::spawn(heartbeat.clone(), FREEZE, move |since| {
        if let Some(part) = frozen.stuck_in(FREEZE) {
            if part == BETWEEN_FRAMES {
                log::error!(
                    "lumap stood still between frames: {since:?}; {}",
                    came_through(&frozen.trail())
                );
            } else {
                log::error!(
                    "lumap has stopped answering: {since:?} in {part}; {}",
                    came_through(&frozen.trail())
                );
            }
        }
    });
    [freeze, Watchdog::hang(heartbeat.clone(), HANG, said_hang)]
}

/// How many of the parts before the one a frame hangs in the freeze log names.
const CAME_THROUGH: usize = 4;

/// The parts a frame went through before the one it hangs in (the last of `trail`), in words.
fn came_through(trail: &[&'static str]) -> String {
    let before = &trail[..trail.len().saturating_sub(1)];
    let last = &before[before.len().saturating_sub(CAME_THROUGH)..];
    if last.is_empty() {
        "nothing came before it".to_string()
    } else {
        format!("it came there through {}", last.join(", then "))
    }
}

/// Writes a hang's beginning or end. Both events are flushed to the disk before the call
/// returns, on the watchdog's thread: the frame loop may never come back.
fn said_hang(hang: Hang) {
    match hang {
        Hang::Began { part, since } => {
            let threads = flight::threads_line(&flight::threads(Instant::now()));
            let line = hang_began_line(part, since, &threads);
            log::error!(
                target: "lumap::flight",
                event = flight::RUN_HANG,
                part = part,
                for_ms = since.as_millis() as u64,
                threads = threads.as_str();
                "{line}"
            );
        }
        Hang::Ended { part, lasted } => {
            let line = hang_ended_line(part, lasted);
            log::warn!(
                target: "lumap::flight",
                event = flight::RUN_HANG_ENDED,
                part = part,
                lasted_ms = lasted.as_millis() as u64;
                "{line}"
            );
        }
    }
}

/// What the frame loop keeps for the flight recorder.
#[derive(Default)]
pub(super) struct Flight {
    stats: Stats,
    slow: SlowFrames,
    /// The shortest refresh of the displays the open projectors are on.
    refresh: Option<Duration>,
    /// Fastest refresh rate (Hz) reported by displays with open projectors.
    max_hz: Option<f32>,
    was_live: bool,
    /// When the show that is on went live.
    live_from: Option<Instant>,
    /// The log has been told which show file is open, and which it was.
    told_show: (bool, Option<PathBuf>),
    /// Sources the content thread is drawing, for the heartbeat.
    q_content: Arc<AtomicUsize>,
    sampler: Option<Sampler>,
    /// What to tell the operator when the app draws on the processor instead of a graphics card.
    cpu: Option<String>,
    /// Raised when the driver takes the graphics device away.
    lost: DeviceLost,
    /// Shared step-down ladder driven by `SourceSet::late_sources()` and the **Lighter** button.
    step_down: pace::StepDownBook,
}

/// The device's lost callback: says so in the log and raises `lost`, which the heartbeat
/// thread turns into a restart. A device lumap itself destroyed (closing) is not lost.
pub(super) fn device_lost(lost: &DeviceLost, reason: wgpu::DeviceLostReason, message: &str) {
    if matches!(reason, wgpu::DeviceLostReason::Destroyed) {
        return;
    }
    log::error!(
        target: "lumap::flight",
        event = flight::GPU_DEVICE_LOST,
        reason:? = reason,
        said = message;
        "the graphics card stopped answering: {message}"
    );
    lost.report();
}

impl Flight {
    /// The real app starts: says which graphics card it draws with, and starts the heartbeat.
    pub(super) fn take_off(
        &mut self,
        gpu: &wgpu::AdapterInfo,
        device: &wgpu::Device,
        heartbeat: &Heartbeat,
    ) {
        // Nothing else says so when the graphics card goes: the picture just stops. The
        // heartbeat thread starts lumap again from the flag this raises.
        let lost = self.lost.clone();
        device.set_device_lost_callback(move |reason, message| {
            device_lost(&lost, reason, &message);
        });
        log::info!(
            target: "lumap::flight",
            event = flight::RUN_GPU,
            adapter = gpu.name.as_str(),
            backend:% = gpu.backend,
            device_type:? = gpu.device_type,
            driver = gpu.driver.as_str(),
            driver_info = gpu.driver_info.as_str();
            "drawing with {} ({}, {} {})",
            gpu.name,
            gpu.backend,
            gpu.driver,
            gpu.driver_info
        );
        self.cpu = on_the_cpu(gpu.device_type, &gpu.name);
        if let Some(said) = &self.cpu {
            log::warn!(target: "lumap::flight", "{said}");
        }
        self.sampler = Some(Sampler::spawn(
            self.stats.clone(),
            heartbeat.clone(),
            Arc::clone(&self.q_content),
            LostWatch::new(self.lost.clone()),
        ));
    }
}

impl Flight {
    /// The graphics card finished these projector pictures. One timed from outside counts only
    /// when it was drawn in the show that is on: an editor rests between frames, and nobody
    /// sees that a picture is done until the next one.
    pub(super) fn card_took(&self, times: Vec<CardTime>) {
        for time in times {
            let counts = match time {
                CardTime::Card(_) => true,
                CardTime::Wait { sent, .. } => self.live_from.is_some_and(|from| sent >= from),
            };
            if counts {
                self.stats.card(time);
            }
        }
    }

    /// The fastest refresh rate (Hz) among displays with open projectors, if known.
    pub(super) fn max_refresh_hz(&self) -> Option<f32> {
        self.max_hz.or_else(|| {
            let secs = self.refresh?.as_secs_f32();
            (secs.is_finite() && secs > 0.0)
                .then(|| 1.0 / secs)
                .and_then(|hz| lumap_core::slow_looks::fastest_output_hz(&[hz]))
        })
    }

    /// The warning to show on the status bar and in the check before going live while the app
    /// draws without a graphics card; `None` on a real one.
    pub(super) fn drawing_on_cpu(&self) -> Option<&str> {
        self.cpu.as_deref()
    }

    /// As [`Flight::take_off`] leaves it on a machine with no graphics card, for tests.
    #[cfg(test)]
    pub(super) fn drawing_on(&mut self, device_type: wgpu::DeviceType, name: &str) {
        self.cpu = on_the_cpu(device_type, name);
    }
}

/// What to tell the operator when the adapter wgpu chose is the processor (a software
/// renderer such as WARP or lavapipe): the wall works but stutters at show sizes.
pub(super) fn on_the_cpu(device_type: wgpu::DeviceType, name: &str) -> Option<String> {
    (device_type == wgpu::DeviceType::Cpu).then(|| {
        format!(
            "lumap is drawing without a graphics card ({name}), so the wall may stutter. \
             Update or reinstall the graphics driver, then start lumap again."
        )
    })
}

/// The missed pictures as `/lab/state` gives them.
pub(super) fn missed_json(pace: &pace::Pace, now: Instant) -> serde_json::Value {
    let by: Vec<serde_json::Value> = pace
        .missed
        .counts(now)
        .into_iter()
        .map(|c| {
            serde_json::json!({
                "projector": c.projector,
                "last_minute": c.minute,
                "show": c.show,
                "longest_gap_ms": c.longest.as_secs_f32() * 1000.0,
            })
        })
        .collect();
    serde_json::json!({
        "last_minute": pace.missed.last_minute(now),
        "show": pace.missed.whole_show(),
        "longest_gap_ms": pace.missed.longest_gap().as_secs_f32() * 1000.0,
        "projectors": by,
    })
}

/// The numbers behind the live line's words, for its hover.
pub(super) fn numbers(pace: &pace::Pace, now: Instant) -> String {
    let mut text = format!(
        "{:.0} fps. Missed pictures: {} in the last minute, {} this show; longest gap {:.0} ms.",
        pace.fps(),
        pace.missed.last_minute(now),
        pace.missed.whole_show(),
        pace.missed.longest_gap().as_secs_f32() * 1000.0
    );
    if let Some(c) = pace.costs() {
        let (part, ms) = c.bottleneck();
        let _ = write!(text, " Most of a frame: {part} {ms:.0} ms.");
    }
    text
}

/// A report being saved on a thread of its own: the folder it was saved in, or what went wrong.
pub(super) type ReportJob = std::sync::mpsc::Receiver<Result<PathBuf, String>>;

/// Help, Save a report: writes the report on the last run before this one (this one, when
/// there is no other) beside the log folder and shows it in the file manager. Reading and
/// scrubbing a long show's logs takes a while, so it is done on a thread, never on the frame
/// loop; [`report_done`] says so when it is finished. One report at a time.
pub(super) fn save_report(job: &mut Option<ReportJob>, error: &mut Option<String>) {
    use crate::logging::report;
    if job.is_some() {
        return;
    }
    // Where things are is settled here, as the app knows it now; the work is the thread's.
    let Some(logs) = crate::logging::dir() else {
        *error = Some("Could not save a report: lumap has no log folder on this system".into());
        return;
    };
    let settings_file = crate::settings::settings_path();
    let own = crate::logging::current_run();
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("lumap-report".into())
        .spawn(move || {
            let settings = settings_file.and_then(|path| std::fs::read_to_string(path).ok());
            let who = report::Who::here();
            let out = report::default_folder(&logs);
            let saved = report::save_from(&logs, &out, own, None, settings.as_deref(), &who)
                .or_else(|_| report::save_from(&logs, &out, None, own, settings.as_deref(), &who));
            // A test has no file manager to show it in.
            if let (Ok(folder), false) = (&saved, cfg!(test)) {
                lumap_sources::live_input::os::open_in_file_manager(folder);
            }
            let _ = tx.send(saved);
        });
    match spawned {
        Ok(_) => *job = Some(rx),
        Err(e) => *error = Some(format!("Could not save a report: {e}")),
    }
}

/// Once the report being saved is finished: says where it went, or what went wrong. True
/// while it is still being saved.
pub(super) fn report_done(
    job: &mut Option<ReportJob>,
    toasts: &mut Vec<super::panels::shell::Toast>,
    error: &mut Option<String>,
    now: Instant,
) -> bool {
    let Some(rx) = job.as_ref() else {
        return false;
    };
    let saved = match rx.try_recv() {
        Ok(saved) => saved,
        Err(std::sync::mpsc::TryRecvError::Empty) => return true,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            Err("the report stopped before it was finished".to_string())
        }
    };
    *job = None;
    match saved {
        Ok(folder) => toasts.push(super::panels::shell::Toast {
            text: format!(
                "Report saved: {}",
                folder
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            ),
            born: now,
        }),
        Err(e) => *error = Some(format!("Could not save a report: {e}")),
    }
    false
}

impl LumapApp {
    /// A frame begins (the pace has just been told): counts it, writes the one before when it
    /// was slow, and tells the log when a show file is opened and when a show starts or ends.
    pub(super) fn flight_frame(&mut self, now: Instant) {
        crate::logging::next_frame();
        let on_air = self.editor.show_mode;
        let (parts, gap) = self.pace.last_frame();
        let work: Duration = parts.iter().sum();
        // A show draws without a rest, so the time between two frames is the frame, waiting
        // for the graphics card included. An editor rests between frames: only its work counts.
        let took = if on_air && self.flight.was_live {
            gap
        } else {
            work
        };
        let budget = slow_budget(self.flight.refresh.unwrap_or_else(|| refresh_of(None)));
        self.flight.stats.frame(gap, parts, on_air, took > budget);
        self.flight
            .q_content
            .store(self.editor.sources.content_in_flight(), Ordering::Relaxed);
        self.update_step_down();
        if let Some(passed_over) = self.flight.slow.judge(took, budget, now) {
            self.say_slow_frame(parts, took, work, budget, passed_over, on_air);
        }
        if on_air != self.flight.was_live {
            self.flight.was_live = on_air;
            self.flight.live_from = on_air.then_some(now);
            if on_air {
                self.pace.missed.start_show();
                // A projector that is off has a dark window, or none: it is not showing.
                let lit = self
                    .editor
                    .open_outputs
                    .iter()
                    .filter(|id| self.editor.project.output(id).is_some_and(|o| o.enabled))
                    .count();
                log::info!(
                    target: "lumap::flight",
                    event = flight::SHOW_STARTED,
                    projectors = lit;
                    "the show is live on {}",
                    lumap_core::words::count(lit, "projector")
                );
            } else {
                log::info!(
                    target: "lumap::flight",
                    event = flight::SHOW_ENDED,
                    missed = self.pace.missed.whole_show(),
                    longest_gap_ms = self.pace.missed.longest_gap().as_millis() as u64;
                    "the show ended: {} missed, the longest gap {} ms",
                    lumap_core::words::count(self.pace.missed.whole_show() as usize, "picture"),
                    self.pace.missed.longest_gap().as_millis()
                );
            }
        }
        if !self.flight.told_show.0 || self.flight.told_show.1 != self.editor.path {
            self.flight.told_show = (true, self.editor.path.clone());
            let project = &self.editor.project;
            // The file's name, not its path: a path names the person.
            let name = self
                .editor
                .path
                .as_deref()
                .and_then(std::path::Path::file_name)
                .map_or_else(
                    || "(not saved)".into(),
                    |n| n.to_string_lossy().into_owned(),
                );
            log::info!(
                target: "lumap::flight",
                event = flight::SHOW_OPENED,
                show = name.as_str(),
                projectors = project.outputs.len(),
                surfaces = project.surfaces.len(),
                sources = project.sources.len(),
                cues = project.cues.len();
                "the show {name} is open: {}, {}, {}",
                lumap_core::words::count(project.outputs.len(), "projector"),
                lumap_core::words::count(project.surfaces.len(), "surface"),
                lumap_core::words::count(project.sources.len(), "source")
            );
        }
    }

    /// Updates automatic step-down levels from `late_sources()` and pushes eased look sizes.
    fn update_step_down(&mut self) {
        const STEP_AFTER: u32 = 90;
        const RECOVER_AFTER: u32 = 300;
        let active: Vec<String> = self
            .editor
            .project
            .sources
            .iter()
            .map(|s| s.id.clone())
            .collect();
        let late = self.editor.sources.late_sources().to_vec();
        let changed = self
            .flight
            .step_down
            .observe_late(&active, &late, STEP_AFTER, RECOVER_AFTER);
        if !changed.is_empty() {
            for (id, level) in &changed {
                log::info!(
                    target: "lumap::flight",
                    "step-down: {id} -> {}",
                    level.label()
                );
            }
            self.sync_step_down_look_sizes();
        }
    }

    /// Recomputes per-source `look_sizes` and `rate_divisors` from the current
    /// [`pace::StepDownBook`].
    fn sync_step_down_look_sizes(&mut self) {
        use lumap_core::slow_looks::{ease_dimensions, EaseStage};
        let base = lumap_sources::generator::GENERATOR_SIZE;
        let mut sizes = HashMap::new();
        let mut divisors = HashMap::new();
        for s in &self.editor.project.sources {
            let level = self.flight.step_down.level(&s.id);
            let stage = match level {
                pace::StepDown::Full => continue,
                pace::StepDown::HalfRate => EaseStage::HalfResHalfRate,
                pace::StepDown::QuarterRate => EaseStage::QuarterRate,
            };
            sizes.insert(s.id.clone(), ease_dimensions(base, base, stage));
            divisors.insert(s.id.clone(), level.divisor());
        }
        self.editor.sources.set_look_sizes(sizes);
        self.editor.sources.set_rate_divisors(divisors);
    }

    /// Drains any pending **Lighter** click queued by the editor or live status bar.
    pub(super) fn consume_lighter_source(&mut self, ctx: &eframe::egui::Context) {
        let lighter_key = eframe::egui::Id::unique("lumap.lighter_source");
        let id = ctx.data_mut(|d| {
            let v = d.get_temp::<String>(lighter_key);
            if v.is_some() {
                d.remove::<String>(lighter_key);
            }
            v
        });
        if let Some(id) = id {
            self.handle_lighter_source(&id);
        }
    }

    /// Handles clicking **Lighter** beside a slow source in the status bar.
    pub(super) fn handle_lighter_source(&mut self, id: &str) {
        self.editor.sources.acknowledge_late(id);
        let level = self.flight.step_down.step_lighter(id);
        let mut label = id.to_string();
        let mut lowered_fps = None;
        if let Some(src) = self.editor.project.sources.iter_mut().find(|s| s.id == id) {
            match &mut src.kind {
                lumap_core::project::SourceKind::Generator { pattern, .. } => {
                    label = pattern.label().to_string();
                }
                lumap_core::project::SourceKind::Screen(share) => {
                    if !share.called.is_empty() {
                        label.clone_from(&share.called);
                    }
                    if share.fps > 15 {
                        share.fps = (share.fps / 2).max(15);
                        lowered_fps = Some(share.fps);
                    }
                }
                _ => {}
            }
        }
        self.sync_step_down_look_sizes();
        self.editor.status = if let Some(fps) = lowered_fps {
            self.editor.dirty = true;
            self.editor.sources.sync(&self.editor.project);
            format!("{label}: lowered capture rate to {fps} fps.")
        } else if self.editor.show_mode {
            format!(
                "{label} eased to {}; live show kept running safely.",
                level.label()
            )
        } else {
            format!("{label} eased to {} to lighten load.", level.label())
        };
    }

    /// Writes one slow frame: how long, against what, each part, and the three sources that
    /// have been slowest to draw.
    fn say_slow_frame(
        &self,
        parts: [Duration; 5],
        took: Duration,
        work: Duration,
        budget: Duration,
        passed_over: u32,
        on_air: bool,
    ) {
        let ms = |d: Duration| d.as_secs_f32() * 1000.0;
        let (worst, worst_took) = Part::ALL
            .into_iter()
            .zip(parts)
            .max_by_key(|(_, took)| *took)
            .unwrap_or((Part::Show, Duration::ZERO));
        let heavy = self.editor.sources.heaviest_sources(3);
        let source = |i: usize| heavy.get(i).map_or(("", 0.0), |(id, ms)| (*id, *ms));
        // The card's time comes after the picture's, so this is the last one known.
        let (gpu_ms, gpu_by) = self.flight.stats.card_last().unwrap_or(NOT_MEASURED);
        let named: Vec<String> = heavy
            .iter()
            .map(|(id, ms)| format!("{id} {ms:.1} ms"))
            .collect();
        // A slow frame of a live show is a warning; of an editor, a note.
        let level = if on_air {
            log::Level::Warn
        } else {
            log::Level::Info
        };
        log::log!(
            target: "lumap::flight",
            level,
            event = flight::FRAME_SLOW,
            part = worst.name(),
            part_ms = ms(worst_took),
            took_ms = ms(took),
            budget_ms = ms(budget),
            work_ms = ms(work),
            show_ms = ms(parts[Part::Show as usize]),
            camera_ms = ms(parts[Part::Camera as usize]),
            upkeep_ms = ms(parts[Part::Upkeep as usize]),
            panels_ms = ms(parts[Part::Panels as usize]),
            windows_ms = ms(parts[Part::Windows as usize]),
            gpu_ms = gpu_ms,
            gpu_by = gpu_by,
            source1 = source(0).0,
            source1_ms = source(0).1,
            source2 = source(1).0,
            source2_ms = source(1).1,
            source3 = source(2).0,
            source3_ms = source(2).1,
            passed_over = passed_over,
            on_air = on_air;
            "a frame took {:.0} ms (budget {:.0}): {} {:.0} ms; heaviest sources: {}{}",
            ms(took),
            ms(budget),
            worst.name(),
            ms(worst_took),
            if named.is_empty() {
                "none".to_string()
            } else {
                named.join(", ")
            },
            if passed_over == 0 {
                String::new()
            } else {
                format!("; {passed_over} more slow frames since the last one written")
            }
        );
    }

    /// The projector windows have been drawn: notes the time for each, and counts the
    /// pictures it missed since the one before (while a show is on).
    pub(super) fn flight_pictures(&mut self, now: Instant) {
        let on_air = self.editor.show_mode;
        let mut shortest: Option<Duration> = None;
        let mut rates_hz = Vec::new();
        for id in self.wall.keys() {
            let mhz = self
                .editor
                .project
                .output(id)
                .and_then(|o| super::displays::placed_on_index(o, &self.monitors))
                .and_then(|(_, m)| refresh_mhz(&m.name));
            if let Some(mhz) = mhz {
                #[allow(clippy::cast_precision_loss)]
                rates_hz.push(mhz as f32 / 1000.0);
            }
            let refresh = refresh_of(mhz);
            shortest = Some(shortest.map_or(refresh, |s| s.min(refresh)));
            let n = self.pace.missed.drawn(id, now, refresh, on_air);
            self.flight.stats.missed(id, n);
        }
        self.flight.refresh = shortest;
        self.flight.max_hz = lumap_core::slow_looks::fastest_output_hz(&rates_hz);
        let wall = &self.wall;
        self.pace.missed.keep_only(|id| wall.contains_key(id));
    }
}

/// The thread that writes the heartbeat.
pub(super) struct Sampler {
    stop: Arc<(Mutex<bool>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

impl Sampler {
    fn spawn(
        stats: Stats,
        heartbeat: Heartbeat,
        q_content: Arc<AtomicUsize>,
        mut lost: LostWatch,
    ) -> Self {
        let stop = Arc::new((Mutex::new(false), Condvar::new()));
        let stopper = Arc::clone(&stop);
        let thread = std::thread::Builder::new()
            .name("lumap-heartbeat".into())
            .spawn(move || {
                let _doing = flight::thread("heartbeat", "sampling once a second");
                let mut machine = Machine::new();
                if let Some(machine) = &machine {
                    let os_version = Machine::os_version();
                    log::info!(
                        target: "lumap::flight",
                        event = flight::RUN_MACHINE,
                        os_version = os_version.as_str(),
                        cpus = machine.cpus(),
                        memory_mb = machine.memory_mb();
                        "on {os_version}, {} processors, {} MB of memory",
                        machine.cpus(),
                        machine.memory_mb()
                    );
                }
                let mut idle = Idle::default();
                let (lock, cvar) = &*stopper;
                loop {
                    let stopped = lock.lock().unwrap_or_else(PoisonError::into_inner);
                    let (stopped, _) = cvar
                        .wait_timeout_while(stopped, HEARTBEAT_EVERY, |stopped| !*stopped)
                        .unwrap_or_else(PoisonError::into_inner);
                    if *stopped {
                        return;
                    }
                    drop(stopped);
                    // Ends this process when it starts lumap again.
                    lumap_session::recover::after_device_lost(&mut lost);
                    let load = machine.as_mut().map(Machine::sample).unwrap_or_default();
                    beat(
                        log::logger(),
                        &stats,
                        &heartbeat,
                        &load,
                        &q_content,
                        &mut idle,
                    );
                }
            })
            .ok();
        Self { stop, thread }
    }
}

impl Drop for Sampler {
    fn drop(&mut self) {
        let (lock, cvar) = &*self.stop;
        *lock.lock().unwrap_or_else(PoisonError::into_inner) = true;
        cvar.notify_all();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What a line says of the graphics card when nothing was measured: a number that is not one is
/// `null` in the JSON file, so it is never read as zero.
const NOT_MEASURED: (f32, &str) = (f32::NAN, "none");

/// Writes one heartbeat to `logger` from the last second's counters and the load just read. Returns
/// whether it was written (an app at rest writes one in ten).
fn beat(
    logger: &dyn log::Log,
    stats: &Stats,
    heartbeat: &Heartbeat,
    load: &Load,
    q_content: &AtomicUsize,
    idle: &mut Idle,
) -> bool {
    let second = stats.second();
    let stuck = heartbeat.stuck_in(HEARTBEAT_EVERY);
    if !idle.write(second.frames, stuck.is_some()) {
        return false;
    }
    let part = if second.frames == 0 {
        ""
    } else {
        second.part.name()
    };
    let (gpu_ms, gpu_by) = second.card.map_or(NOT_MEASURED, |c| (c.ms, c.by));
    log::info!(
        logger: logger,
        target: "lumap::flight",
        event = flight::HEARTBEAT,
        frames = second.frames,
        frame_ms = second.median_ms,
        slowest_ms = second.slowest_ms,
        part = part,
        part_ms = second.part_ms,
        gpu_ms = gpu_ms,
        gpu_slowest_ms = second.card.map_or(f32::NAN, |c| c.slowest_ms),
        gpu_by = gpu_by,
        on_air = second.on_air,
        slow_frames = second.slow,
        missed = second.missed,
        missed_by = second.missed_by.as_str(),
        cpu = load.lumap_cpu,
        machine_cpu = load.machine_cpu,
        others_cpu = load.others_cpu(),
        mem_mb = load.lumap_mb,
        free_mb = load.free_mb,
        q_content = q_content.load(Ordering::Relaxed),
        log_dropped = crate::logging::dropped(),
        stuck_part = stuck.unwrap_or(""),
        stuck_ms = if stuck.is_some() { heartbeat.since_last().as_millis() as u64 } else { 0 };
        "{} frames, median {:.1} ms, slowest {:.1} ms; lumap {:.0} % of the processors, \
         everything else {:.0} %; {} MB",
        second.frames,
        second.median_ms,
        second.slowest_ms,
        load.lumap_cpu,
        load.others_cpu(),
        load.lumap_mb
    );
    true
}

#[cfg(test)]
#[path = "flight_card_tests.rs"]
mod card_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_display_s_refresh_rate_is_kept_by_its_name() {
        displays_listed(
            [
                ("flight-test-fast".to_string(), Some(120_000)),
                ("flight-test-silent".to_string(), None),
            ]
            .into_iter(),
        );
        assert_eq!(refresh_mhz("flight-test-fast"), Some(120_000));
        assert_eq!(refresh_mhz("flight-test-silent"), None);
        assert_eq!(refresh_mhz("flight-test-unknown"), None);
    }

    #[test]
    fn the_freeze_log_names_the_parts_a_frame_came_through() {
        assert_eq!(came_through(&[]), "nothing came before it");
        assert_eq!(came_through(&["a"]), "nothing came before it");
        assert_eq!(
            came_through(&["a", "b", "c", "d", "e", "stuck here"]),
            "it came there through b, then c, then d, then e"
        );
    }

    #[test]
    fn a_heartbeat_is_written_while_frames_are_drawn_and_thinned_at_rest() {
        let stats = Stats::default();
        let heartbeat = Heartbeat::new();
        let q = AtomicUsize::new(2);
        let mut idle = Idle::default();
        let out = log::logger();
        let load = Load::default();
        stats.frame(
            Duration::from_millis(16),
            [Duration::from_millis(2); 5],
            true,
            false,
        );
        assert!(beat(out, &stats, &heartbeat, &load, &q, &mut idle));
        // Nothing drawn since, and nothing stuck: the first second at rest is written, the
        // ones after it are not.
        assert!(beat(out, &stats, &heartbeat, &load, &q, &mut idle));
        assert!(!beat(out, &stats, &heartbeat, &load, &q, &mut idle));
        said_hang(Hang::Began {
            part: "the panels",
            since: Duration::from_secs(2),
        });
        said_hang(Hang::Ended {
            part: "the panels",
            lasted: Duration::from_secs(3),
        });
    }

    #[test]
    fn the_numbers_behind_the_live_line_and_the_lab_s_state() {
        let mut pace = pace::Pace::default();
        let start = Instant::now();
        let refresh = refresh_of(None);
        pace.missed.drawn("left", start, refresh, true);
        let now = start + Duration::from_millis(50);
        pace.missed.drawn("left", now, refresh, true);
        let said = numbers(&pace, now);
        assert!(
            said.contains("Missed pictures: 2 in the last minute, 2 this show; longest gap 50 ms."),
            "{said}"
        );
        let json = missed_json(&pace, now);
        assert_eq!(json["last_minute"], 2);
        assert_eq!(json["show"], 2);
        assert_eq!(json["projectors"][0]["projector"], "left");
        assert_eq!(json["projectors"][0]["last_minute"], 2);
    }

    #[test]
    #[allow(clippy::unwrap_used)]
    fn drawing_on_the_processor_is_said_and_a_graphics_card_is_not() {
        let said = on_the_cpu(wgpu::DeviceType::Cpu, "Microsoft Basic Render Driver").unwrap();
        assert!(said.contains("without a graphics card"), "{said}");
        assert!(said.contains("Microsoft Basic Render Driver"), "{said}");
        for real in [
            wgpu::DeviceType::DiscreteGpu,
            wgpu::DeviceType::IntegratedGpu,
            wgpu::DeviceType::VirtualGpu,
            wgpu::DeviceType::Other,
        ] {
            assert_eq!(on_the_cpu(real, "card"), None, "{real:?}");
        }
        let mut flight = Flight::default();
        assert_eq!(flight.drawing_on_cpu(), None);
        flight.cpu = on_the_cpu(wgpu::DeviceType::Cpu, "llvmpipe");
        assert!(flight
            .drawing_on_cpu()
            .is_some_and(|s| s.contains("llvmpipe")));
    }

    #[test]
    fn a_lost_graphics_card_raises_the_flag_the_heartbeat_restarts_from() {
        use lumap_session::recover::Lost;
        let lost = DeviceLost::default();
        let mut watch = LostWatch::new(lost.clone());
        // lumap closing destroys its own device: that is no reason to start again.
        device_lost(&lost, wgpu::DeviceLostReason::Destroyed, "closing");
        assert!(!lost.is_lost());
        assert_eq!(watch.handle(&[], 1000), Lost::Fine);
        // A driver reset, as wgpu reports it to the callback `take_off` sets.
        device_lost(&lost, wgpu::DeviceLostReason::Unknown, "device lost");
        assert!(lost.is_lost());
        assert_eq!(watch.handle(&[], 1000), Lost::Restart);
        // A lumap that already started itself again three times in half an hour stops.
        let capped: Vec<std::ffi::OsString> = ["--resumed-at=990", "--resumed-before=100,500"]
            .iter()
            .map(std::ffi::OsString::from)
            .collect();
        assert_eq!(LostWatch::new(lost).handle(&capped, 1000), Lost::GiveUp);
    }

    #[test]
    fn step_down_book_eases_and_recovers_slow_sources() {
        let mut flight = Flight::default();
        let active = vec!["winter".to_string()];
        let late = vec!["winter".to_string()];
        assert_eq!(flight.step_down.level("winter"), pace::StepDown::Full);
        assert!(flight
            .step_down
            .observe_late(&active, &late, 2, 2)
            .is_empty());
        assert_eq!(
            flight.step_down.observe_late(&active, &late, 2, 2),
            vec![("winter".into(), pace::StepDown::HalfRate)]
        );
        assert_eq!(
            flight.step_down.step_lighter("winter"),
            pace::StepDown::QuarterRate
        );
        assert!(flight.step_down.observe_late(&active, &[], 2, 2).is_empty());
        assert_eq!(
            flight.step_down.observe_late(&active, &[], 2, 2),
            vec![("winter".into(), pace::StepDown::HalfRate)]
        );
    }

    #[test]
    fn max_refresh_hz_uses_fastest_output_and_clamps() {
        let mut flight = Flight::default();
        assert_eq!(flight.max_refresh_hz(), None);
        flight.refresh = Some(Duration::from_secs_f32(1.0 / 120.0));
        assert!((flight.max_refresh_hz().unwrap_or(0.0) - 120.0).abs() < 0.1);
        flight.max_hz = lumap_core::slow_looks::fastest_output_hz(&[60.0, 120.0]);
        assert_eq!(flight.max_refresh_hz(), Some(120.0));
        flight.max_hz = lumap_core::slow_looks::fastest_output_hz(&[480.0]);
        assert_eq!(flight.max_refresh_hz(), Some(240.0));
    }
}
