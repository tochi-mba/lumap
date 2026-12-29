//! Frame-by-frame pattern timing, camera readiness, and worker handoff for [`ScanSession`].

use super::{
    camera, sync, thumbnail, Arc, CameraHub, Care, Decoder, Detail, Editor, Frame, Gray, Instant,
    Kind, PatternFrame, Phase, Purpose, Ready, ScanSession, Watch, AFTER_CHANGE, BLIND_WAIT,
    PATIENCE, SETTLE, STALL, STEADY_FRAMES, STEADY_WAIT, WARM_UP, WHITE_WAIT,
};
use crate::scan::extra_cams::Moment;
use lumap_sources::live_input::camera::{held_as, view_of, CameraStream};
use lumap_vision::framing::{Framing, Problem};

/// What the scan says when Blackout stops it.
pub(crate) const BLACKOUT_STOPPED: &str =
    "Blackout is on, so the scan stopped. The previous calibration is unchanged.";

impl ScanSession {
    /// Advances the scan; call once per frame.
    pub fn tick(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) {
        // Under Blackout no pattern reaches the wall (the output windows do not draw it), so a
        // photo now would be of a dark room: stop rather than decode black stripes and save
        // them over the scan that worked.
        if editor.project.blackout && matches!(self.phase, Phase::Showing | Phase::Adjust(_)) {
            self.second_pass.reset();
            self.fail(editor, BLACKOUT_STOPPED);
            return;
        }
        if hub.is_lent(&self.camera) {
            self.camera_set.lent();
        }
        match self.phase {
            Phase::Showing => self.show(editor, hub, now),
            Phase::Decoding => self.collect_workers(editor),
            // It lights the wall to aim the camera by: never over a show.
            Phase::Adjust(_) if editor.show_mode => {
                self.fail(editor, "Show mode started, so the scan stopped.");
            }
            // Keep the camera running so the sheet can show what it sees while aiming.
            Phase::Adjust(_) if self.walk.is_active() => self.tick_walk(editor, hub, now),
            Phase::Adjust(_) => self.aim(hub, now),
            Phase::Done | Phase::Failed(_) | Phase::Cancelled => {}
        }
        // The camera gets its own settings back with the last photo, not with the last result.
        if !matches!(self.phase, Phase::Showing | Phase::Adjust(_)) {
            self.camera_set.give_back();
        }
    }

    /// The camera's `stream` as it was set upright when this projector began.
    pub(in crate::scan) fn watched(
        &mut self,
        stream: Arc<dyn CameraStream>,
    ) -> Arc<dyn CameraStream> {
        let (view, raw) = &mut self.upright;
        if raw.is_none() {
            *raw = stream.raw().map(|f| (f.width, f.height));
        }
        held_as(stream, &self.camera, *view)
    }

