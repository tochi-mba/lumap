//! Ambient: what the room shows between shows.
//!
//! The scene is in the project ([`lumap_core::project::Ambient`]) and when it plays is decided
//! by [`lumap_core::ambient::Flow`]. This is the editor's part: telling the flow what is going
//! on each frame, the commands a controller sends (`/ambient/on`, `/ambient/hold`,
//! `/ambient/toggle`), and the edits to the scene. Those edits are the one kind allowed while
//! live: an always-on room is live all day, and adding a clock to the lamp must not need it to
//! leave show mode. They touch the ambient scene and the sources made for it, nothing else.

#![allow(clippy::too_many_lines)]
use super::ambient_presets::clean;
use super::Editor;

#[path = "ambient_follower.rs"]
pub mod ambient_follower;
#[path = "ambient_night.rs"]
pub mod ambient_night;
#[path = "spatial_grab.rs"]
pub mod spatial_grab;

pub use ambient_follower::FollowerRemoteStatus;
pub use ambient_night::{NightPhase, NightStatus};
use lumap_core::ambient::{Look, Moment, Phase};
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::project::{BlendMode, Fit, Hours, Piece, Project, Source, SourceKind, OWN_SOURCE};
use lumap_core::words::count;
pub use spatial_grab::{GrabHapticCue, GrabPreview, GrabSummary};

/// What a piece shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// A source the show already has, by id.
    Source(String),
    /// A look, by name.
    Look(String),
    /// Something made for this piece (a clock).
    Kind(SourceKind),
    /// A new light of its own, as the Library makes it.
    Light(lumap_core::lamps::LightShape),
}

/// A piece to put on a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct Put {
    /// The piece's id; empty picks one from the surface's name.
    pub id: String,
    /// The surface it sits on.
    pub surface: String,
    /// What it shows.
    pub content: Content,
    /// Opacity; `None` keeps the replaced piece's, or 1.
    pub opacity: Option<f64>,
    /// Blend mode; `None` keeps the replaced piece's, or normal.
    pub blend: Option<BlendMode>,
    /// Its hours of the day: `None` keeps the replaced piece's (all day for a new one),
    /// `Some(None)` is all day.
    #[allow(clippy::option_option)] // keep the old hours, or set them (to none: all day)
    pub hours: Option<Option<Hours>>,
    /// Its sound: `None` keeps the replaced piece's, `Some(None)` takes it away.
    #[allow(clippy::option_option)] // keep the old sound, or set it (to none: silent)
    pub sound: Option<Option<lumap_core::project::ambient_sound::PieceSound>>,
}

/// The ambient scene's standing, for the status line, the phone remote and the lab.
#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    /// Switched on in the show.
    pub enabled: bool,
    /// Where it is.
    pub phase: Phase,
    /// How much of it is on the wall, 0 to 1.
    pub mix: f64,
    /// Seconds until it comes back, while it waits.
    pub next_in: Option<f64>,
    /// Held off until released.
    pub held: bool,
}

use lumap_core::undo::Command;

#[derive(Debug, Clone)]
struct SetAmbient {
    before_ambient: lumap_core::project::Ambient,
    after_ambient: lumap_core::project::Ambient,
    before_own: Vec<Source>,
    after_own: Vec<Source>,
    /// The room lamp an Atmosphere sets goes with the scene, in the same undo step.
    before_lamp: lumap_core::haptics::LightbarConfig,
    after_lamp: lumap_core::haptics::LightbarConfig,
    before_lights: Option<toml::Value>,
    after_lights: Option<toml::Value>,
}

fn replace_lights_extra(p: &mut Project, val: Option<&toml::Value>) {
    match val {
        Some(v) => {
            p.extra
                .insert(lumap_core::lamps::LIGHTS_EXTRA_KEY.into(), v.clone());
        }
        None => {
            p.extra.remove(lumap_core::lamps::LIGHTS_EXTRA_KEY);
        }
    }
}

fn replace_own_sources(sources: &mut Vec<Source>, own: &[Source]) {
    sources.retain(|s| !s.id.starts_with(OWN_SOURCE));
    sources.extend(own.iter().cloned());
}

