//! Source lifecycle, OSC polling, live parameter/warp/crop/mask edits, and color-gain measurement.

use super::{Editor, Geometry, GeometryKind, Selection, SetGeometry, SetSourceKind};
use lumap_core::lock_guard::{classify_surface_param, SurfaceEdit};
use lumap_core::mask::Mask;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{Crop, SourceKind};
use lumap_core::undo::SetValue;
use lumap_core::warp::WarpKind;
use lumap_core::words::count;
use std::path::PathBuf;

/// The most OSC messages one frame runs; the rest wait for the next frames.
pub const OSC_PER_FRAME: usize = 64;

/// The most OSC messages kept waiting; past this the oldest are let go.
pub const OSC_WAITING_MAX: usize = 4_096;

/// The status line for content that failed to open: how many pieces, then the sentence of each
/// one the show was refused (a path that is not a file on this computer), so the person hears
/// which source and why.
pub(crate) fn failed_to_open(errors: &[lumap_sources::SourceError]) -> String {
    let pieces = count(errors.len(), "piece");
    let refused: Vec<String> = errors
        .iter()
        .filter(|e| matches!(e, lumap_sources::SourceError::NotLocal { .. }))
        .map(ToString::to_string)
        .collect();
    if refused.is_empty() {
        format!("{pieces} of content failed to open")
    } else {
        format!("{pieces} of content failed to open. {}", refused.join(" "))
    }
}

impl Editor {
    /// Clears any per-frame scene cache entries after an edit or action.
    pub fn invalidate_frame_scenes(&mut self) {
        if let Some(m) = &mut self.frame_scenes {
            m.clear();
        }
        self.remote_dirty = true;
    }

    /// Folder relative paths resolve against: the show file's folder, or the folder lumap was
    /// started in for a show not saved yet. Made absolute (when the working folder can be read),
    /// so a show opened by its bare file name never turns a media path into something `ffmpeg`
    /// reads as an address or an option.
    pub fn base_dir(&self) -> PathBuf {
        super::folder_of(self.path.as_deref())
    }

    /// Incrementally updates opened sources (after sources were added, removed or edited).
    /// Unchanged sources (including running cameras, videos, generators, and widgets) keep running.
    pub fn reload_sources(&mut self) {
        self.only_ticks_turn_on();
        let errors = self
            .sources
            .reload_diff(&self.project, &self.base_dir(), &self.cameras);
        self.poll_sources(false);
        self.sources_epoch += 1;
        self.invalidate_frame_scenes();
        self.game.bound_sender = None;
        self.sync_game_source();
        self.jukebox.forget();
        if !errors.is_empty() {
            self.status = failed_to_open(&errors);
        }
    }

    /// Moves source drawing onto the dedicated `lumap-content` thread so [`Editor::poll_sources`]
    /// never blocks the frame loop. Idempotent.
    pub fn enable_content_thread(&mut self) {
        self.sources.enable_content_thread();
    }

    /// Draws the content for this frame (or all sources when `everything` is set), after
    /// telling it what the music is doing (see [`Editor::hear_music`]).
    pub fn poll_sources(&mut self, everything: bool) {
        self.poll_sources_with(everything, false);
    }

    /// Synchronous waiting variant of [`Editor::poll_sources`] for callers (such as optical
    /// lab captures) that need content drawn for this exact instant.
    pub fn poll_sources_now(&mut self, everything: bool) {
        self.poll_sources_with(everything, true);
    }

