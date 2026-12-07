//! A scan as it runs. For each projector: show white, black and every Gray-code stripe pattern
//! (each with its inverse) full-screen while the other projectors stay black; for each pattern
//! wait until the camera has had time to see it, then take the median of a few fresh frames and
//! hand it to the decoder. A worker thread decodes, analyses and saves each projector's scan
//! while the next projector is photographed.
//!
//! Three kinds share the machinery: a full scan, a quick drift check (only the coarse stripes,
//! about two seconds a projector) and a re-align (a full scan whose result moves every surface
//! on the projector from where the old scan saw it to where the new one does).

use super::data::ScanData;
use super::detail::Detail;
use super::sync::{self, thumbnail, Watch};
use crate::editor::camera::{self, CameraHub};
use crate::editor::Editor;
use lumap_sources::Frame;
use lumap_vision::graycode::{Axis, DecodeSettings, Decoder, GrayCode, PatternFrame};
use lumap_vision::{realign, Gray, Rgba};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The least time a pattern stays up before frames count.
const SETTLE: Duration = Duration::from_millis(150);
/// The longest wait for the picture to hold still after it changed (auto-exposure settling: a
/// phone's camera takes a couple of seconds after a big change in light).
const STEADY_WAIT: Duration = Duration::from_millis(3000);
/// After a change shows up, the least time before the picture can count as still: phones smooth
/// their video over time, so a new pattern fades in over several frames that each look nearly
/// like the last.
const AFTER_CHANGE: Duration = Duration::from_millis(450);
/// Frames in a row that must agree before the picture counts as still.
const STEADY_FRAMES: u32 = 2;
/// How long the camera must have been sending pictures before the first pattern: a phone used
/// as a webcam shows a loading spinner, then black, while its stream starts.
const WARM_UP: Duration = Duration::from_millis(2500);
/// Fresh frames whose median makes one photo.
const FRAMES_PER_PATTERN: usize = 3;
/// No new camera frame for this long ends the scan. A phone's stream can stop for several
/// seconds on a busy computer and pick up again, so this is not short.
const STALL: Duration = Duration::from_secs(15);
/// White up this long without the camera showing it is worth telling the user about.
const OVERDUE: Duration = Duration::from_secs(5);
/// How long a scan waits for a picture that went blank part-way (a phone that paused or lost
/// its connection) to come back.
const BLANK_DROP: Duration = Duration::from_secs(30);
/// How long the projector is black before the first white. After it, white arriving is light
/// coming on: a change no camera misses however late it shows it, and one that nothing shown
/// before the scan can pass for.
const LEAD_IN: Duration = Duration::from_millis(1500);
/// How long that white may take to show before the camera is called blind to the projector. A
/// phone streamed to a computer busy with other work has been seen 24 seconds behind; a wrong
/// "blind" fails the scan, a slow camera only costs time.
const WHITE_WAIT: Duration = Duration::from_secs(45);
/// The least black gets to show after white did: it is waited for twice the camera's lag, and
/// never less than this.
const BLIND_WAIT: Duration = Duration::from_secs(10);
/// How long a stripe pattern that is sure to show in the camera's picture is waited for before
/// it is photographed unseen. A phone's stream on a busy computer freezes for seconds at a
/// time; a photo taken while it is frozen shows the pattern before. A camera that runs further
/// behind than this gets two and a half times its lag.
const PATIENCE: Duration = Duration::from_secs(20);
/// Stripes a drift check uses per axis.
const DRIFT_BITS: u32 = 4;
/// A camera that moved more than this (see `realign::camera_moved`) needs a new scan.
pub const CAMERA_MOVED: f64 = 0.25;

/// What a scan is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A full scan: the projector's-eye photo, surfaces found, blends measured.
    Full,
    /// A quick check that projectors are still where they were scanned.
    Drift,
    /// A full scan that then moves every surface to follow its projector.
    Realign,
}

/// Where a scan has got to.
#[derive(Debug, Clone, PartialEq)]
pub enum Phase {
    /// Photographing patterns.
    Showing,
    /// Every photo taken; workers decoding.
    Decoding,
    /// Finished; results ready to adopt.
    Done,
    /// Stopped by a problem, explained.
    Failed(String),
    /// Stopped by the user.
    Cancelled,
    /// Paused before the stripes: the camera's view needs fixing first (the advice, worst
    /// first). The projector stays white so the camera can be aimed.
    Adjust(Vec<String>),
}

