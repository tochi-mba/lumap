//! Ambient: what the room shows between shows.
//!
//! The scene is in the project ([`lumap_core::project::Ambient`]) and when it plays is decided
//! by [`lumap_core::ambient::Flow`]. This is the editor's part: telling the flow what is going
//! on each frame, the commands a controller sends (`/ambient/on`, `/ambient/hold`,
//! `/ambient/toggle`), and the edits to the scene. Those edits are the one kind allowed while
//! live: an always-on room is live all day, and adding a clock to the lamp must not need it to
//! leave show mode. They touch the ambient scene and the sources made for it, nothing else.

use super::Editor;
use lumap_core::ambient::{Moment, Phase};
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::project::{BlendMode, Hours, Piece, Project, Source, SourceKind, OWN_SOURCE};
use lumap_sources::timepiece::WallClock as _;

/// What a piece shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Content {
    /// A source the show already has, by id.
    Source(String),
    /// A look, by name.
    Look(String),
    /// Something made for this piece (a clock).
    Kind(SourceKind),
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
}

fn replace_own_sources(sources: &mut Vec<Source>, own: &[Source]) {
    sources.retain(|s| !s.id.starts_with(OWN_SOURCE));
    sources.extend(own.iter().cloned());
}

impl Command<Project> for SetAmbient {
    fn apply(&self, p: &mut Project) {
        p.ambient = self.after_ambient.clone();
        replace_own_sources(&mut p.sources, &self.after_own);
    }
    fn revert(&self, p: &mut Project) {
        p.ambient = self.before_ambient.clone();
        replace_own_sources(&mut p.sources, &self.before_own);
    }
    fn coalesce_key(&self) -> Option<String> {
        Some("ambient-scene".into())
    }
    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match later.as_any().downcast_ref::<Self>() {
            Some(l) => {
                self.after_ambient = l.after_ambient.clone();
                self.after_own = l.after_own.clone();
                true
            }
            _ => false,
        }
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl Editor {
    /// How much of the ambient scene is on the wall, 0 to 1.
    pub fn ambient_mix(&self) -> f64 {
        (self.ambient.mix() * self.power.ambient_scale * self.ambient.presence_output().level_scale)
            .clamp(0.0, 1.0)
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

    fn show_has_the_room(&self) -> bool {
        let part_way = self.cues.since.is_some()
            && self
                .cues
                .current
                .is_some_and(|i| i + 1 < self.project.cues.len());
        self.show_running() || self.cues.is_fading() || part_way
    }

    /// True while the wall is needed for something that is not a picture: a scan's stripes, a
    /// pattern, the reveal after a scan, a calibration overlay.
    fn wall_is_needed(&self) -> bool {
        self.scan_pattern.is_some()
            || self.reveal.is_some()
            || self.project.outputs.iter().any(|o| o.overlay.is_some())
    }

    /// The cues, the music and then the ambient scene, moved to `now`. Returns how many
    /// parameters moved, counting a moving ambient fade as one.
    pub fn tick_show(&mut self, now: f64) -> usize {
        let moved = self.tick_cues(now);
        let before = self.ambient.mix();
        let after = self.tick_ambient(now);
        moved + usize::from((after - before).abs() > 0.0)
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

    /// Ambient pieces currently visible at `self.ambient_time` (accounting for solar times).
    #[must_use]
    pub fn current_ambient_pieces(&self) -> Vec<(&Piece, &lumap_core::project::Surface)> {
        self.project
            .ambient_pieces_at_with_sun(self.ambient_time, self.today_sun())
    }

    /// Whether the ambient scene can draw anything right now (accounting for solar times).
    #[must_use]
    pub fn current_ambient_drawable(&self) -> bool {
        self.project
            .ambient_drawable_at_with_sun(self.ambient_time, self.today_sun())
    }

    /// Moves the ambient scene to `now` and returns how much of it is on the wall.
    pub fn tick_ambient(&mut self, now: f64) -> f64 {
        let sun = self.today_sun();
        let a = &self.project.ambient;
        // The hour only matters to a scene whose pieces have hours; the swap is at once.
        self.ambient_time = a.follows_the_clock().then(|| {
            use lumap_sources::timepiece::WallClock as _;
            self.ambient_hour.unwrap_or_else(|| {
                let secs = self
                    .fixed_clock_secs
                    .unwrap_or_else(|| lumap_sources::timepiece::SystemClock.seconds_of_day());
                secs / 3600.0
            })
        });
        let moment = Moment {
            now,
            enabled: a.enabled,
            live: self.show_mode,
            running: self.show_has_the_room(),
            busy: self.wall_is_needed(),
            drawable: self
                .project
                .ambient_drawable_at_with_sun(self.ambient_time, sun),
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
        let presence_out = self.ambient.presence_output();
        if was != self.ambient.showing() {
            self.ambient_feedback();
        }
        // Its sounds follow visual mix (including GO leave fade, blackout, and presence) smoothly.
        let base = self.base_dir();
        self.ambient_sound
            .set_presence(presence_out.level_scale, self.ambient.presence_pos());
        self.ambient_sound.tick_mix(
            &self.project,
            &base,
            mix,
            self.project.blackout,
            a.leave_seconds(),
            self.ambient_time,
            sun,
        );
        if let Some(why) = self.ambient_sound.trouble.take() {
            self.status = why;
        }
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

    /// `/ambient/on` (a value sets it, a bare press toggles), `/ambient/toggle`, `/ambient/hold`.
    /// A button that sends 1 when pressed and 0 when let go would show the scene and at once
    /// send it away, so `toggle` ignores a zero.
    pub fn ambient_control(&mut self, verb: &str, value: &ParamValue, now: f64) -> bool {
        match (verb, value.as_bool()) {
            ("on", Some(true)) => self.ambient.show(),
            ("on", Some(false)) => self.ambient.dismiss(now),
            ("on", None) | ("toggle", Some(true) | None) => {
                self.ambient.toggle(now);
            }
            ("toggle", Some(false)) => {}
            ("hold", on) => self.ambient.hold(on.unwrap_or(true), now),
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
        if !self.ambient.showing() {
            self.ambient_show(true);
            self.ambient.asked_for()
        } else {
            self.ambient.toggle(now)
        }
    }

    /// An edit to the ambient scene, committed as one undo step.
    pub fn edit_ambient(&mut self, f: impl FnOnce(&mut Project)) -> bool {
        self.edit_ambient_live(true, f)
    }

    /// An edit to the ambient scene, optionally coalescing continuous drags until `commit` or
    /// [`Editor::commit`].
    pub fn edit_ambient_live(&mut self, commit: bool, f: impl FnOnce(&mut Project)) -> bool {
        let mut staged = self.project.clone();
        f(&mut staged);
        staged.tidy_ambient();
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
        if after_ambient == self.project.ambient && after_own == before_own {
            if commit {
                self.history.commit();
            }
            return false;
        }
        let before_sources = self.project.sources.clone();
        let before_ambient = std::mem::replace(&mut self.project.ambient, after_ambient.clone());
        replace_own_sources(&mut self.project.sources, &after_own);
        self.history.push_applied(
            Some("Edit ambient scene".into()),
            Box::new(SetAmbient {
                before_ambient,
                after_ambient,
                before_own,
                after_own,
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.invalidate_frame_scenes();
        self.ambient_on_since = None;
        self.sync_ambient_sources(&before_sources);
        self.sources.sync(&self.project);
        if self.show_mode {
            if commit {
                self.autosave_now();
            }
            self.keep_ambient_live();
        }
        true
    }

    /// Opens only new sources or `OWN_SOURCE`s whose kind changed relative to `previous`, leaving
    /// unchanged running ambient sources (media decoders, shaders) open.
    fn sync_ambient_sources(&mut self, previous: &[lumap_core::project::Source]) {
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
        match self.project.save(&auto) {
            Ok(()) => self.autosave.mark_saved(std::time::Instant::now()),
            Err(e) => self.status = format!("autosave failed: {e}"),
        }
    }

    /// Puts a piece on a surface: a new one, or in place of the piece with the same id. Every
    /// other piece stays exactly as it is. Returns the piece's id.
    pub fn ambient_put(&mut self, put: Put) -> Result<String, String> {
        let p = &self.project;
        if p.surface(&put.surface).is_none() {
            return Err(format!("no surface {:?}", put.surface));
        }
        let id = if put.id.trim().is_empty() {
            p.ambient.fresh_id(&put.surface)
        } else {
            put.id.trim().to_string()
        };
        if !lumap_core::project::is_valid_id(&id) {
            return Err(format!(
                "a piece id is letters, digits, - and _ only, not {id:?}"
            ));
        }
        let own = format!("{OWN_SOURCE}{id}");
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
                (own, Some(look.source_kind()))
            }
            Content::Kind(SourceKind::DeviceStatus(mut d)) => {
                // A status panel keeps its icons' shape on the place it is put.
                if d.wide <= 0.0 {
                    d.wide = shape_of(p, &put.surface).unwrap_or(0.0) as f32;
                }
                (own, Some(SourceKind::DeviceStatus(d)))
            }
            Content::Kind(SourceKind::NowPlaying(mut np)) => {
                if np.wide <= 0.0 {
                    np.wide = shape_of(p, &put.surface).unwrap_or(0.0) as f32;
                }
                (own, Some(SourceKind::NowPlaying(np)))
            }
            Content::Kind(kind) => (own, Some(kind)),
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
            sound: put
                .sound
                .unwrap_or_else(|| old.and_then(|o| o.sound.clone())),
            style_pack: old.and_then(|o| o.style_pack),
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
        crate::editor::lab::lint::refresh_all_ambient(self);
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
                ..Piece::new(&s.id, &s.id, &s.source)
            })
            .collect();
        let n = pieces.len();
        if n > 0 {
            self.edit_ambient(|p| p.ambient.pieces = pieces);
            self.status = format!("ambient: kept {n} surface(s) as they are on the wall");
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

    /// Applies one of the 1-click Ambient Room Presets (creating a projector and surface if empty),
    /// exits Game Mode, switches between-shows Ambient on, and shows it live immediately in one
    /// atomic undo step.
    #[allow(clippy::too_many_lines)]
    pub fn apply_ambient_preset(&mut self, preset: AmbientPreset) -> bool {
        if self.show_mode {
            return false;
        }
        self.exit_game_mode_for_content(preset.label());
        let ok = self.edit_named(format!("Apply {} preset", preset.label()), |p| {
            if p.outputs.is_empty() {
                let oid = p.fresh_id("output");
                p.outputs.push(lumap_core::project::Output {
                    id: oid,
                    width: 1920,
                    height: 1080,
                    enabled: true,
                    blend: lumap_core::blend::EdgeBlend::none(),
                    color: lumap_core::project::ColorAdjust::default(),
                    placement: None,
                    overlay: None,
                    scan: None,
                });
            }
            if p.surfaces.is_empty() {
                if let Some(first_out) = p.outputs.first().map(|o| o.id.clone()) {
                    if p.sources.is_empty() {
                        let grid = SourceKind::TestPattern {
                            pattern: lumap_core::project::TestPattern::Grid,
                        };
                        let grid_id = p.fresh_id(grid.label());
                        p.sources.push(Source {
                            id: grid_id,
                            kind: grid,
                        });
                    }
                    if let Some(src_id) = p.sources.first().map(|s| s.id.clone()) {
                        let sid = p.fresh_id("surface");
                        p.surfaces.push(lumap_core::project::Surface {
                            id: sid,
                            output: first_out,
                            source: src_id,
                            z: 0,
                            visible: true,
                            opacity: 1.0,
                            level: 1.0,
                            source_quad: None,
                            pins: Vec::new(),
                            blend_mode: BlendMode::Normal,
                            crop: lumap_core::project::Crop::default(),
                            warp: lumap_core::warp::WarpKind::default(),
                            masks: Vec::new(),
                            locked: false,
                            face_anchor: None,
                        });
                    }
                }
            }
            let sids: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
            if sids.is_empty() {
                return;
            }
            let primary = sids[0].clone();
            let secondary = sids.get(1).unwrap_or(&primary).clone();
            let tertiary = sids.get(2).unwrap_or(&secondary).clone();

            let clock_kind = |face| SourceKind::Clock {
                face,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            };
            let add_piece = |proj: &mut Project,
                             id: &str,
                             surface: &str,
                             kind: SourceKind,
                             backdrop: bool,
                             opacity: f64| {
                let src_id = format!("{OWN_SOURCE}{id}");
                proj.sources.retain(|s| s.id != src_id);
                proj.sources.push(Source {
                    id: src_id.clone(),
                    kind,
                });
                proj.ambient.put(Piece {
                    opacity,
                    blend_mode: if surface == primary && backdrop {
                        BlendMode::Normal
                    } else {
                        BlendMode::Screen
                    },
                    visible: true,
                    backdrop,
                    ..Piece::new(id, surface, &src_id)
                });
            };

            p.ambient.pieces.clear();
            p.ambient.enabled = true;
            p.ambient.adapt_to_room_light = true;
            match preset {
                AmbientPreset::WarmRoom => {
                    let warm = lumap_core::looks::find("Candlelight")
                        .map(|l| l.source_kind())
                        .unwrap_or(SourceKind::Solid {
                            color: [1.0, 0.65, 0.25, 1.0],
                        });
                    add_piece(p, "preset-warm-look", &primary, warm, true, 0.9);
                    add_piece(
                        p,
                        "preset-warm-clock",
                        &secondary,
                        clock_kind(lumap_core::project::ClockFace::Analog),
                        false,
                        1.0,
                    );
                    p.ambient.level = 0.85;
                    if let Some((rgb, on, off)) =
                        lumap_core::haptics::LightbarConfig::parse_spec("warm")
                    {
                        p.game.lightbar.rgb = rgb;
                        p.game.lightbar.flash_on = on;
                        p.game.lightbar.flash_off = off;
                    }
                }
                AmbientPreset::DeskFocus => {
                    add_piece(
                        p,
                        "preset-focus-clock",
                        &primary,
                        clock_kind(lumap_core::project::ClockFace::Digital),
                        false,
                        1.0,
                    );
                    add_piece(
                        p,
                        "preset-focus-music",
                        &secondary,
                        SourceKind::NowPlaying(Default::default()),
                        false,
                        1.0,
                    );
                    add_piece(
                        p,
                        "preset-focus-status",
                        &tertiary,
                        SourceKind::DeviceStatus(Default::default()),
                        false,
                        0.95,
                    );
                    p.ambient.level = 0.9;
                }
                AmbientPreset::CalmNight => {
                    let night = lumap_core::looks::find("Starfield")
                        .map(|l| l.source_kind())
                        .unwrap_or(SourceKind::Solid {
                            color: [0.08, 0.06, 0.18, 1.0],
                        });
                    add_piece(p, "preset-night-look", &primary, night, true, 0.8);
                    add_piece(
                        p,
                        "preset-night-clock",
                        &secondary,
                        clock_kind(lumap_core::project::ClockFace::Orbit),
                        false,
                        0.9,
                    );
                    p.ambient.level = 0.55;
                    if let Some((rgb, on, off)) =
                        lumap_core::haptics::LightbarConfig::parse_spec("#a855f7")
                    {
                        p.game.lightbar.rgb = rgb;
                        p.game.lightbar.flash_on = on;
                        p.game.lightbar.flash_off = off;
                    }
                }
            }
        });
        if !ok || self.project.surfaces.is_empty() {
            return false;
        }
        crate::editor::lab::lint::refresh_all_ambient(self);
        self.ambient_show(true);
        self.invalidate_frame_scenes();
        self.status = format!("Ambient preset \"{}\" is live on the wall", preset.label());
        true
    }

    fn check_ambient_piece_travel(
        &self,
        piece: &Piece,
        source_kind: Option<&SourceKind>,
    ) -> Result<(), String> {
        use lumap_core::project::ambient_sound::{check_track_travel, TrackPoint};
        let base = self.base_dir();
        let (w, h) = self
            .project
            .surface(&piece.surface)
            .and_then(|s| self.project.output(&s.output))
            .map_or((1920.0, 1080.0), |o| {
                (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
            });

        let mut checks: Vec<(std::path::PathBuf, bool)> = Vec::new();
        if let Some(track) = piece.sound.as_ref().and_then(|s| s.track.as_ref()) {
            checks.push((
                lumap_sources::resolve(&track.to_string_lossy(), &base),
                true,
            ));
        }
        let media_path = match source_kind {
            Some(SourceKind::Video { path, .. } | SourceKind::Sequence { path, .. }) => Some(path),
            _ => None,
        };
        if let Some(rel) = media_path {
            let resolved = lumap_sources::resolve(rel, &base);
            if let Some(stem) = resolved.file_stem().and_then(|s| s.to_str()) {
                checks.push((resolved.with_file_name(format!("{stem}.track.json")), false));
            }
            if let Some(parent) = resolved.parent() {
                checks.push((parent.join("track.json"), false));
            }
        }

        let mut seen_paths = std::collections::HashSet::new();
        for (path, explicit) in checks {
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            if !path.is_file() {
                if explicit {
                    return Err(format!("missing ambient track file: {}", path.display()));
                }
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read track {}: {e}", path.display()))?;
            let track: Vec<TrackPoint> = serde_json::from_str(&text)
                .map_err(|e| format!("invalid track JSON {}: {e}", path.display()))?;
            let breaks = check_track_travel(&track, w, h);
            if !breaks.is_empty() {
                let first = &breaks[0];
                return Err(format!(
                    "ambient track {} failed travel check ({} break(s)): [{}] {}",
                    path.display(),
                    breaks.len(),
                    first.kind,
                    first.message
                ));
            }
        }
        Ok(())
    }
}

/// One-click curated Ambient Room Presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientPreset {
    /// Warm candlelight backdrop paired with an analog clock and warm lamp glow.
    WarmRoom,
    /// Clean productivity wall with digital clock, Now Playing, and device status.
    DeskFocus,
    /// Low-glare night starfield + orbit clock + soft violet lamp.
    CalmNight,
}

impl AmbientPreset {
    /// Human-readable button label for this preset.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmRoom => "Warm room",
            Self::DeskFocus => "Desk focus",
            Self::CalmNight => "Calm night",
        }
    }
}

/// `v` kept inside `lo..=hi`, or `fallback` when it is not a number.
/// How many times as wide as tall a surface stands on its projector: the mean of its top and
/// bottom over the mean of its sides, in the projector's pixels, clamped to `0.1..=20.0`.
/// `None` for a surface with no size.
pub(crate) fn shape_of(p: &Project, surface: &str) -> Option<f64> {
    let s = p.surface(surface)?;
    let o = p.output(&s.output)?;
    let (w, h) = (f64::from(o.width), f64::from(o.height));
    let span = |a: lumap_core::geom::Vec2, b: lumap_core::geom::Vec2| {
        ((b.x - a.x) * w).hypot((b.y - a.y) * h)
    };
    let (across, down) = match &s.warp {
        lumap_core::warp::WarpKind::Quad(q) => (
            (span(q.corners[0], q.corners[1]) + span(q.corners[3], q.corners[2])) / 2.0,
            (span(q.corners[0], q.corners[3]) + span(q.corners[1], q.corners[2])) / 2.0,
        ),
        lumap_core::warp::WarpKind::Bezier(b) => (
            (span(b.evaluate(0.0, 0.0), b.evaluate(1.0, 0.0))
                + span(b.evaluate(0.0, 1.0), b.evaluate(1.0, 1.0)))
                / 2.0,
            (span(b.evaluate(0.0, 0.0), b.evaluate(0.0, 1.0))
                + span(b.evaluate(1.0, 0.0), b.evaluate(1.0, 1.0)))
                / 2.0,
        ),
    };
    (across > 0.0 && down > 0.0)
        .then(|| across / down)
        .filter(|r| r.is_finite())
        .map(|r| r.clamp(0.1, 20.0))
}

fn clean(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}