    fn poll_sources_with(&mut self, everything: bool, wait: bool) {
        // Nothing fetches on a yes that was not ticked.
        if self.only_ticks_turn_on() {
            self.sources.sync(&self.project);
        }
        self.hear_music(std::time::Instant::now());
        self.sources.set_hour(Some(self.show_hour()));
        self.tell_lights();
        if everything {
            if wait {
                self.sources.poll_now();
            } else {
                self.sources.poll();
            }
        } else {
            let sun = self.today_sun();
            let mut shown: std::collections::HashSet<&str> = self
                .project
                .surfaces
                .iter()
                .filter(|s| s.visible && s.opacity > 0.0)
                .map(|s| s.source.as_str())
                .collect();
            if self.ambient.showing() {
                let pieces = self
                    .project
                    .ambient_pieces_at_with_sun(self.ambient_drawn_hour(), sun);
                shown.extend(pieces.into_iter().map(|(piece, _)| piece.source.as_str()));
            }
            let arriving = self.ambient_arriving_sources();
            shown.extend(arriving.iter().map(String::as_str));
            let xf_sources: Vec<String> = self
                .snapshot_crossfaded_pieces()
                .map(|v| v.into_iter().map(|p| p.source).collect())
                .unwrap_or_default();
            for src in &xf_sources {
                shown.insert(src.as_str());
            }
            if self.preview_hour.is_some() {
                let pieces = self
                    .project
                    .ambient_pieces_at_with_sun(self.preview_hour, sun);
                shown.extend(pieces.into_iter().map(|(piece, _)| piece.source.as_str()));
            }
            if self.project.companion.enabled {
                shown.insert(lumap_core::companion::COMPANION_SOURCE_ID);
                shown.insert(lumap_core::companion::COMPANION_BUBBLE_SOURCE_ID);
            }
            if self.project.game.enabled || self.builtin_game_active() {
                shown.insert(lumap_core::game::GAME_SOURCE_ID);
            }
            match &self.selection {
                Selection::Source(id) => {
                    shown.insert(id);
                }
                Selection::Surface { id, .. } => {
                    if let Some(s) = self.project.surface(id) {
                        shown.insert(&s.source);
                    }
                }
                Selection::None | Selection::Output(_) => {}
            }
            // A room view shows its content.
            for s in &self.project.sources {
                if let SourceKind::RoomView { content } = &s.kind {
                    if shown.contains(s.id.as_str()) {
                        shown.insert(content);
                    }
                }
            }
            // Pictures that take turns show the one that is up, and the next gets ready.
            for s in &self.project.sources {
                if matches!(s.kind, SourceKind::Turns(_)) && shown.contains(s.id.as_str()) {
                    let turn = self.project.turn_at(&s.id, self.sources.time());
                    shown.insert(turn.now);
                    shown.extend(turn.next);
                }
            }
            if wait {
                self.sources.poll_shown_now(|id| shown.contains(id));
            } else {
                self.sources.poll_shown(|id| shown.contains(id));
            }
        }
        let errors = self.sources.take_open_errors();
        if !errors.is_empty() {
            self.status = failed_to_open(&errors);
        }
        self.settle_arriving();
        self.watch_content_trouble(std::time::Instant::now());
    }

    /// Hears the songs and the ambient sounds at `now` (or, while they are silent, the music
    /// the computer plays outside lumap, as `LiveEar` + a Now Playing widget hear it, or with the
    /// show's `outside_music` switch on) and tells every source what the music is doing: the
    /// looks whose `audio_reactive` switch is on move with it, the Audio scope and Now Playing
    /// show real frequency bands, and locked looks hold the beat once 8 beats agree.
    /// Silent when nothing plays ([`lumap_sources::AudioPulse::QUIET`]).
    pub fn hear_music(&mut self, now: std::time::Instant) {
        self.tend_room_ear();
        let levels = [self.jukebox.levels(), self.ambient_sound.levels()];
        self.sources.listen_outside(self.project.outside_music);
        let outside = self.sources.hear_outside_detail();
        self.last_outside = outside;
        let secs = self.pulse.clock(now);
        let known = self.heard_song_beat(secs);
        let pulse = self.pulse.follow_with_live(levels, &outside, known, now);
        self.sources.set_audio_pulse(pulse);
        let own_sounding = crate::pulse::own_sounding(levels);
        let place = self.song_place().or_else(|| {
            (!own_sounding)
                .then_some(outside.live_ear)
                .flatten()
                .filter(|e| e.known)
                .map(|e| e.place)
        });
        self.sources.set_song_place(place);
        let bands = [self.jukebox.bands(), self.ambient_sound.bands()];
        let heard_bands = crate::pulse::bands_heard(levels, bands)
            .or_else(|| (!own_sounding).then_some(outside.bands).flatten());
        self.sources.set_audio_bands(heard_bands);
    }