/// Progress for the scan sheet and the lab.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    /// Projector being photographed.
    pub projector: String,
    /// Its position, from 0.
    pub index: usize,
    /// How many projectors.
    pub of: usize,
    /// Patterns photographed for this projector.
    pub frame: usize,
    /// Patterns in all for this projector.
    pub frames: usize,
    /// Where the scan is.
    pub phase: Phase,
}

/// How far a projector drifted since its scan.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftReport {
    /// The projector.
    pub projector: String,
    /// Mean movement in projector pixels.
    pub mean: f64,
    /// Largest movement in projector pixels.
    pub max: f64,
    /// 0 = the camera sees the same room, 1 = a different view.
    pub camera_moved: f64,
}

/// What to do with a fresh camera frame while a pattern is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ready {
    /// Not yet: the camera does not show the pattern, or is still settling.
    Wait,
    /// Photograph it.
    Collect,
    /// The camera does not see this projector at all.
    Blind,
}

type WorkerResult = Result<Finished, String>;

/// A worker's answer.
enum Finished {
    Scan(Box<ScanData>),
    Drift(DriftReport),
}

/// One scan in progress.
pub struct ScanSession {
    /// What it is for.
    pub kind: Kind,
    camera: String,
    projectors: Vec<(String, u32, u32)>,
    current: usize,
    code: Option<GrayCode>,
    decoder: Option<Decoder>,
    frame: usize,
    shown: bool,
    shown_at: Instant,
    seen_at_show: u64,
    collected: Vec<Arc<Frame>>,
    collected_seen: u64,
    last_seen: u64,
    last_new_frame: Instant,
    white_color: Option<Rgba>,
    /// What the camera saw when the pattern went up (a small grey thumbnail).
    reference: Option<Vec<u8>>,
    /// The previous fresh frame's thumbnail, for the holding-still test.
    previous: Option<Vec<u8>>,
    /// When the camera started showing the new pattern.
    changed_at: Option<Instant>,
    /// The camera's lag behind the projector: the median of every clear change measured.
    lag: Option<Duration>,
    /// Each lag measured so far.
    lags: Vec<Duration>,
    /// Frames in a row the picture has held still.
    still: u32,
    /// When the black before this projector's white went up.
    led: Option<Instant>,
    /// Fresh white→black visibility proofs attempted for the current projector.
    visibility_retries: u8,
    /// When the camera was first seen sending pictures in this scan.
    live_since: Option<Instant>,
    /// The camera's photos of the projector white and black.
    white_gray: Option<Gray>,
    black_gray: Option<Gray>,
    /// The framing check of those photos.
    framing: Option<lumap_vision::framing::Framing>,
    /// Scan even though the framing check found problems.
    accept_framing: bool,
    /// Where the projector's light lands in the camera's picture: all that is watched for
    /// stripes arriving and holding still.
    watch: Option<Watch>,
    /// The same place pixel by pixel: sees the stripes too fine for a thumbnail arrive.
    detail: Option<Detail>,
    /// Since when the camera has sent a blank picture instead of the room.
    blank_since: Option<Instant>,
    /// This pattern's wait began again after a blank picture: the camera may have changed to
    /// it unseen, so there may be no change left to wait for.
    after_blank: bool,
    /// The white photo showed enough of the room for a blank picture to mean a lost camera.
    white_lively: bool,
    /// The contrast of the last stripe pair photographed on each axis (X, Y).
    pair_contrast: [Option<f64>; 2],
    /// The pair being photographed is a second attempt.
    reshot: bool,
    /// When this projector's first pattern went up, and what happened along the way.
    began: Instant,
    tally: sync::Tally,
    /// The photo of the last stripe pattern, waiting for its inverse.
    last_pattern: Option<Gray>,
    /// The picture the scan sheet fills in.
    preview: Option<super::preview::Preview>,
    workers: Vec<Receiver<WorkerResult>>,
    scans: Vec<ScanData>,
    drifts: Vec<DriftReport>,
    /// Projectors that could not be scanned, and why.
    problems: Vec<String>,
    restore_open: Vec<String>,
    phase: Phase,
    root: PathBuf,
}