impl Command<Project> for SetAmbient {
    fn apply(&self, p: &mut Project) {
        p.ambient = self.after_ambient.clone();
        replace_own_sources(&mut p.sources, &self.after_own);
        p.game.lightbar = self.after_lamp;
        replace_lights_extra(p, self.after_lights.as_ref());
    }
    fn revert(&self, p: &mut Project) {
        p.ambient = self.before_ambient.clone();
        replace_own_sources(&mut p.sources, &self.before_own);
        p.game.lightbar = self.before_lamp;
        replace_lights_extra(p, self.before_lights.as_ref());
    }
    fn coalesce_key(&self) -> Option<String> {
        Some("ambient-scene".into())
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after_ambient.clone_from(&l.after_ambient);
                self.after_own.clone_from(&l.after_own);
                self.after_lamp = l.after_lamp;
                self.after_lights.clone_from(&l.after_lights);
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Refuses a name a piece cannot have.
fn valid_piece_id(id: &str) -> Result<(), String> {
    if lumap_core::project::is_valid_id(id) {
        return Ok(());
    }
    Err(format!(
        "a piece id is letters, digits, - and _ only, not {id:?}"
    ))
}

/// How a piece put with `source` sits: the same content put again keeps how it sat, and new
/// content comes as suits it. `made` is content that is not in the show yet.
fn fit_of_put(p: &Project, old: Option<&Piece>, source: &str, made: Option<&SourceKind>) -> Fit {
    match (old, made) {
        (Some(o), None) if o.source == source => o.fit,
        (_, Some(kind)) => Fit::for_content(kind),
        (_, None) => p
            .source(source)
            .map_or_else(Fit::default, |s| Fit::for_content(&s.kind)),
    }
}

impl Editor {
    /// How much ambient light is in the room, 0 to 1: how much of the scene is on the wall,
    /// times how bright it is drawn (the room lamp follows this).
    pub fn ambient_mix(&self) -> f64 {
        let look = self.ambient_look();
        (look.mix * look.light * self.presence_look().shown_level()).clamp(0.0, 1.0)
    }

    /// How far the wall has crossed from the show to the ambient scene, 0 to 1. Presence, the
    /// hour and saving energy dim the scene's pieces instead
    /// ([`lumap_core::project::Project::with_ambient_look`]): the room goes dark rather than
    /// getting the show back.
    pub fn ambient_wall_mix(&self) -> f64 {
        self.ambient.mix()
    }

    /// What is on the wall this frame: how much of the scene, how much of the show, and how
    /// bright the scene is drawn. Saving energy takes light, never lets the show in.
    #[must_use]
    pub fn ambient_look(&self) -> Look {
        let look = self.ambient.look();
        Look {
            light: look.light * self.power.ambient_scale,
            ..look
        }
        .clamped()
    }

    /// The hour the scene's pieces are drawn for: the hour it is, a pinned scene override's
    /// snapshot hour, or, while a part of the day with nothing to draw fades to dark, the last
    /// one that had something.
    #[must_use]
    pub fn ambient_drawn_hour(&self) -> Option<f64> {
        if self.held_hour.is_none() {
            if let Some(t) = &self.presence.takeover {
                if let super::ambient_presence::TakeoverKind::Scene { pinned_hour, .. } = &t.kind {
                    return self.pinned_drawn_hour(t, *pinned_hour);
                }
            }
        }
        self.ambient_last_drawn
            .filter(|_| self.ambient.showing() && self.ambient.look().light > 0.0)
            .or(self.ambient_time)
    }

    /// The hour drawn while a change by hand holds the scene as it was at `pinned`: its pieces
    /// in full, never stopped half way through a crossfade. A hold that ends at the very change
    /// the clock is crossing to crosses with it, so its end is not a cut.
    fn pinned_drawn_hour(
        &self,
        hold: &super::ambient_presence::Takeover,
        pinned: Option<f64>,
    ) -> Option<f64> {
        let Some(pinned) = pinned else {
            return self.ambient_time;
        };
        let (p, sun) = (&self.project, self.today_sun());
        if let (Some(now), Some(until)) = (self.ambient_time, hold.until_unix_secs) {
            let left = until - self.wall_utc_secs();
            let ends_there = p.day_part_crossing(now, sun).is_some_and(|(_, to, _)| {
                // Within a second: the two are worked out from two readings of the clock.
                ((to - now).rem_euclid(24.0) * 3600.0 - left).abs() < 1.0
            });
            let ids = |hour| -> Vec<&str> {
                let pieces = p.ambient_pieces_at_with_sun(Some(hour), sun);
                pieces.into_iter().map(|(p, _)| p.id.as_str()).collect()
            };
            if ends_there && ids(now) == ids(pinned) {
                return Some(now);
            }
        }
        Some(
            p.day_part_crossing(pinned, sun)
                .map_or(pinned, |(from, ..)| from),
        )
    }

    /// Why the wall is dark while it is the scene's, in words for the card; `None` while there
    /// is something to see, or the wall is not the scene's.
    #[must_use]
    pub fn ambient_dark_because(&self) -> Option<&'static str> {
        if !self.ambient.showing() || self.current_ambient_drawable() {
            return None;
        }
        Some(if self.project.ambient_pieces().is_empty() {
            "The wall is dark: every piece is hidden."
        } else if self.project.ambient.level <= 0.0 {
            "The wall is dark: Ambient brightness is at 0."
        } else {
            "The wall is dark: no piece is set for this hour."
        })
    }

    /// Seconds the ambient scene has been fully on the wall with nobody touching anything
    /// (no controller, no edit to the scene); zero when it is not on.
    pub fn ambient_untouched_for(&self) -> f64 {
        self.ambient_on_since
            .map_or(0.0, |since| (self.sources.time() - since).max(0.0))
    }

    /// The ambient scene's standing as of this frame.
    pub fn ambient_standing(&self) -> Standing {
        Standing {
            enabled: self.project.ambient.enabled,
            phase: self.ambient.phase(),
            mix: self.ambient.mix(),
            next_in: self.ambient.next_in(),
            held: self.ambient.held(),
        }
    }

    /// True while a show has the room: it runs by itself, music plays, a cue fades, or a list
    /// stepped by hand is part way through. A list that was stopped, or is on its last cue, has
    /// given the room back.
    /// Whether the wall may be borrowed for a check, a close-up scan or a pattern: not live,
    /// or live with no show running (only the ambient scene, which steps aside for it and
    /// comes back). A room that idles in ambient is always live, and must still be checkable.
    #[must_use]
    pub fn wall_can_be_borrowed(&self) -> bool {
        !self.show_mode || !self.show_has_the_room()
    }

    pub(super) fn show_has_the_room(&self) -> bool {
        let part_way = self.cues.since.is_some()
            && self
                .cues
                .current
                .is_some_and(|i| i + 1 < self.project.cues.len());
        self.show_running() || self.cues.is_fading() || part_way
    }

    /// True while a calibration overlay is drawn over the show (it is not, live).
    pub(super) fn wall_is_needed(&self) -> bool {
        !self.show_mode && self.project.outputs.iter().any(|o| o.overlay.is_some())
    }

    /// True while something covers the wall and gives it back: a scan's stripes, a check's
    /// white, a pattern, the reveal after a scan, the ring of Borrow a Colour.
    pub(super) fn wall_is_borrowed(&self) -> bool {
        self.scan_pattern.is_some() || self.reveal.is_some() || self.borrow.up()
    }

    /// The cues, the music, any background-loaded scans, and then the ambient scene, moved to `now`.
    /// Returns how many items changed or loaded, counting a moving ambient fade as one.
    pub fn tick_show(&mut self, now: f64) -> usize {
        let scan_landed = usize::from(self.scans.receive());
        if scan_landed > 0 {
            self.invalidate_frame_scenes();
        }
        let moved = self.tick_cues(now) + usize::from(self.tick_master_fade(now));
        let cur_src_time = self.sources.time();
        if let Some(held) = self.av_sync.held_source_time(cur_src_time) {
            self.sources.set_time(held);
        }
        let before = self.ambient.look();
        let before_night = self.night_status();
        self.tick_ambient(now);
        let presence = usize::from(self.presence_moved());
        let night_moved = usize::from(self.night_status() != before_night);
        moved + usize::from(self.ambient.look() != before) + scan_landed + presence + night_moved
    }

    /// Today's local sunrise and sunset when the ambient schedule is set to follow the sun.
    #[must_use]
    pub fn today_sun(&self) -> Option<lumap_core::sun::SunTimes> {
        if self.project.ambient.sun_schedule != lumap_core::sun::SunSchedule::Solar {
            return None;
        }
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let off = lumap_sources::live_input::localtime::utc_offset();
        let loc = self
            .project
            .ambient
            .location
            .unwrap_or_else(|| lumap_core::sun::SunLocation::from_utc_offset(off));
        let local_day = (secs + i64::from(off)).div_euclid(86_400);
        let key = super::SunCacheKey {
            day: local_day,
            offset: off,
            lat_bits: loc.latitude.to_bits(),
            lon_bits: loc.longitude.to_bits(),
        };
        if let Ok(guard) = self.sun_cache.lock() {
            if let Some((cached_key, cached)) = *guard {
                if cached_key == key {
                    return cached;
                }
            }
        }
        let sun = lumap_core::sun::sun_times_unix(loc, secs, off);
        if let Ok(mut guard) = self.sun_cache.lock() {
            *guard = Some((key, sun));
        }
        sun
    }

    fn pinned_ambient_pieces(
        &self,
        ids: &[String],
    ) -> Vec<(&Piece, &lumap_core::project::Surface)> {
        self.project
            .ambient
            .pieces
            .iter()
            .filter(|p| p.visible && p.opacity > 0.0 && ids.iter().any(|id| id == &p.id))
            .filter_map(|p| Some((p, self.project.surface(&p.surface)?)))
            .filter(|(p, s)| {
                self.project.source(&p.source).is_some()
                    && self.project.output(&s.output).is_some_and(|o| o.enabled)
            })
            .collect()
    }

    /// Ambient pieces currently visible at `self.ambient_time` (accounting for solar times),
    /// or pinned by a scene-level manual override.
    #[must_use]
    pub fn current_ambient_pieces(&self) -> Vec<(&Piece, &lumap_core::project::Surface)> {
        if self.held_hour.is_none() {
            if let Some(t) = &self.presence.takeover {
                if let super::ambient_presence::TakeoverKind::Scene { pinned_pieces, .. } = &t.kind
                {
                    return self.pinned_ambient_pieces(pinned_pieces);
                }
            }
        }
        self.project
            .ambient_pieces_at_with_sun(self.ambient_time, self.today_sun())
    }

    /// Whether the ambient scene can draw anything right now (accounting for solar times).
    #[must_use]
    pub fn current_ambient_drawable(&self) -> bool {
        self.project.ambient.level > 0.0 && !self.current_ambient_pieces().is_empty()
    }

    /// Moves the ambient scene to `now` and returns how much of it is on the wall.
    pub fn tick_ambient(&mut self, now: f64) -> f64 {
        self.tick_takeover(now);
        let sun = self.today_sun();
        let held = self.hour_held_at(now);
        let hour = held.or_else(|| self.scene_hour());
        let a = &self.project.ambient;
        // The hour only matters to a scene whose pieces have hours; the swap is at once. An hour
        // held for a photograph comes first, and the room clock never freezes during a manual
        // override. Until the hour is known there is nothing to draw: the wall is dark.
        let follows = a.follows_the_clock();
        self.ambient_time = follows.then_some(hour).flatten();
        let waiting = follows && hour.is_none();
        let pinned = if held.is_none() {
            self.presence.takeover.as_ref().and_then(|t| match &t.kind {
                super::ambient_presence::TakeoverKind::Scene {
                    pinned_pieces,
                    pinned_hour,
                    ..
                } => Some((pinned_pieces, *pinned_hour)),
                _ => None,
            })
        } else {
            None
        };
        // Ambient brightness is not asked: at 0 the pieces are there, and dark.
        let drawable = !waiting
            && match pinned {
                Some((ids, _)) => !self.pinned_ambient_pieces(ids).is_empty(),
                None => !self
                    .project
                    .ambient_pieces_at_with_sun(self.ambient_time, sun)
                    .is_empty(),
            };
        if drawable {
            self.ambient_last_drawn = match pinned {
                Some((_, ph)) => ph.or(self.ambient_time),
                None => self.ambient_time,
            };
        }
        let moment = Moment {
            now,
            enabled: a.enabled,
            live: self.show_mode,
            running: self.show_has_the_room(),
            busy: self.wall_is_needed(),
            borrowed: self.wall_is_borrowed(),
            pieces: self.project.ambient_has_pieces(),
            drawable,
            after: a.after_seconds,
            fade_in: a.fade_seconds,
            fade_out: a.leave_seconds(),
        };
        let was = self.ambient.showing();
        let mix = self.ambient.tick(&moment);
        if self.ambient.phase() == Phase::On {
            self.ambient_on_since.get_or_insert(now);
        } else {
            self.ambient_on_since = None;
        }
        let presence_out = self.presence_look();
        let drawn_hour = self.ambient_drawn_hour();
        let audio_env = self.effective_audio_env();
        let heard = mix * self.ambient.look().light * f64::from(audio_env.room_gain_scale(true));
        if was != self.ambient.showing() {
            self.ambient_feedback();
        }
        // Its sounds follow visual mix (including GO leave fade, blackout, presence, wind-down,
        // asleep, and Focus) smoothly.
        let base = self.base_dir();
        self.ambient_sound
            .set_presence(presence_out.shown_level(), self.ambient.presence_pos());
        self.ambient_sound.tick_mix(
            &self.project,
            &base,
            heard,
            self.project.blackout,
            a.leave_seconds(),
            drawn_hour,
            sun,
        );
        if let Some(why) = self.ambient_sound.trouble.take() {
            self.status = why;
        }
        let _ = self.tick_followers(now);
        let night_hour = hour.or_else(|| self.scene_hour());
        let _ = self.tick_night_mode(now, night_hour);
        self.tell_last_light();
        let _ = self.tick_spatial_grab(now);
        let _ = self.tick_spatial_menu_frame(now);
        let _ = self.tick_gyro_audio_frame(now);
        // The wall loops follow the show's loops and the room's audio (going live, the show's
        // end, sleep, undo, a show taken in by the playlist): set again only when one changed.
        self.keep_wall_loops_in_step();
        let _ = self.step_snapshot_crossfade(now);
        let _ = self.tick_cast_overlays(now);
        mix
    }

    /// Tells OSC feedback whether the ambient scene is on the wall.
    fn ambient_feedback(&self) {
        if let (Some(fb), Ok(address)) = (&self.feedback, "/ambient/active".parse()) {
            fb.send(&ParamPatch {
                address,
                value: ParamValue::Bool(self.ambient.showing()),
            });
        }
    }

    /// `/ambient/on` (a value sets it, a bare press toggles), `/ambient/toggle`, `/ambient/hold`,
    /// `/ambient/resume` (Resume Auto) and `/ambient/override` (a value takes the room over or
    /// hands it back). A button that sends 1 when pressed and 0 when let go would show the
    /// scene and at once send it away, so `toggle` and `resume` ignore a zero.
    pub fn ambient_control(&mut self, verb: &str, value: &ParamValue, now: f64) -> bool {
        match (verb, value.as_bool()) {
            ("resume", Some(false)) => return true,
            ("resume", _) | ("override", Some(false)) => {
                self.resume_auto();
                return true;
            }
            ("override", _) => {
                self.take_over("override from a controller");
                return true;
            }
            _ => {}
        }
        match (verb, value.as_bool()) {
            ("on", Some(true)) => self.ambient.show(),
            ("on", Some(false)) => self.ambient.dismiss(now),
            ("on", None) | ("toggle", Some(true) | None) => {
                self.ambient.toggle(now);
            }
            ("toggle", Some(false)) => {}
            ("hold", on) => self.ambient.hold(on.unwrap_or(true), now),
            ("night", _) => return self.night_osc_control(value, now),
            _ => return false,
        }
        true
    }

    /// Shows the ambient scene now (`true`) or sends it away (`false`); the editor's "Preview
    /// on the wall" and the show screen's key.
    pub fn ambient_show(&mut self, on: bool) {
        let now = self.sources.time();
        if on {
            self.request_stage_owner(super::stage::StageTarget::Ambient, "Ambient");
        } else {
            self.ambient.dismiss(now);
        }
    }

    /// The single key or button: away if it shows, here if it does not.
    pub fn ambient_toggle(&mut self) -> bool {
        let now = self.sources.time();
        if self.ambient.showing() {
            self.ambient.toggle(now)
        } else {
            self.ambient_show(true);
            self.scene_asked_for_by_hand();
            self.ambient.asked_for()
        }
    }

    /// An edit to the ambient scene, committed as one undo step.
    pub fn edit_ambient(&mut self, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_ambient_live(true, f)
    }

    /// An edit to the ambient scene, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`]. It keeps the scene, the sources made for it and the room lamp;
    /// anything else `f` changes is left out.
    pub fn edit_ambient_live(&mut self, commit: bool, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_ambient_as(commit, "Edit ambient scene", f)
    }

    /// An edit to the ambient scene, committed as one undo step called `label`.
    pub fn edit_ambient_named(&mut self, label: &str, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_ambient_as(true, label, f)
    }

    fn edit_ambient_as(&mut self, commit: bool, label: &str, f: impl FnOnce(&mut Project)) -> bool {
        let mut staged = self.project.clone();
        f(&mut staged);
        staged.tidy_ambient();
        let after_lamp = staged.game.lightbar;
        let before_lamp = self.project.game.lightbar;
        let after_lights = staged
            .extra
            .get(lumap_core::lamps::LIGHTS_EXTRA_KEY)
            .cloned();
        let before_lights = self
            .project
            .extra
            .get(lumap_core::lamps::LIGHTS_EXTRA_KEY)
            .cloned();
        let after_ambient = staged.ambient;
        let after_own: Vec<Source> = staged
            .sources
            .into_iter()
            .filter(|s| s.id.starts_with(OWN_SOURCE))
            .collect();
        let before_own: Vec<Source> = self
            .project
            .sources
            .iter()
            .filter(|s| s.id.starts_with(OWN_SOURCE))
            .cloned()
            .collect();
        if after_ambient == self.project.ambient
            && after_own == before_own
            && after_lamp == before_lamp
            && after_lights == before_lights
        {
            if commit {
                self.history.commit();
            }
            return false;
        }
        let before_level = self.project.ambient.level;
        let dimmed = (after_ambient.level - before_level).abs() > 1e-9;
        let only_level_changed = after_own == before_own
            && after_lamp == before_lamp
            && after_lights == before_lights
            && {
                let mut cmp = after_ambient.clone();
                cmp.level = before_level;
                cmp == self.project.ambient
            };
        let before_sources = self.project.sources.clone();
        let before_ambient = std::mem::replace(&mut self.project.ambient, after_ambient.clone());
        replace_own_sources(&mut self.project.sources, &after_own);
        self.project.game.lightbar = after_lamp;
        replace_lights_extra(&mut self.project, after_lights.as_ref());
        self.history.push_applied(
            Some(label.into()),
            Box::new(SetAmbient {
                before_ambient,
                after_ambient,
                before_own,
                after_own,
                before_lamp,
                after_lamp,
                before_lights,
                after_lights,
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        self.ambient_on_since = None;
        self.sync_ambient_sources(&before_sources);
        self.sync_live_sources();
        if self.show_mode {
            if commit {
                self.autosave_now();
            }
            self.keep_ambient_live();
        }
        if commit {
            self.keep_room_ambient();
        }
        if dimmed && only_level_changed {
            self.take_over_brightness("the brightness was set by hand", before_level);
        } else if self.presence.takeover.is_none() {
            self.presence.last_level = Some(self.project.ambient.level);
        }
        true
    }

    /// Opens only new sources or `OWN_SOURCE`s whose kind changed relative to `previous`, leaving
    /// unchanged running ambient sources (media decoders, shaders) open.
    fn sync_ambient_sources(&mut self, previous: &[Source]) {
        self.only_ticks_turn_on();
        let base = self.base_dir();
        let mut opened = false;
        for source in &self.project.sources {
            let made_for_ambient = source.id.starts_with(OWN_SOURCE);
            let unchanged = self.sources.contains(&source.id)
                && (!made_for_ambient
                    || previous
                        .iter()
                        .find(|p| p.id == source.id)
                        .is_some_and(|p| p.kind == source.kind));
            if unchanged {
                continue;
            }
            match lumap_sources::open_source_with(source, &base, &self.cameras) {
                Ok(s) => self.sources.insert(source.id.clone(), s),
                Err(e) => {
                    log::warn!("source {:?}: {e}", source.id);
                    self.status = format!("{} could not be opened: {e}", source.id);
                    continue;
                }
            }
            opened = true;
        }
        if opened {
            self.sources_epoch += 1;
        }
    }

    /// Opens the sources the project has and the running set does not, and nothing else: the
    /// films and cameras already playing are not touched.
    pub fn open_new_sources(&mut self) {
        self.only_ticks_turn_on();
        let base = self.base_dir();
        let mut opened = false;
        for source in &self.project.sources {
            let made_for_ambient = source.id.starts_with(OWN_SOURCE);
            if self.sources.contains(&source.id) && !made_for_ambient {
                continue;
            }
            match lumap_sources::open_source_with(source, &base, &self.cameras) {
                Ok(s) => self.sources.insert(source.id.clone(), s),
                Err(e) => {
                    log::warn!("source {:?}: {e}", source.id);
                    self.status = format!("{} could not be opened: {e}", source.id);
                    continue;
                }
            }
            opened = true;
        }
        if opened {
            self.sources_epoch += 1;
        }
    }

    /// Writes the autosave file now, live or not. Quietly does nothing for a show never saved.
    pub(super) fn autosave_now(&mut self) {
        let Some(path) = &self.path else { return };
        let auto = crate::autosave::autosave_path(path);
        if self.recovery.as_ref() == Some(&auto) || !self.make_way_for_autosave(&auto) {
            return;
        }
        if !self.settle_private().safe {
            self.status = format!("autosave failed: {}", super::private_here::NOT_SAFE_YET);
            return;
        }
        match crate::autosave::write(&self.for_the_file(&self.project), &auto, &self.autosave_id) {
            Ok(()) => {
                self.autosaved = Some(auto);
                self.autosave.mark_saved(std::time::Instant::now());
            }
            Err(e) => self.status = format!("autosave failed: {e}"),
        }
    }

    /// Puts a piece on a surface: a new one, or in place of the piece with the same id. Every
    /// other piece stays exactly as it is. Returns the piece's id.
    pub fn ambient_put(&mut self, put: Put) -> Result<String, String> {
        self.ambient_put_at(put, None)
    }

    /// [`Self::ambient_put`] on one part of the surface: `zone` is the part the piece keeps
    /// to, so several pieces share a surface. `None` keeps the replaced piece's zone (the
    /// whole surface for a new piece).
    pub fn ambient_put_at(
        &mut self,
        put: Put,
        zone: Option<lumap_core::ambient::zones::Zone>,
    ) -> Result<String, String> {
        let p = &self.project;
        if p.surface(&put.surface).is_none() {
            return Err(format!("no surface {:?}", put.surface));
        }
        let id = if put.id.trim().is_empty() {
            p.ambient.fresh_id(&put.surface)
        } else {
            put.id.trim().to_string()
        };
        valid_piece_id(&id)?;
        let own = format!("{OWN_SOURCE}{id}");
        let zone = zone.or_else(|| p.ambient.piece(&id).and_then(|o| o.zone));
        // The shape of the place it is put: its surface's, or its zone's part of it.
        let shape =
            || shape_of(p, &put.surface).map(|a| zone.map_or(a, |z| a * z.w / z.h.max(1e-9)));
        let light = match put.content {
            Content::Light(shape) => Some(shape),
            _ => None,
        };
        let (source, made) = match put.content {
            Content::Source(s) => {
                if p.source(&s).is_none() {
                    return Err(format!("no source {s:?}"));
                }
                (s, None)
            }
            Content::Look(name) => {
                let look = lumap_core::looks::find(&name)
                    .ok_or_else(|| format!("no look called {name:?}"))?;
                // The same look on the same piece keeps the colour and speed it was given.
                let kind = look.in_place_of(p.source(&own).map(|s| &s.kind));
                (own, Some(kind))
            }
            Content::Kind(SourceKind::DeviceStatus(mut d)) => {
                // A status panel keeps its icons' shape on the place it is put.
                if d.wide <= 0.0 {
                    d.wide = shape().unwrap_or(0.0) as f32;
                }
                (own, Some(SourceKind::DeviceStatus(d)))
            }
            Content::Kind(SourceKind::NowPlaying(mut np)) => {
                if np.wide <= 0.0 {
                    np.wide = shape().unwrap_or(0.0) as f32;
                }
                (own, Some(SourceKind::NowPlaying(np)))
            }
            Content::Kind(kind) => (own, Some(kind)),
            Content::Light(_) => (own, Some(SourceKind::Solid { color: [1.0; 4] })),
        };
        let old = p.ambient.piece(&id);
        let piece = Piece {
            opacity: put
                .opacity
                .or(old.map(|o| o.opacity))
                .unwrap_or(1.0)
                .clamp(0.0, 1.0),
            blend_mode: put
                .blend
                .or(old.map(|o| o.blend_mode))
                .unwrap_or(BlendMode::Normal),
            visible: old.is_none_or(|o| o.visible),
            backdrop: old.is_some_and(|o| o.backdrop),
            hours: put.hours.unwrap_or(old.and_then(|o| o.hours)),
            // New hours replace every stretch of the day the old piece had.
            more_hours: match (put.hours, old) {
                (None, Some(o)) => o.more_hours.clone(),
                _ => Vec::new(),
            },
            sound: put
                .sound
                .unwrap_or_else(|| old.and_then(|o| o.sound.clone())),
            style_pack: old.and_then(|o| o.style_pack),
            layers: old.map(|o| o.layers.clone()).unwrap_or_default(),
            zone,
            fit: fit_of_put(p, old, &source, made.as_ref()),
            ..Piece::new(&id, &put.surface, &source)
        };
        self.check_ambient_piece_travel(
            &piece,
            made.as_ref().or_else(|| p.source(&source).map(|s| &s.kind)),
        )?;
        self.edit_ambient(|p| {
            if let Some(kind) = made {
                p.sources.retain(|s| s.id != source);
                p.sources.push(Source {
                    id: source.clone(),
                    kind,
                });
                // What was here before may have been a light; what is here now says what it is.
                lumap_core::lamps::forget_light(p, &source);
                if let Some(shape) = light {
                    lumap_core::lamps::LightSettings::new(shape).write(p, &source);
                }
            }
            p.ambient.put(piece);
        });
        let problems: Vec<String> = self
            .project
            .validate()
            .into_iter()
            .filter(|i| i.error && i.message.contains("ambient"))
            .map(|i| i.message)
            .collect();
        if !problems.is_empty() {
            self.undo_ambient();
            return Err(problems.join("; "));
        }
        crate::lab::lint::refresh_all_ambient(self);
        self.exit_game_mode_for_content(&id);
        self.status = format!("ambient: {id} on {}", put.surface);
        Ok(id)
    }

    /// Takes back the last ambient edit, live or not (a piece that turned out not to be valid).
    fn undo_ambient(&mut self) {
        let prev = self.project.clone();
        if self.history.undo(&mut self.project) {
            self.reconcile_after_project_change(&prev);
        }
    }

    /// Takes one piece out. Returns false when there is none with that id.
    pub fn ambient_remove(&mut self, id: &str) -> bool {
        if self.project.ambient.piece(id).is_none() {
            return false;
        }
        self.edit_ambient(|p| {
            p.ambient.remove(id);
        })
    }

    /// Takes every piece out. Returns how many there were.
    pub fn ambient_clear(&mut self) -> usize {
        let n = self.project.ambient.pieces.len();
        self.edit_ambient(|p| p.ambient.pieces.clear());
        n
    }

    /// "Use what is on the wall": one piece for every surface that is lit now, showing what it
    /// shows now, in place of the pieces there were. Returns how many pieces it made.
    pub fn ambient_keep_wall(&mut self) -> usize {
        let pieces: Vec<Piece> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.visible && s.opacity > 0.0)
            .map(|s| Piece {
                opacity: s.opacity.clamp(0.0, 1.0),
                blend_mode: s.blend_mode,
                fit: s.fit,
                ..Piece::new(&s.id, &s.id, &s.source)
            })
            .collect();
        let n = pieces.len();
        if n > 0 {
            self.edit_ambient(|p| p.ambient.pieces = pieces);
            self.status = format!(
                "ambient: kept {surfaces} as they are on the wall",
                surfaces = count(n, "surface")
            );
        }
        n
    }

    /// Changes the scene's settings (switched on, wait, fade, brightness) through `f`.
    pub fn ambient_settings(&mut self, f: impl FnOnce(&mut lumap_core::project::Ambient)) -> bool {
        self.ambient_settings_live(true, f)
    }

    /// Changes the scene's settings, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`].
    pub fn ambient_settings_live(
        &mut self,
        commit: bool,
        f: impl FnOnce(&mut lumap_core::project::Ambient),
    ) -> bool {
        self.edit_ambient_live(commit, |p| {
            f(&mut p.ambient);
            p.ambient.after_seconds = clean(p.ambient.after_seconds, 0.0, 86_400.0, 20.0);
            p.ambient.fade_seconds = clean(p.ambient.fade_seconds, 0.0, 600.0, 3.0);
            p.ambient.level = clean(p.ambient.level, 0.0, 1.0, 1.0);
            p.ambient.sound_level = clean(p.ambient.sound_level, 0.0, 1.0, 0.8);
            if let Some(loc) = &mut p.ambient.location {
                loc.latitude = clean(loc.latitude, -90.0, 90.0, 51.5);
                loc.longitude = clean(loc.longitude, -180.0, 180.0, 0.0);
            }
        })
    }

    /// The sources the ambient scene needs drawn this frame: those of its pieces, while any of
    /// it is on the wall.
    pub fn ambient_sources(&self) -> Vec<&str> {
        if !self.ambient.showing() {
            return Vec::new();
        }
        self.current_ambient_pieces()
            .into_iter()
            .map(|(piece, _)| piece.source.as_str())
            .collect()
    }

    /// The sources of the pieces on their way in while one part of the day crosses into the
    /// next, on the wall or in a previewed hour: run before their hour strikes, or
    /// what fades in is a picture that has stood still since they were last shown.
    pub(super) fn ambient_arriving_sources(&self) -> Vec<String> {
        let sun = self.today_sun();
        let on_wall = self.ambient_drawn_hour().filter(|_| self.ambient.showing());
        [on_wall, self.preview_hour]
            .into_iter()
            .flatten()
            .filter_map(|hour| self.project.day_part_crossing(hour, sun))
            .flat_map(|(_, to, _)| self.project.ambient_pieces_at_with_sun(Some(to), sun))
            .map(|(piece, _)| piece.source.clone())
            .collect()
    }
}

pub use super::ambient_atmosphere::{AmbientPreset, Season, When};
pub use super::ambient_presets::shape_of;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "ambient_takeover_tests.rs"]
mod takeover_persistence_tests;