    /// Plain-English notice if outside audio capture is blocked by a protected stream while
    /// `outside_music` is turned on.
    #[must_use]
    pub fn outside_music_notice(&self) -> Option<&'static str> {
        self.project
            .outside_music
            .then(|| self.last_outside.notice())
            .flatten()
    }

    /// Switches whether the looks move with music played in other apps even with no Now
    /// Playing widget on the wall (one undo step; the meter opens or closes on the next frame).
    /// Returns whether it changed.
    pub fn set_outside_music(&mut self, on: bool) -> bool {
        self.project.outside_music != on && self.edit(|p| p.outside_music = on)
    }

    /// The beat of the song the jukebox is heard playing, at `now` on the beat bus's clock
    /// ([`crate::pulse::PulseFollower::clock`]), when the show maker listened to it; `None`
    /// while no listened song is heard, so the beats are guessed from the level.
    fn heard_song_beat(&self, now: f64) -> Option<crate::room::signals::KnownBeat> {
        let (track, into) = self.jukebox.heard_place()?;
        let path = &self.project.soundtrack.tracks.get(track)?.path;
        let song = self.project.beatmap.song(path)?;
        crate::room::signals::known_beat(song, into, now)
    }

    /// Where the song is in beats, playing, held or muted, when the show maker listened to it:
    /// what the looks that keep the beat are drawn for.
    fn song_place(&self) -> Option<lumap_sources::SongPlace> {
        let (track, into) = self.jukebox.song_place()?;
        let path = &self.project.soundtrack.tracks.get(track)?.path;
        let song = self.project.beatmap.song(path)?;
        let known = crate::room::signals::known_beat(song, into, 0.0)?;
        Some(lumap_sources::SongPlace {
            beats: known.beats,
            bpm: song.bpm,
        })
    }

    /// The same beat for the built-in game, counted from this moment.
    pub(super) fn beat_for_game(&self) -> Option<lumap_core::arcade::HeardBeat> {
        let known = self.heard_song_beat(0.0)?;
        Some(lumap_core::arcade::HeardBeat {
            since: -known.beat_at as f32,
            bpm: known.bpm,
            in_bar: known.in_bar,
        })
    }

    /// True while something moves by itself and needs every frame: a fade, a list that runs
    /// itself, music, or the show maker at work.
    pub fn show_busy(&self) -> bool {
        let companion_moving = self.project.companion.enabled
            && ((self.companion.target[0] - self.companion.position[0]).abs() > 1e-3
                || (self.companion.target[1] - self.companion.position[1]).abs() > 1e-3
                || self.companion.speech.is_some()
                || self.companion.camera_person.is_some());
        self.cues.is_fading()
            || self.show_running()
            || self.countdown.is_some()
            || self.master_fading()
            || self.maker.busy()
            || self.new_show_due()
            || companion_moving
            || self.builtin_game_active()
            || self.ambient.moving()
    }

    /// Starts (or restarts) the OSC server on `port` (`127.0.0.1`); `0` disables.
    pub fn set_osc_port(&mut self, port: u16) {
        let _ = self.set_osc_port_with_bind(port, false);
    }

    /// Applies pending OSC patches directly (no undo: live control is not an edit).
    /// Safety and transport messages (`/show/blackout`, `/cue/go`, `/cue/<id>/go`, `/cue/back`,
    /// `/cue/stop`, `/cue/pause`, `/cue/resume`) are drained first and never dropped. Other
    /// messages coalesce per address (except event messages like `/notify`) and run at most
    /// `OSC_PER_FRAME` per frame. Refused or unknown messages are counted and answered on
    /// `/lumap/error`.
    pub fn poll_osc(&mut self) -> usize {
        let Some(osc) = &self.osc else { return 0 };
        let incoming = osc.drain_incoming();
        let mut invalid = Vec::new();
        let mut dropped = 0usize;
        for item in incoming {
            match item {
                lumap_control::OscRecv::Patch(p) => {
                    let queued = super::osc_queue::OscQueued {
                        patch: p.patch,
                        from: Some(p.from),
                    };
                    if self.bus.osc_waiting.push(queued, OSC_WAITING_MAX) {
                        dropped += 1;
                    }
                }
                lumap_control::OscRecv::Invalid { from, reason } => {
                    invalid.push((from, reason));
                }
            }
        }
        if dropped > 0 {
            log::warn!(
                "OSC came in faster than lumap could run it: let {dropped} old normal messages go"
            );
        }
        for (from, reason) in invalid {
            if let Some(osc) = &self.osc {
                osc.send_error(from, &reason);
            }
            self.note_osc_refused(reason);
        }
        let batch = self.bus.osc_waiting.drain_frame(OSC_PER_FRAME);
        let now = self.sources.time();
        let mut applied = 0usize;
        for item in batch {
            let p = item.patch;
            let addr_str = p.address.to_string();
            self.note_osc(
                super::game_dev::OscDir::In,
                &addr_str,
                super::game_dev::value_text(&p.value),
            );
            let res = if addr_str == "/screens/cover" {
                self.handle_osc_screens_cover(&p.value, now)
            } else {
                let cmd = lumap_core::command::Command::SetParam {
                    address: addr_str,
                    value: p.value.clone(),
                };
                let ctx = if item.from.is_some_and(|addr| addr.ip().is_loopback()) {
                    lumap_core::recording_consent::ActorContext::local_osc()
                } else {
                    lumap_core::recording_consent::ActorContext::default()
                };
                self.dispatch_with_context(
                    lumap_core::command::CommandEnvelope::new(lumap_core::command::Actor::Osc, cmd),
                    ctx,
                    now,
                )
                .map(|o| o.changed)
            };
            match res {
                Ok(true) => applied += 1,
                Ok(false) => {}
                Err(reason) => {
                    if let (Some(from), Some(osc)) = (item.from, &self.osc) {
                        osc.send_error(from, &reason);
                    }
                    self.note_osc_refused(reason);
                }
            }
        }
        applied
    }

    /// Sets a parameter through the undo history, coalescing drags until [`Editor::commit`].
    pub fn set_param(&mut self, address: &str, value: ParamValue) -> bool {
        if self.show_mode {
            return false;
        }
        // Game Mode is switched whole, the receiver and the wall with the flag.
        if address == super::game::switch::ENABLED {
            return self.game_enabled_control(&value, true);
        }
        let Ok(addr) = ParamAddress::parse(address) else {
            return false;
        };
        let segs = addr.segments();
        if segs.len() >= 3 && segs[0] == "surface" && segs[2] != "locked" {
            let edit = classify_surface_param(&segs[2..].join("/"));
            if edit != SurfaceEdit::Reorder && self.refuse_edit_if_locked(&segs[1].clone(), edit) {
                return false;
            }
        }
        // A widget's file, folder or place is set in its inspector, never as a value: the
        // project refuses the patch, so no undo step that changes nothing is left behind.
        if lumap_core::project::owner_only_address(address) {
            return false;
        }
        let Some(before) = self.project.get_param(&addr) else {
            return false;
        };
        // A hand on the Master fader stops a timed Master fade where it is.
        if address == "/show/master" {
            self.cancel_master_fade();
        }
        if before == value {
            return true;
        }
        let patch = ParamPatch {
            address: addr,
            value,
        };
        // Asked before the change lands: it reaches a whole-room effect on every projector,
        // as one undo step.
        let kin = self.kin_patches(&patch);
        if let Some(fb) = &self.feedback {
            for p in std::iter::once(&patch).chain(&kin) {
                fb.send(p);
            }
        }
        let command: Box<dyn lumap_core::undo::Command<lumap_core::project::Project>> =
            if kin.is_empty() {
                Box::new(SetValue {
                    key: address.to_string(),
                    before,
                    after: patch.value,
                })
            } else {
                Box::new(self.kin_command(&patch, before, &kin))
            };
        self.history
            .push_named(&mut self.project, format!("Change {address}"), command);
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Reads a parameter.
    pub fn get_param(&self, address: &str) -> Option<ParamValue> {
        ParamAddress::parse(address)
            .ok()
            .and_then(|a| self.project.get_param(&a))
    }

    /// Replaces a surface's warp through the history.
    pub fn set_warp(&mut self, surface: &str, warp: WarpKind) -> bool {
        if self.show_mode || self.refuse_if_locked(surface) {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.warp.clone()) else {
            return false;
        };
        if before == warp {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Move corners of {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Warp,
                before: Geometry::Warp(before),
                after: Geometry::Warp(warp),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Replaces a surface's crop through the history (coalesces while dragging).
    pub fn set_crop(&mut self, surface: &str, crop: Crop) -> bool {
        if self.show_mode || self.refuse_if_locked(surface) {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.crop) else {
            return false;
        };
        if before == crop {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Crop {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Crop,
                before: Geometry::Crop(before),
                after: Geometry::Crop(crop),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Edits a source's kind in place (transport, generator settings, paths) as one undo step
    /// and pushes the change into the live source without reopening files where possible.
    pub fn edit_source(&mut self, id: &str, f: impl FnOnce(&mut SourceKind)) -> bool {
        self.edit_source_live(id, true, f)
    }

    /// Edits a source's kind in place, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`]. Ambient-owned sources (`OWN_SOURCE`) can also be restyled while live.
    pub fn edit_source_live(
        &mut self,
        id: &str,
        commit: bool,
        f: impl FnOnce(&mut SourceKind),
    ) -> bool {
        let is_ambient = id.starts_with(lumap_core::project::OWN_SOURCE);
        if self.show_mode && !(is_ambient && self.wall_can_be_borrowed()) {
            return false;
        }
        let Some(before) = self.project.source(id).map(|s| s.kind.clone()) else {
            return false;
        };
        let mut after = before.clone();
        f(&mut after);
        if after == before {
            if commit {
                self.history.commit();
            }
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit {id}"),
            Box::new(SetSourceKind {
                id: id.to_string(),
                before: before.clone(),
                after: after.clone(),
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        if is_ambient {
            self.ambient_on_since = None;
        }
        let reopen = before.path() != after.path()
            || std::mem::discriminant(&before) != std::mem::discriminant(&after);
        if reopen {
            self.reload_sources();
        } else {
            self.sync_live_sources();
        }
        if self.show_mode {
            self.autosave_now();
            self.keep_ambient_live();
        }
        true
    }

    /// Replaces a surface's masks through the history.
    pub fn set_masks(&mut self, surface: &str, masks: Vec<Mask>) -> bool {
        if self.show_mode || self.refuse_if_locked(surface) {
            return false;
        }
        let Some(before) = self.project.surface(surface).map(|s| s.masks.clone()) else {
            return false;
        };
        if before == masks {
            return true;
        }
        self.history.push_named(
            &mut self.project,
            format!("Edit masks on {surface}"),
            Box::new(SetGeometry {
                surface: surface.into(),
                what: GeometryKind::Masks,
                before: Geometry::Masks(before),
                after: Geometry::Masks(masks),
            }),
        );
        self.dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Ends a drag so the next edit is a new undo step.
    pub fn commit(&mut self) {
        self.history.commit();
    }

    /// A fresh id with `prefix` that nothing in the project uses.
    pub fn fresh_id(&self, prefix: &str) -> String {
        self.project.fresh_id(prefix)
    }

    /// White-balance gains from bright unclipped scan pixels (ambient-subtracted & masked to
    /// the projector's lit footprint when available).
    pub fn measure_output_color_gain(&mut self, id: &str) -> Result<[f64; 3], String> {
        let scan = self
            .scans
            .get(id)
            .ok_or_else(|| format!("Scan projector {id} first to measure a white photo."))?;
        let gain = measure_white_balance_gain_from_scan(&scan).ok_or_else(|| {
            format!("Projector {id}'s scan photo has no bright unclipped pixels to measure.")
        })?;
        self.edit(move |p| {
            if let Some(out) = p.output_mut(id) {
                out.color.gain = gain;
            }
        });
        self.history.name_top(format!("Measure colour of {id}"));
        self.status = format!(
            "Measured white balance for {id}: R {:.2} · G {:.2} · B {:.2}",
            gain[0], gain[1], gain[2]
        );
        Ok(gain)
    }
}

fn srgb_to_linear(v: u8) -> f64 {
    let c = f64::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    }
}

fn gains_from_linear_samples(samples: &[[f64; 4]]) -> Option<[f64; 3]> {
    let peak = samples.iter().map(|s| s[3]).fold(0.0_f64, f64::max);
    let floor = (peak / 3.0).max(0.015);
    let (mut sr, mut sg, mut sb, mut n) = (0.0_f64, 0.0_f64, 0.0_f64, 0u64);
    for s in samples.iter().filter(|s| s[3] >= floor) {
        sr += s[0];
        sg += s[1];
        sb += s[2];
        n += 1;
    }
    if n == 0 {
        return None;
    }
    let (mr, mg, mb) = (sr / n as f64, sg / n as f64, sb / n as f64);
    let min_c = mr.min(mg).min(mb);
    if min_c <= 1e-4 {
        return None;
    }
    let round2 = |v: f64| ((v.clamp(0.2, 1.0)) * 100.0).round() / 100.0;
    Some([
        round2(linear_to_srgb(min_c / mr)),
        round2(linear_to_srgb(min_c / mg)),
        round2(linear_to_srgb(min_c / mb)),
    ])
}

/// Computes normalised `[R, G, B]` gains (`0.2..=1.0`) in linear light from bright unclipped pixels.
#[must_use]
pub fn measure_white_balance_gain(photo: &lumap_vision::Rgba) -> Option<[f64; 3]> {
    let samples: Vec<[f64; 4]> = photo
        .data
        .chunks_exact(4)
        .filter_map(|c| {
            let max_c = c[0].max(c[1]).max(c[2]);
            (c[3] >= 128 && (48..252).contains(&max_c)).then(|| {
                let lr = srgb_to_linear(c[0]);
                let lg = srgb_to_linear(c[1]);
                let lb = srgb_to_linear(c[2]);
                [lr, lg, lb, lr.max(lg).max(lb)]
            })
        })
        .collect();
    if samples.is_empty() {
        return None;
    }
    gains_from_linear_samples(&samples)
}

/// Computes white-balance `[R, G, B]` gains from a scan, subtracting `scan.black` in linear
/// light and masking strictly to the lit `framing.footprint` (falling back to photo-only when no
/// lit footprint exists).
#[must_use]
pub fn measure_white_balance_gain_from_scan(scan: &crate::scan::ScanData) -> Option<[f64; 3]> {
    let framing = lumap_vision::framing::check(&scan.white, &scan.black);
    if framing.bounds.is_none() {
        return measure_white_balance_gain(&scan.photo);
    }
    let (pw, ph) = (scan.photo.width, scan.photo.height);
    let (cw, ch) = (scan.black.width, scan.black.height);
    if pw == 0 || ph == 0 || cw == 0 || ch == 0 {
        return None;
    }
    let mut samples = Vec::new();
    for py in 0..ph {
        for px in 0..pw {
            let idx = ((py * pw + px) * 4) as usize;
            let c = &scan.photo.data[idx..idx + 4];
            let max_c = c[0].max(c[1]).max(c[2]);
            if c[3] < 128 || !(48..252).contains(&max_c) {
                continue;
            }
            let Some(cam_pt) = scan.map.get(px, py) else {
                continue;
            };
            let (cx, cy) = lumap_vision::correspondence::pixel_near(cam_pt, cw, ch);
            if framing.footprint.get(cx, cy) == 0 {
                continue;
            }
            let amb = srgb_to_linear(scan.black.get(cx, cy));
            let lr = (srgb_to_linear(c[0]) - amb).max(0.0);
            let lg = (srgb_to_linear(c[1]) - amb).max(0.0);
            let lb = (srgb_to_linear(c[2]) - amb).max(0.0);
            let dmax = lr.max(lg).max(lb);
            if dmax > 0.015 {
                samples.push([lr, lg, lb, dmax]);
            }
        }
    }
    if samples.is_empty() {
        return measure_white_balance_gain(&scan.photo);
    }
    gains_from_linear_samples(&samples)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Hears 241 frames at 60 a second of music played outside lumap, a beat on its meter
    /// every half second, from `t0` on, and counts the beats the looks are told.
    fn outside_beats(
        e: &mut Editor,
        reader: &lumap_sources::live_input::now_playing::FakeMedia,
        t0: std::time::Instant,
    ) -> usize {
        use lumap_sources::live_input::now_playing::MediaReading;
        let mut hits = 0;
        let mut was = 0.0;
        for k in 0..241u32 {
            let peak = if k > 0 && k % 30 == 0 { 0.8 } else { 0.1 };
            reader.set(MediaReading {
                peak,
                ..MediaReading::default()
            });
            e.hear_music(t0 + std::time::Duration::from_secs_f64(f64::from(k) / 60.0));
            let hit = e.sources.audio_pulse().beat_hit;
            if hit > was + 0.5 {
                hits += 1;
            }
            was = hit;
        }
        hits
    }

    #[test]
    fn music_from_other_apps_moves_the_looks_with_no_widget_only_while_the_switch_is_on() {
        use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};
        use std::sync::Arc;
        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let reader = Arc::new(FakeMedia::new(MediaReading::default()));
        let t0 = std::time::Instant::now();
        let later = |s: u64| t0 + std::time::Duration::from_secs(s);
        // Off (the default): a meter left open is closed, and the looks hear nothing.
        e.sources
            .listen_outside_with(Box::new(Direct::new(reader.clone())));
        assert_eq!(outside_beats(&mut e, &reader, later(1)), 0);
        assert!(!e.sources.listens_outside(), "the reader closes while off");
        assert_eq!(e.sources.audio_pulse(), lumap_sources::AudioPulse::QUIET);

        // On, with no Now Playing widget anywhere: the meter alone beats the looks.
        // (The fake goes in first, so the switch keeps it rather than opening the system's.)
        e.sources
            .listen_outside_with(Box::new(Direct::new(reader.clone())));
        assert!(e.set_outside_music(true));
        assert!(!e.set_outside_music(true), "already on");
        let hits = outside_beats(&mut e, &reader, later(10));
        // A beat every half second for four seconds (and perhaps one as the music starts).
        assert!((7..=9).contains(&hits), "a beat every half second: {hits}");
        assert!(e.sources.listens_outside());

        // Off again: the reader closes on the next frame.
        assert!(e.set_outside_music(false));
        e.hear_music(later(20));
        assert!(!e.sources.listens_outside());
        assert!(e.undo(), "the switch is one undo step");
        assert!(e.project.outside_music);
    }

    #[test]
    fn outside_system_sound_populates_real_bands_and_protected_notice() {
        use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
        use std::f64::consts::TAU;

        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let sound = FakeSystemSound::new(48_000);
        assert!(e.set_outside_music(true));
        e.sources.listen_outside_sound(Box::new(sound.clone()));

        let kick: Vec<f32> = (0..2048)
            .map(|i| (0.7 * (TAU * 70.0 * f64::from(i) / 48_000.0).sin()) as f32)
            .collect();
        sound.push(&kick, SoundState::Playing);
        let now = std::time::Instant::now();
        e.hear_music(now);
        assert!(e.last_outside.bands.is_some());
        assert_eq!(e.outside_music_notice(), None);

        sound.set_state(SoundState::Refused);
        e.hear_music(now + std::time::Duration::from_millis(20));
        assert_eq!(
            e.outside_music_notice(),
            Some(lumap_sources::now_playing::PROTECTED_STREAM_NOTICE)
        );
    }

    #[test]
    fn music_from_other_apps_never_beats_the_looks_faster_than_three_a_second() {
        use lumap_sources::live_input::system_sound::{FakeSystemSound, SoundState};
        use std::f64::consts::TAU;

        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let sound = FakeSystemSound::new(48_000);
        assert!(e.set_outside_music(true));
        e.sources.listen_outside_sound(Box::new(sound.clone()));

        // A kick drum over a hum, 60 frames a second: ten seconds at 179 beats a minute, where
        // a beat is a hair over a third of a second, then ten at 128.
        let t0 = std::time::Instant::now();
        let mut since_kick = 0.0_f64;
        let mut was = 0.0;
        let mut hits = Vec::new();
        for k in 0..1200u32 {
            let period = 60.0 / if k < 600 { 179.0 } else { 128.0 };
            let chunk: Vec<f32> = (0..800)
                .map(|_| {
                    let kick = 0.8 * (TAU * 60.0 * since_kick).sin() * (-since_kick / 0.06).exp();
                    let hum = 0.02 * (TAU * 220.0 * since_kick).sin();
                    since_kick += 1.0 / 48_000.0;
                    if since_kick >= period {
                        since_kick -= period;
                    }
                    (kick + hum) as f32
                })
                .collect();
            sound.push(&chunk, SoundState::Playing);
            let secs = f64::from(k) / 60.0;
            e.hear_music(t0 + std::time::Duration::from_secs_f64(secs));
            let hit = e.sources.audio_pulse().beat_hit;
            if hit > was + 1e-4 {
                hits.push(secs);
            }
            was = hit;
        }
        assert!(hits.len() >= 15, "the ear found the beat: {hits:?}");
        for pair in hits.windows(2) {
            assert!(
                pair[1] - pair[0] >= crate::pulse::BEAT_GAP_LEAST - 1e-5,
                "{hits:?}"
            );
        }
    }

    #[test]
    fn white_balance_subtracts_ambient_black_and_masks_to_lit_footprint() {
        let dir = tempfile::tempdir().unwrap();
        let (w, h) = (24u32, 24u32);
        let mut corr = lumap_vision::correspondence::Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: vec![[f32::NAN; 2]; (w * h) as usize],
            confidence: vec![255; (w * h) as usize],
            band: Vec::new(),
        };
        for y in 0..h {
            for x in 0..w {
                corr.proj[(y * w + x) as usize] = [x as f32, y as f32];
            }
        }
        // Left half: unlit wall (black == white == 80) painted bright red in photo -> must be masked out.
        // Right half: uniform ambient black = 80, projector adds pure white + green cast -> photo = [140, 210, 140].
        let black = lumap_vision::Gray::from_fn(w, h, |_, _| 80);
        let white = lumap_vision::Gray::from_fn(w, h, |x, _| if x >= w / 2 { 210 } else { 80 });
        let photo = lumap_vision::Rgba::from_fn(w, h, |x, _| {
            if x >= w / 2 {
                [140, 210, 140, 255]
            } else {
                [240, 40, 40, 255]
            }
        });
        let scan = crate::scan::ScanData::build(
            "left",
            dir.path().to_path_buf(),
            "",
            corr,
            white,
            black,
            &photo,
            &lumap_vision::graycode::ScanStats {
                valid_fraction: 1.0,
                mean_contrast: 0.7,
                bits_x: 5,
                bits_y: 5,
            },
        );
        let gain_from_scan = measure_white_balance_gain_from_scan(&scan).unwrap();
        // Footprint masking ignores the bright red left half (R gain stays 1.0, B stays near 1.0).
        assert!((gain_from_scan[0] - 1.0).abs() < 1e-9);
        assert!((gain_from_scan[2] - 1.0).abs() < 1e-9);
        // Subtracting ambient `black = 80` isolates the green projector cast more strongly than photo-only.
        let right_only = lumap_vision::Rgba::from_fn(12, 12, |_, _| [140, 210, 140, 255]);
        let gain_unsubtracted = measure_white_balance_gain(&right_only).unwrap();
        assert!(
            gain_from_scan[1] < gain_unsubtracted[1],
            "expected ambient subtraction to lower green gain ({} < {})",
            gain_from_scan[1],
            gain_unsubtracted[1]
        );
    }

    #[test]
    fn slow_source_leaves_other_sources_on_time_and_poll_sources_under_1ms() {
        use lumap_sources::{Frame, FrameSource};
        use std::sync::atomic::{AtomicU32, Ordering};
        use std::sync::Arc;
        use std::time::{Duration, Instant};

        struct Sleepy(Arc<AtomicU32>, std::sync::mpsc::Receiver<()>);
        impl FrameSource for Sleepy {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                std::thread::sleep(Duration::from_millis(300));
                // A preempted test thread may resume after the sleep. Keep this frame
                // in flight until the test has checked the fast source.
                let _ = self.1.recv_timeout(Duration::from_secs(5));
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                Some(Arc::new(Frame::solid(2, 2, [(n & 0xff) as u8, 0, 0, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        struct Fast(Arc<AtomicU32>);
        impl FrameSource for Fast {
            fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
                let n = self.0.fetch_add(1, Ordering::Relaxed) + 1;
                Some(Arc::new(Frame::solid(2, 2, [0, (n & 0xff) as u8, 0, 255])))
            }
            fn is_live(&self) -> bool {
                true
            }
        }

        let mut e = Editor::new(lumap_core::project::demo_project(), None);
        let (release, wait) = std::sync::mpsc::channel();
        let sleepy_calls = Arc::new(AtomicU32::new(0));
        let fast_calls = Arc::new(AtomicU32::new(0));
        let s0 = e.project.surfaces[0].id.clone();
        let s1 = e.project.surfaces[1].id.clone();
        e.project.surface_mut(&s0).unwrap().source = "sleepy".into();
        e.project.surface_mut(&s1).unwrap().source = "fast".into();
        e.sources
            .insert("fast".into(), Box::new(Fast(Arc::clone(&fast_calls))));
        e.enable_content_thread();

        // Warm once so thread wakeup settles before starting the sleepy source.
        e.sources.set_time(0.0);
        e.poll_sources_now(false);
        fast_calls.store(0, Ordering::Relaxed);
        e.sources.insert(
            "sleepy".into(),
            Box::new(Sleepy(Arc::clone(&sleepy_calls), wait)),
        );

        let mut max_poll = Duration::ZERO;
        for i in 1..=6u32 {
            e.sources.set_time(f64::from(i) * 0.016);
            let started = Instant::now();
            e.poll_sources(false);
            max_poll = max_poll.max(started.elapsed());
            std::thread::sleep(Duration::from_millis(16));
        }
        assert!(
            max_poll < Duration::from_millis(1),
            "poll_sources(false) must stay under 1 ms, took {max_poll:?}"
        );
        e.poll_sources(false);
        assert!(
            fast_calls.load(Ordering::Relaxed) >= 4,
            "fast source must stay on time while sleepy sleeps 300ms: {}",
            fast_calls.load(Ordering::Relaxed)
        );
        assert!(e.sources.frame("fast").is_some());
        assert!(
            e.sources.frame("sleepy").is_none(),
            "sleepy source must not publish a frame before release"
        );
        assert!(release.send(()).is_ok(), "sleepy source still connected");
    }
}