impl ScanSession {
    /// Starts scanning `projectors` (ids) with `camera`, keeping the results under `root`.
    pub fn start(
        kind: Kind,
        editor: &Editor,
        projectors: &[String],
        camera: &str,
        root: PathBuf,
        now: Instant,
    ) -> Self {
        let projectors = projectors
            .iter()
            .filter_map(|id| {
                editor
                    .project
                    .output(id)
                    .map(|o| (o.id.clone(), o.width, o.height))
            })
            .collect::<Vec<_>>();
        let phase = if projectors.is_empty() {
            Phase::Failed("There is no projector to scan.".into())
        } else {
            Phase::Showing
        };
        Self {
            kind,
            camera: camera.to_string(),
            projectors,
            current: 0,
            code: None,
            decoder: None,
            frame: 0,
            shown: false,
            shown_at: now,
            seen_at_show: 0,
            collected: Vec::new(),
            collected_seen: 0,
            last_seen: 0,
            last_new_frame: now,
            white_color: None,
            reference: None,
            previous: None,
            changed_at: None,
            lag: None,
            lags: Vec::new(),
            still: 0,
            led: None,
            visibility_retries: 0,
            live_since: None,
            white_gray: None,
            black_gray: None,
            framing: None,
            accept_framing: false,
            watch: None,
            detail: None,
            blank_since: None,
            after_blank: false,
            white_lively: false,
            pair_contrast: [None; 2],
            reshot: false,
            began: now,
            tally: sync::Tally::default(),
            last_pattern: None,
            preview: None,
            workers: Vec::new(),
            scans: Vec::new(),
            drifts: Vec::new(),
            problems: Vec::new(),
            restore_open: editor.open_outputs.clone(),
            phase,
            root,
        }
    }

    /// Where it is.
    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    /// True once it stopped, for whatever reason.
    pub fn finished(&self) -> bool {
        matches!(
            self.phase,
            Phase::Done | Phase::Failed(_) | Phase::Cancelled
        )
    }

    /// Progress for the sheet.
    pub fn progress(&self) -> Progress {
        let (projector, frames) = self
            .projectors
            .get(self.current.min(self.projectors.len().saturating_sub(1)))
            .map_or((String::new(), 0), |(id, w, h)| {
                (id.clone(), self.code_for(*w, *h).frames().len())
            });
        Progress {
            projector,
            index: self.current.min(self.projectors.len()),
            of: self.projectors.len(),
            frame: self.frame,
            frames,
            phase: self.phase.clone(),
        }
    }

    /// Drift reports of a finished drift check.
    pub fn drifts(&self) -> &[DriftReport] {
        &self.drifts
    }

    /// What the framing check found for the projector being scanned.
    pub fn framing(&self) -> Option<&lumap_vision::framing::Framing> {
        self.framing.as_ref()
    }

    /// The picture filling in as stripes are read.
    pub fn preview(&self) -> Option<&super::preview::Preview> {
        self.preview.as_ref()
    }

    /// After fixing the camera: photographs white and black again and checks again.
    pub fn retry(&mut self) {
        if matches!(self.phase, Phase::Adjust(_)) {
            self.phase = Phase::Showing;
            self.code = None;
            self.decoder = None;
            self.shown = false;
            self.framing = None;
            self.preview = None;
        }
    }

    /// Scans with the camera as it is, problems and all.
    pub fn accept(&mut self) {
        if matches!(self.phase, Phase::Adjust(_)) {
            self.accept_framing = true;
            self.phase = Phase::Showing;
            self.shown = false;
            self.led = None;
        }
    }

    /// Projectors that could not be scanned, and why (the others still were).
    pub fn problems(&self) -> &[String] {
        &self.problems
    }

    /// The camera's measured lag behind the projectors.
    pub fn lag(&self) -> Option<Duration> {
        self.lag
    }

    /// How unevenly the camera lags (see `sync::jitter`).
    pub fn jitter(&self) -> Duration {
        sync::jitter(&self.lags)
    }