    #[allow(clippy::too_many_lines)]
    fn show(&mut self, editor: &mut Editor, hub: &mut CameraHub, now: Instant) {
        if editor.show_mode {
            self.second_pass.reset();
            self.fail(editor, "Show mode started, so the scan stopped.");
            return;
        }
        // Extra cameras are kept open from the scan's first frame, before the stripes.
        self.extras.keep_open(hub, now);
        let Some(stream) = hub.ensure_through_black(&self.camera, now) else {
            self.await_camera(editor, hub, now);
            return;
        };
        // Photos kept from the round before are in the picture that one began with.
        if self.code.is_none() && !self.tape_running() {
            self.upright = (view_of(&self.camera), None);
        }
        let stream = self.watched(stream);
        (self.camera_wait, self.camera_problem) = (None, None);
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
            self.careful = self.care == Care::Always && self.kind != Kind::Drift;
            (self.light, self.pace) = (None, None);
            let code = self.code_for(w, h);
            let (cw, ch) = stream.size();
            self.decoder = Some(Decoder::new(&code, cw, ch));
            self.extras.next_projector();
            self.held = None;
            self.multicam = (!self.extras.is_empty()).then(|| {
                crate::scan::multicam::MultiCamCapture::new(code.clone(), &self.extras.pairs())
                    .carefully(self.careful)
            });
            self.code = Some(code);
            self.frame = 0;
            self.shown = false;
            self.led = None;
            self.half_settle_started = None;
            self.half_settle_anchor = None;
            self.half_settle_stable_since = None;
            self.half_settle_done = false;
            self.half_settle_unstable = false;
            self.white_color = None;
            self.watch = None;
            self.detail = None;
            self.pair_contrast = [None; 2];
            self.reshot = false;
            self.began = now;
            self.tally = sync::Tally::default();
            self.story.reset();
            self.preview = None;
            self.tape_round(&id, (w, h));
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
        if self.setting_camera(editor, hub, stream.as_ref(), (id.as_str(), w, h), now) {
            return;
        }
        let can_lead = !self.shown && self.frame == 0 && self.story.verify.retaking_wb.is_none();
        let leading = can_lead
            && if self.half_settle_started.is_some() {
                self.half_settling(editor, stream.as_ref(), &id, (w, h), now)
            } else {
                self.leading(editor, stream.as_ref(), &id, (w, h), now)
            };
        let warm = self
            .live_since
            .is_some_and(|t| now.duration_since(t) >= WARM_UP);
        if !self.extras.is_empty()
            && self.story.verify.closing_wb.is_none()
            && self.story.verify.retaking_wb.is_none()
        {
            let moment = Moment {
                now,
                led: self.led,
                up: self.shown.then_some((self.frame, self.shown_at)),
                frames: self.frames_per_pattern(),
            };
            self.extras.tick(hub, moment, self.multicam.as_mut());
        }
        if leading || !warm || self.phase != Phase::Showing {
            return;
        }
        if self.second_pass.is_active() {
            let lag = self.lag.unwrap_or_default();
            let step = self.second_pass.tick(
                editor,
                stream.as_ref(),
                &id,
                self.white_gray.as_ref(),
                self.black_gray.as_ref(),
                lag,
                now,
            );
            if step == super::second_pass_run::Step::Done {
                if self.kind != Kind::Drift
                    && matches!(self.purpose, super::Purpose::Room)
                    && self.colour_probe.should_run()
                {
                    self.colour_probe.begin();
                } else {
                    let count = self.code.as_ref().map_or(0, |c| c.frames().len());
                    self.finish_projector(editor, &id, count, now);
                }
            }
            return;
        }
        if self.colour_probe.is_active() {
            let lag = self.lag.unwrap_or_default();
            let dim = self.dimming.level();
            if self
                .colour_probe
                .tick(editor, stream.as_ref(), &id, (w, h), dim, lag, now)
            {
                let count = self.code.as_ref().map_or(0, |c| c.frames().len());
                self.finish_projector(editor, &id, count, now);
            }
            return;
        }
        let Some(code) = &self.code else { return };
        let frames = code.frames().to_vec();
        let pattern = self
            .story
            .verify
            .closing_pattern()
            .unwrap_or_else(|| frames[self.frame]);
        if let Some((pattern, gray)) = self.held.take() {
            // The main camera has its photo; a slower extra camera is still due one.
            if self.extras.done(self.frame) {
                self.advance(editor, &id, (pattern, gray), frames.len(), now);
            } else {
                self.held = Some((pattern, gray));
            }
            return;
        }
        if !self.shown {
            let mut gray = code.render(&pattern);
            self.dimming.dim(&mut gray);
            self.dimming.anchor = None;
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
        if self.waiting_out_blank(editor, &fresh, pattern, now) {
            return;
        }
        match self.ready(&fresh, pattern, now) {
            Ready::Wait => return,
            Ready::Collect if self.settling(now) => return,
            Ready::Collect => {}
            Ready::Blind => {
                if self.story.verify.closing_wb.is_some() {
                    log::warn!(target: "lumap::scan", "{id}: closing white/black check skipped; camera did not show it");
                    self.story.verify.closing_wb = None;
                    self.story.verify.closing_checked = true;
                    self.finish_projector(editor, &id, frames.len(), now);
                    return;
                }
                let first_white =
                    pattern == PatternFrame::White && self.story.verify.retaking_wb.is_none();
                if first_white && self.dimming.unseen() {
                    // Turned down too far for this camera to show it.
                    self.retry_visibility(editor);
                    return;
                }
                // A picture with nothing behind it will not show the next try either.
                let dead = lumap_core::feed::is_dead(fresh.width, fresh.height, &fresh.rgba);
                if self.visibility_retries < 2 && !dead {
                    // White that never showed means the black before it was missed; black that
                    // never showed, that a phone handed over a frame from after it went up. Start
                    // this projector again, after a missed white by holding black until it is
                    // seen.
                    self.visibility_retries += 1;
                    self.lead_sure = pattern == PatternFrame::White;
                    self.retry_visibility(editor);
                } else {
                    self.blind(editor, &id, &fresh);
                }
                return;
            }
        }
        self.collected.push(fresh);
        if self.collected.len() < self.frames_per_pattern() {
            return;
        }
        let Some((photo, mut noise_map)) = camera::median_with_noise(&self.collected) else {
            return;
        };
        let photo = Arc::new(photo);
        let aux_wb =
            self.story.verify.closing_wb.is_some() || self.story.verify.retaking_wb.is_some();
        if pattern == PatternFrame::White && !aux_wb {
            self.lead_sure = false;
            let lively = lumap_vision::feed::liveliness(photo.width, photo.height, &photo.data);
            self.white_lively = lively >= 2.0 * lumap_vision::feed::BLANK;
            self.white_color = Some((*photo).clone());
        }
        let debug = !aux_wb && std::env::var_os("LUMAP_SCAN_DEBUG").is_some();
        let captures = debug.then(|| crate::scan::folders::folder_of(&self.root, &id));
        if let Some(dir) = captures.flatten().map(|f| f.join("captures")) {
            // Every photographed pattern, for looking at what the camera really saw.
            let path = dir.join(format!("{:02}.png", self.frame));
            let (w, h, data) = (photo.width, photo.height, photo.data.clone());
            std::thread::spawn(move || {
                let _ = std::fs::create_dir_all(&dir);
                if let Some(img) = image::RgbaImage::from_raw(w, h, data) {
                    let _ = img.save(path);
                }
            });
        }
        let mut gray = Gray::from_rgba(&photo);
        if self.decoder.as_ref().is_some_and(|d| !d.fits(&gray)) {
            // Its stripes could not be read with the photos before: this projector's scan ends.
            log::warn!(target: "lumap::scan", "{id}: photo {} is {}x{}, unlike the ones before", self.frame, gray.width, gray.height);
            self.problems.push(camera_resized(&id));
            self.next_projector(editor);
            return;
        }
        if self.story.verify.has_shift() {
            let (dx, dy) = self.story.verify.camera_shift;
            gray = super::verify::shift_back(&gray, dx, dy);
            noise_map = super::verify::shift_back(&noise_map, dx, dy);
        }
        self.tape_photo(pattern, &photo, now);
        if let Some(step) = self.story.verify.closing_wb {
            if step == 0 {
                self.story.verify.closing_black = Some(gray);
                self.story.verify.closing_wb = Some(1);
                self.shown = false;
            } else {
                self.check_closing_wb(&id, &gray);
                self.story.verify.closing_wb = None;
                self.story.verify.closing_checked = true;
                self.finish_projector(editor, &id, frames.len(), now);
            }
            return;
        }
        if let Some(resume_frame) = self.story.verify.retaking_wb {
            if self.frame == 1 {
                self.story.verify.retake_black = Some(gray.clone());
                self.black_gray = Some(gray);
                self.frame = 0;
                self.shown = false;
            } else {
                self.retaken_white(editor, &photo, gray, resume_frame);
            }
            return;
        }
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
        match self.verify_pair(&id, pattern, &gray) {
            super::verify::Outcome::Accept => {}
            super::verify::Outcome::Repeat { .. }
            | super::verify::Outcome::RepeatShifted { .. } => {
                // Back to this pair's pattern: both photos again.
                self.frame -= 1;
                self.shown = false;
                return;
            }
            super::verify::Outcome::RestartStripes { .. } => {
                self.visibility_retries += 1;
                self.retry_visibility(editor);
                return;
            }
            super::verify::Outcome::RetakeWhiteBlack { .. } => {
                // Re-shoot black then white in place, then resume at this pair.
                self.frame = 1;
                self.shown = false;
                return;
            }
        }
        let keep_photos = self.photos_kept().is_some();
        if let Some(d) = &mut self.decoder {
            if keep_photos {
                // Keep live decoding identical to `taping.rs` replay (`decoder.add`, no noise map).
                d.add(self.frame, &gray);
            } else {
                d.add_with_noise(self.frame, &gray, &noise_map);
                d.add_color(self.frame, &photo);
            }
        }
        self.tape_read(pattern);
        if !self.extras.done(self.frame) {
            // Held up until every extra camera has photographed this pattern too.
            self.held = Some((pattern, gray));
            return;
        }
        self.advance(editor, &id, (pattern, gray), frames.len(), now);
    }

    /// The pattern is photographed by every camera: on to the next, and to the next projector
    /// after the last.
    fn advance(
        &mut self,
        editor: &mut Editor,
        id: &str,
        (pattern, gray): (PatternFrame, Gray),
        count: usize,
        now: Instant,
    ) {
        self.frame += 1;
        self.shown = false;
        if self.frame == 5 {
            self.evaluate_steady_beat(30.0);
        }
        if self.read(editor, id, pattern, gray, now) {
            return;
        }
        if self.frame >= count {
            if self.kind != Kind::Drift && self.story.verify.should_close_wb() {
                self.story.verify.begin_closing_wb();
                return;
            }
            if self.kind == Kind::Full
                && matches!(self.purpose, super::Purpose::Room)
                && self.second_pass.can_start()
            {
                if let (Some((_, pw, ph)), Some(white), Some(black)) = (
                    self.projectors.get(self.current),
                    self.white_gray.as_ref(),
                    self.black_gray.as_ref(),
                ) {
                    let fp = self.framing.as_ref().map(|f| &f.footprint);
                    if self
                        .second_pass
                        .try_begin_from_wb((*pw, *ph), white, black, None, fp, now)
                    {
                        return;
                    }
                }
            }
            if self.kind != Kind::Drift
                && matches!(self.purpose, Purpose::Room)
                && self.colour_probe.should_run()
            {
                self.colour_probe.begin();
                return;
            }
            self.finish_projector(editor, id, count, now);
        }
    }

    /// Logs the projector summary, hands its photos to a worker, and moves to the next projector.
    fn finish_projector(&mut self, editor: &mut Editor, id: &str, count: usize, now: Instant) {
        log::info!(
            target: "lumap::scan",
            "{id}: {}",
            self.tally
                .summary(count, now.duration_since(self.began), &self.lags)
        );
        self.note_far(id);
        self.dimming.next_projector();
        self.dispatch(editor, id);
        self.colour_probe.reset();
        self.second_pass.reset();
        self.current += 1;
        self.code = None;
        self.decoder = None;
        self.steady_beat = None;
        self.stream_fallback = false;
        if self.current >= self.projectors.len() {
            self.phase = Phase::Decoding;
            editor.scan_pattern = None;
        }
    }

    /// Uses each photo beyond the decoder: white and black give the framing check (which may
    /// turn the projector's light down and start again, or pause the scan for the camera to be
    /// fixed); each stripe and its inverse sharpen the preview. Returns true when the scan
    /// started again or paused.
    pub(super) fn read(
        &mut self,
        editor: &mut Editor,
        id: &str,
        pattern: PatternFrame,
        gray: Gray,
        now: Instant,
    ) -> bool {
        match pattern {
            PatternFrame::White => self.white_gray = Some(gray),
            PatternFrame::Black => {
                let framing = self
                    .white_gray
                    .as_ref()
                    .map(|white| lumap_vision::framing::check(white, &gray));
                self.black_gray = Some(gray);
                if let Some(framing) = framing {
                    return self.framed(editor, id, framing, now);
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

    /// White and black are photographed and `framing` is what they show: turns a light that
    /// burns the picture down and looks again, stops for the camera to be fixed, or goes on to
    /// the stripes. Returns true when it does not go on.
    pub(super) fn framed(
        &mut self,
        editor: &mut Editor,
        id: &str,
        mut framing: Framing,
        now: Instant,
    ) -> bool {
        if self.kind == Kind::Drift {
            // A few seconds' look at where things are, with a camera that is not to be moved.
            framing.problems.retain(|p| {
                !matches!(p, Problem::Burnt(_) | Problem::Overlit(_) | Problem::Far(_))
            });
        }
        if self.turn_light(editor, framing.burnt(), framing.faint()) {
            self.framing = Some(framing);
            return true;
        }
        // A room so bright the stripes will be faint is scanned carefully from here on.
        self.judge_light(now);
        let (Some(w), Some(b)) = (&self.white_gray, &self.black_gray) else {
            return false;
        };
        self.story.verify.set_initial_wb(w, b, &framing.footprint);
        self.watch = Watch::from_footprint(&framing.footprint);
        self.detail = Detail::new(w, b, &framing.footprint);
        self.preview = self.code.as_ref().map(|code| {
            let colour = self.white_color.as_ref();
            crate::scan::preview::Preview::new(code, &framing.footprint, w, b, colour)
        });
        let advice: Vec<String> = framing.problems.iter().map(Problem::advice).collect();
        let blind = framing.problems.iter().any(Problem::is_blocking);
        let good = framing.good();
        self.framing = Some(framing);
        if good || (self.accept_framing && !blind) {
            return false;
        }
        // Light the wall so the camera can be aimed by eye, and wait.
        let (w, h) = self
            .projectors
            .get(self.current)
            .map_or((1, 1), |(_, w, h)| (*w, *h));
        let v = self.dimming.level();
        editor.scan_pattern = Some((id.to_string(), Arc::new(Frame::solid(w, h, [v, v, v, 255]))));
        if blind && self.accept_framing {
            log::warn!(
                target: "lumap::scan",
                "refusing to scan {id} while the camera sees no projector light"
            );
            self.accept_framing = false;
        }
        self.frame = 0;
        self.phase = Phase::Adjust(advice);
        true
    }

    /// Decides, frame by frame, when the camera shows the pattern that is up and holds it still.
    /// First the picture must change from what the camera showed when the pattern went up:
    /// coarse stripes in a thumbnail, finer ones pixel by pixel (`detail`). Only stripes finer
    /// than the camera can see change nothing, and count once the camera's lag has passed.
    /// Then two frames in a row must agree (auto-exposure settling). A camera that does not
    /// react when its projector goes from white to black cannot see it.
    #[allow(clippy::too_many_lines)]
    pub(super) fn ready(
        &mut self,
        fresh: &Arc<Frame>,
        pattern: PatternFrame,
        now: Instant,
    ) -> Ready {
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
            // White and black can also be told by their light: in daylight the room's own
            // shape can hide them from the shape test. Black only once what the white photo
            // had brightest has dimmed against the rest, as well: a lens losing focus dims the
            // bright detail too.
            let light = match pattern {
                PatternFrame::White => sync::light_arrived(true, reference, &small),
                PatternFrame::Black => {
                    let white = self.white_gray.as_ref().map(sync::thumbnail_of);
                    sync::light_arrived(false, reference, &small)
                        && white.and_then(|w| sync::darkened(&w, &small)) == Some(true)
                }
                PatternFrame::Bit { .. } => false,
            };
            let mut moved =
                !too_soon && (sharp || light || sync::arrived(reference, &small, watch));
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
            // A pair photographed a second time (or after a late frame) gets longer patience.
            let mult = self
                .story
                .verify
                .wait_multiplier()
                .max(if self.reshot { 2 } else { 1 });
            let limit = sync::limit(self.lag, &self.lags) * mult;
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
        let coming_down = pattern == PatternFrame::White && self.coming_down(&small, now);
        self.still = if steady_now { self.still + 1 } else { 0 };
        let faded_in = self
            .changed_at
            .is_some_and(|t| now.duration_since(t) >= AFTER_CHANGE);
        let steady = faded_in && self.still >= STEADY_FRAMES && !coming_down;
        self.previous = Some(small);
        let settled = self
            .changed_at
            .is_some_and(|t| now.duration_since(t) >= STEADY_WAIT);
        if coming_down && !settled {
            // Frames taken so far are brighter than the ones to come.
            self.collected.clear();
        }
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

    /// Gives up on the projector being photographed and moves to the next one.
    pub(super) fn next_projector(&mut self, editor: &mut Editor) {
        self.current += 1;
        self.visibility_retries = 0;
        self.lead_sure = false;
        self.dimming.next_projector();
        self.tape_gone();
        self.code = None;
        self.decoder = None;
        self.shown = false;
        if self.current >= self.projectors.len() {
            self.phase = Phase::Decoding;
            editor.scan_pattern = None;
        }
    }

    /// Restarts this projector at white without discarding any previously saved calibration.
    pub(super) fn retry_visibility(&mut self, editor: &mut Editor) {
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
        self.colour_probe.reset();
        self.second_pass.reset();
        editor.scan_pattern = None;
    }
}

/// Said when the camera's picture changed size while `id` was being photographed.
pub(super) fn camera_resized(id: &str) -> String {
    format!(
        "The camera changed its picture size while {id} was being photographed, so its stripes \
         could not be read. Keep the camera at one resolution, then scan again. The previous \
         calibration is unchanged."
    )
}

/// A grey pattern as an opaque frame for a projector window.
pub(super) fn gray_frame(g: &Gray) -> Frame {
    Frame {
        width: g.width,
        height: g.height,
        rgba: g.data.iter().flat_map(|&v| [v, v, v, 255]).collect(),
    }
}

fn push_trouble_once(scan: &mut crate::scan::ScanData, kind: &str, text: &str) -> bool {
    if scan.stats.troubles.iter().any(|t| t.kind == kind) {
        return false;
    }
    scan.stats.troubles.push(crate::scan::data::Trouble {
        kind: kind.to_string(),
        area: [0, 0, scan.corr.cam_w, scan.corr.cam_h],
        clipped: 0.0,
        unread: 0,
        text: text.to_string(),
    });
    true
}

impl ScanSession {
    /// Attaches frozen-stream, unstable-brightness, and whole-scan quality warnings onto
    /// `scan.stats.troubles` (deduplicated). Returns `true` when any new entry was added.
    pub(super) fn attach_scan_troubles(&self, scan: &mut crate::scan::ScanData) -> bool {
        let before = scan.stats.troubles.len();
        self.record_stream_troubles(scan);
        if let Some(note) = self.settle_note() {
            push_trouble_once(scan, "brightness_unstable", note);
        }
        for w in super::story::scan_warnings(scan) {
            push_trouble_once(scan, w.kind, &w.text);
        }
        scan.stats.troubles.len() != before
    }
}