    /// True while the camera sends a blank picture instead of the room and the scan waits.
    pub fn camera_blank(&self) -> bool {
        self.blank_since.is_some() && self.phase == Phase::Showing
    }

    /// True while the wall has been white for a while and the camera has yet to show it.
    pub fn light_overdue(&self, now: Instant) -> bool {
        let waiting = self.frame == 0 && self.shown && self.changed_at.is_none();
        waiting && self.phase == Phase::Showing && now.duration_since(self.shown_at) >= OVERDUE
    }

    /// Stops it, putting the projectors back the way they were.
    pub fn cancel(&mut self, editor: &mut Editor) {
        if !self.finished() {
            self.phase = Phase::Cancelled;
        }
        self.restore(editor);
    }

    fn code_for(&self, w: u32, h: u32) -> GrayCode {
        match self.kind {
            Kind::Drift => GrayCode::coarse(w, h, DRIFT_BITS),
            Kind::Full | Kind::Realign => GrayCode::new(w, h),
        }
    }

    fn fail(&mut self, editor: &mut Editor, why: &str) {
        self.phase = Phase::Failed(why.to_string());
        self.restore(editor);
    }

    fn restore(&mut self, editor: &mut Editor) {
        editor.scan_pattern = None;
        editor.open_outputs.clone_from(&self.restore_open);
    }

    /// Advances the scan; call once per frame.
    pub fn tick(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) {
        match self.phase {
            Phase::Showing => self.show(editor, hub, now),
            Phase::Decoding => self.collect_workers(editor),
            Phase::Adjust(_) => {
                // Keep the camera running so the sheet can show what it sees while aiming.
                let _ = hub.ensure(&self.camera, now);
            }
            Phase::Done | Phase::Failed(_) | Phase::Cancelled => {}
        }
    }

    fn show(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) {
        if editor.show_mode {
            self.fail(editor, "Show mode started, so the scan stopped.");
            return;
        }
        let Some(stream) = hub.ensure_through_black(&self.camera, now) else {
            self.fail(editor, "The camera is not available.");
            return;
        };
        if let Some(e) = stream.error() {
            self.fail(editor, &format!("The camera stopped: {e}"));
            return;
        }
        let Some((id, w, h)) = self.projectors.get(self.current).cloned() else {
            self.phase = Phase::Decoding;
            editor.scan_pattern = None;
            return;
        };
        if !editor.open_outputs.contains(&id) {
            editor.open_outputs.push(id.clone());
        }
        if self.code.is_none() {
            let code = self.code_for(w, h);
            let (cw, ch) = stream.size();
            self.decoder = Some(Decoder::new(&code, cw, ch));
            self.code = Some(code);
            self.frame = 0;
            self.shown = false;
            self.led = None;
            self.white_color = None;
            self.watch = None;
            self.detail = None;
            self.pair_contrast = [None; 2];
            self.reshot = false;
            self.began = now;
            self.tally = sync::Tally::default();
        }
        let seen = stream.frames_seen();
        if seen == self.last_seen {
            if now.duration_since(self.last_new_frame) > STALL {
                self.fail(
                    editor,
                    "The camera stopped sending pictures. If it is a phone, check it is unlocked \
                     and still linked to this computer, then scan again.",
                );
                return;
            }
        } else {
            self.last_seen = seen;
            self.last_new_frame = now;
        }
        if seen > 0 {
            self.live_since.get_or_insert(now);
        }
        if self
            .live_since
            .is_none_or(|t| now.duration_since(t) < WARM_UP)
        {
            return;
        }
        if !self.shown && self.frame == 0 {
            if self.led.is_none() {
                self.led = Some(now);
                editor.scan_pattern =
                    Some((id.clone(), Arc::new(Frame::solid(w, h, [0, 0, 0, 255]))));
            }
            if self.led.is_some_and(|t| now.duration_since(t) < LEAD_IN) {
                return;
            }
        }
        let Some(code) = &self.code else { return };
        let frames = code.frames().to_vec();
        if !self.shown {
            let gray = code.render(&frames[self.frame]);
            editor.scan_pattern = Some((id, Arc::new(gray_frame(&gray))));
            self.shown = true;
            self.shown_at = now;
            self.seen_at_show = seen;
            self.collected.clear();
            self.collected_seen = seen;
            let showing = stream.latest();
            self.reference = showing.as_ref().map(|f| thumbnail(f));
            if let Some(d) = &mut self.detail {
                d.pattern_up(showing.as_deref());
            }
            self.after_blank = false;
            self.previous = None;
            self.changed_at = None;
            self.still = 0;
            return;
        }
        if now.duration_since(self.shown_at) < SETTLE || seen <= self.collected_seen {
            return;
        }
        self.collected_seen = seen;
        let Some(fresh) = stream.latest() else { return };
        if self.waiting_out_blank(editor, &fresh, frames[self.frame], now) {
            return;
        }
        match self.ready(&fresh, frames[self.frame], now) {
            Ready::Wait => return,
            Ready::Collect => {}
            Ready::Blind => {
                if frames[self.frame] == PatternFrame::Black && self.visibility_retries < 2 {
                    // A phone can hand us a frame from after black was already presented (or
                    // briefly refocus/reconnect), making white→black look unchanged. Rebuild the
                    // decoder and establish a new white baseline before declaring it invisible.
                    self.visibility_retries += 1;
                    self.retry_visibility(editor);
                } else {
                    let blank =
                        lumap_vision::feed::is_blank(fresh.width, fresh.height, &fresh.rgba);
                    log::warn!(target: "lumap::scan", "{id}: the camera never showed the projector's light change (camera picture blank: {blank})");
                    self.problems.push(if blank {
                        format!(
                            "The camera is sending a blank picture, so lumap could not see \
                             {id}'s light. If it is a phone, unlock it and keep its camera open \
                             on screen; otherwise check that nothing covers the lens. The \
                             previous calibration is unchanged."
                        )
                    } else {
                        format!(
                            "The camera did not see {id}'s light go on and off. Check that \
                             {id}'s window is on its projector, that the camera shows the wall \
                             it lights, and that its picture has not frozen. The previous \
                             calibration is unchanged."
                        )
                    });
                    self.next_projector(editor);
                }
                return;
            }
        }
        self.collected.push(fresh);
        if self.collected.len() < FRAMES_PER_PATTERN {
            return;
        }
        let Some(photo) = camera::median(&self.collected) else {
            return;
        };
        if frames[self.frame] == PatternFrame::White {
            let lively = lumap_vision::feed::liveliness(photo.width, photo.height, &photo.data);
            self.white_lively = lively >= 2.0 * lumap_vision::feed::BLANK;
            self.white_color = Some(photo.clone());
        }
        if std::env::var_os("LUMAP_SCAN_DEBUG").is_some() {
            // Every photographed pattern, for looking at what the camera really saw.
            let dir = self.root.join(&id).join("captures");
            let path = dir.join(format!("{:02}.png", self.frame));
            let (w, h, data) = (photo.width, photo.height, photo.data.clone());
            std::thread::spawn(move || {
                let _ = std::fs::create_dir_all(&dir);
                if let Some(img) = image::RgbaImage::from_raw(w, h, data) {
                    let _ = img.save(path);
                }
            });
        }
        let gray = Gray::from_rgba(&photo);
        let pattern = frames[self.frame];
        log::debug!(
            target: "lumap::scan",
            "{id}: {} of {} {pattern:?} photographed {} ms after it went up",
            self.frame + 1,
            frames.len(),
            now.duration_since(self.shown_at).as_millis()
        );
        if self.visibility_retries < 2 && self.baseline_broken(pattern, &gray) {
            // Every stripe would be read against a white or a black that was not on the wall.
            log::info!(target: "lumap::scan", "{id}: stripes differ by more than white and black did; photographing white and black again");
            self.visibility_retries += 1;
            self.retry_visibility(editor);
            return;
        }
        if self.late_pair(&id, pattern, &gray) {
            // Back to this pair's pattern: both photos again, with a longer wait.
            self.frame -= 1;
            self.shown = false;
            return;
        }
        if let Some(d) = &mut self.decoder {
            d.add(self.frame, &gray);
        }
        self.frame += 1;
        self.shown = false;
        if self.read(editor, &id, pattern, gray) {
            return;
        }
        if self.frame >= frames.len() {
            log::info!(
                target: "lumap::scan",
                "{id}: {}",
                self.tally.summary(frames.len(), now.duration_since(self.began), &self.lags)
            );
            self.dispatch(editor, &id);
            self.current += 1;
            self.code = None;
            self.decoder = None;
            if self.current >= self.projectors.len() {
                self.phase = Phase::Decoding;
                editor.scan_pattern = None;
            }
        }
    }

    /// Uses each photo beyond the decoder: white and black give the framing check (and may
    /// pause the scan for the camera to be fixed); each stripe and its inverse sharpen the
    /// preview. Returns true when the scan paused.
    fn read(&mut self, editor: &mut Editor, id: &str, pattern: PatternFrame, gray: Gray) -> bool {
        match pattern {
            PatternFrame::White => self.white_gray = Some(gray),
            PatternFrame::Black => {
                self.black_gray = Some(gray);
                if let (Some(w), Some(b)) = (&self.white_gray, &self.black_gray) {
                    let framing = lumap_vision::framing::check(w, b);
                    self.watch = Watch::from_footprint(&framing.footprint);
                    self.detail = Detail::new(w, b, &framing.footprint);
                    self.preview = Some(super::preview::Preview::new(&framing.footprint, w, b));
                    let advice: Vec<String> = framing.problems.iter().map(|p| p.advice()).collect();
                    let blind = framing.problems.iter().any(|p| p.is_blocking());
                    self.framing = Some(framing);
                    if !advice.is_empty() && (!self.accept_framing || blind) {
                        // Light the wall so the camera can be aimed by eye, and wait.
                        let (w, h) = self
                            .projectors
                            .get(self.current)
                            .map_or((1, 1), |(_, w, h)| (*w, *h));
                        editor.scan_pattern =
                            Some((id.to_string(), Arc::new(Frame::solid(w, h, [255; 4]))));
                        self.accept_framing = self.accept_framing && !blind;
                        self.frame = 0;
                        self.phase = Phase::Adjust(advice);
                        return true;
                    }
                }
            }
            PatternFrame::Bit {
                inverted: false, ..
            } => self.last_pattern = Some(gray),
            PatternFrame::Bit {
                axis,
                inverted: true,
                ..
            } => {
                if let (Some(p), Some(a), Some(w), Some(b)) = (
                    &mut self.preview,
                    &self.last_pattern,
                    &self.white_gray,
                    &self.black_gray,
                ) {
                    p.add(axis, a, &gray, w, b);
                }
            }
        }
        false
    }

    /// Decides, frame by frame, when the camera shows the pattern that is up and holds it still.
    /// First the picture must change from what the camera showed when the pattern went up:
    /// coarse stripes in a thumbnail, finer ones pixel by pixel (`detail`). Only stripes finer
    /// than the camera can see change nothing, and count once the camera's lag has passed.
    /// Then two frames in a row must agree (auto-exposure settling). A camera that does not
    /// react when its projector goes from white to black cannot see it.
    fn ready(&mut self, fresh: &Arc<Frame>, pattern: PatternFrame, now: Instant) -> Ready {
        let small = thumbnail(fresh);
        let waited = now.duration_since(self.shown_at);
        // Stripes are judged only where the projector's light lands, so nothing else in the
        // camera's view (a television, a window, a person) can pass for a pattern or keep the
        // picture from holding still. White and black are what find that place, and inside it
        // they differ in brightness alone, so they are judged over the whole picture.
        let watch = match pattern {
            PatternFrame::Bit { .. } => self.watch.as_ref(),
            PatternFrame::White | PatternFrame::Black => None,
        };
        if self.changed_at.is_none() {
            // No picture yet when the pattern went up: the first one is what to compare with.
            let Some(reference) = &self.reference else {
                self.reference = Some(small);
                return Ready::Wait;
            };
            // Before half the known lag has passed, a change is the camera adjusting, not the
            // pattern arriving.
            let too_soon = self.lag.is_some_and(|lag| waited < lag / 2);
            let sharp = matches!(pattern, PatternFrame::Bit { .. })
                && self.detail.as_mut().is_some_and(|d| d.arrived(fresh));
            let mut moved = !too_soon && (sharp || sync::arrived(reference, &small, watch));
            // White follows black, so it arrives as light coming on. Any other change is that
            // black, or what was on the wall before the scan, still on its way: white is looked
            // for from there.
            let stale = moved
                && pattern == PatternFrame::White
                && sync::lit(reference, &small) != Some(true);
            if stale {
                self.reference = Some(small.clone());
                moved = false;
            }
            if moved && pattern == PatternFrame::Black {
                // A phone's exposure still settling after white reshapes the picture too.
                // Black is here only once what the projector lit has dimmed against the rest.
                let white = self.white_gray.as_ref().map(sync::thumbnail_of);
                if white.and_then(|w| sync::darkened(&w, &small)) == Some(false) {
                    moved = false;
                }
            }
            // A pair photographed a second time gets twice the patience.
            let limit = sync::limit(self.lag, &self.lags) * if self.reshot { 2 } else { 1 };
            // A change that is sure to show is waited for, not timed.
            let sure = !self.after_blank && self.sure_to_show(pattern);
            let patience = PATIENCE.max(self.lag.unwrap_or_default() * 5 / 2);
            let limit = if sure { limit.max(patience) } else { limit };
            self.previous = Some(small);
            if moved {
                self.changed_at = Some(now);
                self.tally.seen += 1;
                self.lags.push(waited);
                self.lag = sync::typical(&self.lags);
                return Ready::Wait;
            }
            if pattern == PatternFrame::White {
                // After black, white always shows: a camera that never shows it sees nothing.
                return if waited < WHITE_WAIT {
                    Ready::Wait
                } else {
                    Ready::Blind
                };
            }
            if waited < limit {
                return Ready::Wait;
            }
            if pattern == PatternFrame::Black {
                if waited < BLIND_WAIT.max(limit) {
                    return Ready::Wait;
                }
                return Ready::Blind;
            }
            if sure {
                log::info!(target: "lumap::scan", "{pattern:?} never showed in the camera's picture; photographed as it is");
                self.tally.missed += 1;
            }
            self.tally.unseen += 1;
            self.changed_at = Some(now);
            return Ready::Collect;
        }
        // Keep testing for stillness while gathering the median's three frames; otherwise a
        // focus pulse immediately after frame one contaminates frames two and three.
        let steady_now = self
            .previous
            .as_ref()
            .is_some_and(|p| sync::still(p, &small, watch));
        self.still = if steady_now { self.still + 1 } else { 0 };
        let faded_in = self
            .changed_at
            .is_some_and(|t| now.duration_since(t) >= AFTER_CHANGE);
        let steady = faded_in && self.still >= STEADY_FRAMES;
        self.previous = Some(small);
        let settled = self
            .changed_at
            .is_some_and(|t| now.duration_since(t) >= STEADY_WAIT);
        if steady {
            Ready::Collect
        } else if settled {
            if self.collected.is_empty() {
                self.tally.unsteady += 1;
            }
            Ready::Collect
        } else {
            Ready::Wait
        }
    }

    /// A phone streamed as a webcam sends a paused screen instead of the room whenever its
    /// camera stops or the link drops. True while the scan should wait for the room: the
    /// pattern stays up and its wait starts again, so the first real picture is the one later
    /// frames are compared with.
    fn waiting_out_blank(
        &mut self,
        editor: &mut Editor,
        fresh: &Frame,
        pattern: PatternFrame,
        now: Instant,
    ) -> bool {
        let judged = match pattern {
            // With the projector black, a dark room looks no different from a placeholder, and
            // until white shows the camera is still looking at that black. A camera that never
            // shows white is caught by white's own wait.
            PatternFrame::White | PatternFrame::Black => false,
            PatternFrame::Bit { .. } => self.white_lively,
        };
        if !judged || !lumap_vision::feed::is_blank(fresh.width, fresh.height, &fresh.rgba) {
            self.blank_since = None;
            return false;
        }
        if self.blank_since.is_none() {
            self.tally.blanks += 1;
        }
        let waited = now.duration_since(*self.blank_since.get_or_insert(now));
        if waited >= BLANK_DROP {
            self.fail(
                editor,
                "The camera's picture went blank during the scan and did not come back. If it \
                 is a phone, unlock it and keep its camera open on screen, then scan again.",
            );
            return true;
        }
        self.shown_at = now;
        self.reference = None;
        self.after_blank = true;
        if let Some(d) = &mut self.detail {
            d.pattern_up(None);
        }
        self.previous = None;
        self.changed_at = None;
        self.still = 0;
        self.collected.clear();
        true
    }

    /// Gives up on the projector being photographed and moves to the next one.
    fn next_projector(&mut self, editor: &mut Editor) {
        self.current += 1;
        self.visibility_retries = 0;
        self.code = None;
        self.decoder = None;
        self.shown = false;
        if self.current >= self.projectors.len() {
            self.phase = Phase::Decoding;
            editor.scan_pattern = None;
        }
    }

    /// Restarts this projector at white without discarding any previously saved calibration.
    fn retry_visibility(&mut self, editor: &mut Editor) {
        self.code = None;
        self.decoder = None;
        self.frame = 0;
        self.shown = false;
        self.collected.clear();
        self.reference = None;
        self.previous = None;
        self.changed_at = None;
        self.still = 0;
        self.white_color = None;
        self.white_gray = None;
        self.black_gray = None;
        self.watch = None;
        self.detail = None;
        editor.scan_pattern = None;
    }

    /// Sends the finished projector's photos to a worker.
    fn dispatch(&mut self, editor: &Editor, id: &str) {
        let (Some(decoder), Some(color)) = (self.decoder.take(), self.white_color.take()) else {
            return;
        };
        let (tx, rx) = channel();
        self.workers.push(rx);
        let kind = self.kind;
        let camera = self.camera.clone();
        let folder = self.root.join(id);
        let id = id.to_string();
        let old = editor.scans.get(&id);
        std::thread::spawn(move || {
            let scan = decoder.finish(&DecodeSettings::default());
            let result = match (kind, old) {
                (Kind::Drift, Some(old)) => {
                    let drift = realign::drift(&old.map, &scan.correspondence);
                    Ok(Finished::Drift(DriftReport {
                        projector: id,
                        mean: drift.mean,
                        max: drift.max,
                        camera_moved: realign::camera_moved(&old.white, &scan.white),
                    }))
                }
                (Kind::Drift, None) => Err(format!("{id} has no scan to compare with.")),
                (Kind::Full | Kind::Realign, _) => {
                    if scan.stats.valid_fraction < 0.02 {
                        Err(format!(
                            "The camera could not see {id}'s stripes. Point it at the wall where \
                             {id} shines, and check the camera is in focus."
                        ))
                    } else {
                        let data = ScanData::build(
                            &id,
                            folder,
                            &camera,
                            scan.correspondence,
                            scan.white,
                            scan.black,
                            &color,
                            &scan.stats,
                        );
                        data.save(&color).map(|()| Finished::Scan(Box::new(data)))
                    }
                }
            };
            let _ = tx.send(result);
        });
    }

    fn collect_workers(&mut self, editor: &mut Editor) {
        let mut pending = Vec::new();
        for rx in std::mem::take(&mut self.workers) {
            match rx.try_recv() {
                Ok(Ok(Finished::Scan(d))) => self.scans.push(*d),
                Ok(Ok(Finished::Drift(r))) => self.drifts.push(r),
                Ok(Err(e)) => self.problems.push(e),
                Err(std::sync::mpsc::TryRecvError::Empty) => pending.push(rx),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.problems.push("Decoding a scan failed.".into());
                }
            }
        }
        self.workers = pending;
        if self.workers.is_empty() {
            // One projector the camera cannot see does not cost the others their scans.
            if self.kind == Kind::Full
                && self.scans.is_empty()
                && self.drifts.is_empty()
                && !self.problems.is_empty()
            {
                let why = self.problems.join(" ");
                self.fail(editor, &why);
            } else {
                self.phase = Phase::Done;
                self.restore(editor);
            }
        }
    }
}

/// A grey pattern as an opaque frame for a projector window.
fn gray_frame(g: &Gray) -> Frame {
    Frame {
        width: g.width,
        height: g.height,
        rgba: g.data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
    }
}

#[path = "adopt.rs"]
mod adopt;
#[path = "checks.rs"]
mod checks;

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
