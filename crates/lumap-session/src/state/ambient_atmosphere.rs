//! Atmospheres: whole ambient scenes in one click, from the Ambient workspace, the command
//! palette, Perform or the LIVE LOCK console.
//!
//! An atmosphere is a look behind everything (a backdrop that clears behind text; a day look
//! and a night look on the sun's hours, or the season drifting over it, for the living-room
//! suites), a few
//! widgets (a clock, what is playing, the room's devices, a panel), the room lamp (a shade,
//! how it follows the day and how it moves), a style pack and a built-in soundscape. What each
//! is made of is in [`super::ambient_recipes`]. On a room mapped as one surface the widgets get
//! zones of it that never overlap, placed where the projector is sharp; with more surfaces they
//! go onto the others. It is one undo step, and it works live: a room that is always on is
//! always live.

use super::ambient_recipes::{day_and_night_spans, Backdrop, Placed, SEASON_LAYER};
pub use super::ambient_recipes::{month_of_day, AmbientPreset, Season, When, PIECE_IDS};
use super::Editor;
use lumap_core::ambient::zones::{lay_out, Sharpness, Want, SOFT};
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{
    BlendMode, Piece, PieceLayer, Project, Source, SourceKind, Surface, OWN_SOURCE,
};
use std::collections::HashMap;

/// A piece showing a source made for it: the source goes in, replacing one of the same id.
fn put_own(p: &mut Project, piece: Piece, kind: SourceKind) {
    p.sources.retain(|s| s.id != piece.source);
    p.sources.push(Source {
        id: piece.source.clone(),
        kind,
    });
    p.ambient.put(piece);
}

/// What a look draws, or a plain `fallback` colour when lumap has no look of that name.
fn look_kind(name: &str, fallback: [f32; 4]) -> SourceKind {
    lumap_core::looks::find(name).map_or(
        SourceKind::Solid { color: fallback },
        lumap_core::looks::Look::source_kind,
    )
}

/// Replaces the ambient scene of `p` with `preset`'s, on the surfaces `p` has, in autumn
/// ([`When::default`]). See [`lay_atmosphere_when`].
#[cfg(test)]
pub fn lay_atmosphere(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
) -> usize {
    lay_atmosphere_when(p, preset, sharp, When::default())
}

/// Replaces the ambient scene of `p` with `preset`'s, on the surfaces `p` has. `sharp` says
/// where each surface (by id) is sharp; `when` gives the season. The scene is switched on to
/// come between shows (its hours following the sun when the atmosphere's do), and the room
/// lamp takes the atmosphere's shade, mode and effect while it shows. Returns how many pieces
/// it made.
pub fn lay_atmosphere_when(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
    when: When,
) -> usize {
    let cards = lumap_core::autoshow::surface_cards(p);
    let parts = lumap_core::autoshow::cast_surfaces(&cards);
    lay_atmosphere_with_parts(p, preset, sharp, when, &parts)
}

/// Like [`lay_atmosphere_when`], assigning backdrop and widgets from scan-informed
/// [`lumap_core::autoshow::SurfacePart`]s so hidden and `KeepDark` surfaces stay unused.
pub fn lay_atmosphere_with_parts(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
    when: When,
    parts: &std::collections::BTreeMap<String, lumap_core::autoshow::SurfacePart>,
) -> usize {
    let cards = lumap_core::autoshow::surface_cards(p);
    let recipe = preset.recipe();
    let plan = lumap_core::ambient::design::assign_atmosphere(&cards, parts, recipe.widgets.len());
    let Some(primary) = plan.backdrop else {
        return 0;
    };
    let surfaces: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
    p.ambient.pieces.clear();
    p.ambient.enabled = true;
    p.ambient.adapt_to_room_light = true;
    p.ambient.level = recipe.level;
    p.ambient.style_pack = Some(recipe.pack);
    if recipe.by_the_sun {
        p.ambient.sun_schedule = lumap_core::sun::SunSchedule::Solar;
    }
    let lamp = &mut p.game.lightbar;
    lamp.ambient_lamp = recipe.lamp_mode;
    lamp.ambient_rgb = recipe.lamp;
    lamp.effect = recipe.effect;
    lamp.breath_rumble = recipe.breath_rumble;

    let mut made = lay_backdrop(
        p,
        &primary,
        recipe.backdrop,
        recipe.fallback,
        recipe.look_opacity,
        recipe.sound.map(|s| PieceSound::new(s.path())).as_ref(),
        when,
    );

    // Deal widgets to the planned surfaces (reading places first, never KeepDark/hidden).
    let mut on: HashMap<&str, Vec<Placed>> = HashMap::new();
    for (w, target) in recipe.widgets.iter().zip(&plan.widgets) {
        on.entry(target.as_str()).or_default().push(*w);
    }
    for surface in &surfaces {
        let Some(widgets) = on.get(surface.as_str()) else {
            continue;
        };
        let aspect = super::ambient_presets::shape_of(p, surface).unwrap_or(16.0 / 9.0);
        // Alone on its own surface a widget has all of it; sharing, each keeps to a zone.
        let shared = widgets.len() > 1 || *surface == primary;
        let zones = if shared {
            let wants: Vec<Want> = widgets
                .iter()
                .map(|(_, h, a, [x, y])| Want::sized(*h, *a, aspect, Vec2::new(*x, *y)))
                .collect();
            lay_out(&wants, &[], &sharp(surface))
        } else {
            vec![None]
        };
        for ((widget, ..), zone) in widgets.iter().zip(zones) {
            if shared && zone.is_none() {
                // No room left for it without covering another: it is left out.
                continue;
            }
            let wide = zone.map_or(aspect, |z| aspect * z.w / z.h.max(1e-9));
            let id = widget.id();
            put_own(
                p,
                Piece {
                    zone,
                    ..Piece::new(id, surface, &format!("{OWN_SOURCE}{id}"))
                },
                widget.kind(wide),
            );
            made += 1;
        }
    }
    made
}

/// The look behind everything on `surface`, with the atmosphere's `sound`: one piece, a day
/// piece and a night piece (on the named parts of the day, so they follow the sun when the
/// scene does), or one piece with the season as a layer over it.
/// Returns how many pieces it made.
#[allow(clippy::too_many_arguments)] // a recipe's backdrop, taken apart where it is laid
fn lay_backdrop(
    p: &mut Project,
    surface: &str,
    backdrop: Backdrop,
    fallback: [f32; 4],
    opacity: f64,
    sound: Option<&PieceSound>,
    when: When,
) -> usize {
    let looks = backdrop.looks(when.season);
    let pieces = backdrop.pieces();
    let (day, night) = day_and_night_spans();
    for (i, name) in looks.iter().take(pieces).enumerate() {
        let id = PIECE_IDS[i];
        let mut piece = Piece {
            opacity,
            blend_mode: BlendMode::Normal,
            backdrop: true,
            sound: sound.cloned(),
            ..Piece::new(id, surface, &format!("{OWN_SOURCE}{id}"))
        };
        match (backdrop, i) {
            (Backdrop::DayNight { .. }, 0) => piece.set_spans(&day),
            (Backdrop::DayNight { .. }, _) => piece.set_spans(&night),
            _ => {}
        }
        put_own(p, piece, look_kind(name, fallback));
    }
    if let (Backdrop::Seasonal(_), Some(season)) = (backdrop, looks.get(1)) {
        let source = format!("{OWN_SOURCE}{}-{SEASON_LAYER}", PIECE_IDS[0]);
        let blend = lumap_core::looks::find(season).map_or(BlendMode::Screen, |l| l.blend);
        p.sources.retain(|s| s.id != source);
        p.sources.push(Source {
            id: source.clone(),
            kind: look_kind(season, [1.0; 4]),
        });
        if let Some(look) = p.ambient.pieces.iter_mut().find(|q| q.id == PIECE_IDS[0]) {
            look.layers = vec![PieceLayer {
                opacity: 0.7,
                blend_mode: blend,
                ..PieceLayer::new(SEASON_LAYER, &source)
            }];
        }
    }
    pieces
}

/// Gives an empty show one projector and one surface showing a grid, so an atmosphere has
/// somewhere to go.
fn ensure_a_surface(p: &mut Project) {
    if p.outputs.is_empty() {
        let id = p.fresh_id("output");
        p.outputs.push(lumap_core::project::Output {
            id,
            width: 1920,
            height: 1080,
            enabled: true,
            blend: lumap_core::blend::EdgeBlend::none(),
            color: lumap_core::project::ColorAdjust::default(),
            placement: None,
            overlay: None,
            scan: None,
            display: None,
        });
    }
    if !p.surfaces.is_empty() {
        return;
    }
    let Some(output) = p.outputs.first().map(|o| o.id.clone()) else {
        return;
    };
    if p.sources.is_empty() {
        let grid = SourceKind::TestPattern {
            pattern: lumap_core::project::TestPattern::Grid,
        };
        let id = p.fresh_id(grid.label());
        p.sources.push(Source { id, kind: grid });
    }
    let Some(source) = p.sources.first().map(|s| s.id.clone()) else {
        return;
    };
    let id = p.fresh_id("surface");
    p.surfaces.push(Surface {
        id,
        output,
        source,
        z: 0,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: BlendMode::Normal,
        crop: lumap_core::project::Crop::default(),
        fit: lumap_core::project::Fit::default(),
        warp: lumap_core::warp::WarpKind::default(),
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
}

impl Editor {
    /// How well each surface reads across, from the light and focus its projector's scan
    /// measured: flat for a surface whose projector was never scanned.
    #[must_use]
    pub fn surface_sharpness(&self) -> HashMap<String, Sharpness> {
        const ACROSS: usize = 8;
        let share = |i: usize| (i as f64 + 0.5) / ACROSS as f64;
        let measured = |s: &Surface| {
            let scan = self.scans.get(&s.output)?;
            let reads = crate::scan::text_bands::readability(&scan)?;
            let cells = (0..ACROSS * ACROSS)
                .map(|i| Vec2::new(share(i % ACROSS), share(i / ACROSS)))
                .map(|uv| reads(s.warp.uv_to_output(uv)).max(SOFT))
                .collect();
            Some(Sharpness::new(ACROSS, ACROSS, cells))
        };
        self.project
            .surfaces
            .iter()
            .map(|s| (s.id.clone(), measured(s).unwrap_or_else(Sharpness::flat)))
            .collect()
    }

    /// The season here today. South of the equator (by the room's location) the seasons turn
    /// the other way.
    #[must_use]
    pub fn atmosphere_when(&self) -> When {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let off = lumap_sources::live_input::localtime::utc_offset();
        let local_day = secs.saturating_add(i64::from(off)).div_euclid(86_400);
        let southern = self
            .project
            .ambient
            .location
            .is_some_and(|l| l.latitude < 0.0);
        When {
            season: Season::of_month(month_of_day(local_day), southern),
        }
    }

    /// Puts up an atmosphere in place of the ambient scene, as one undo step, live or not, as
    /// the person asked: the room is theirs until Resume Auto. See
    /// [`Self::apply_ambient_preset_by`].
    pub fn apply_ambient_preset(&mut self, preset: AmbientPreset) -> bool {
        self.apply_ambient_preset_by(preset, true)
    }

    /// Puts up an atmosphere in place of the ambient scene, as one undo step, live or not.
    /// An empty show gets a projector and a surface first (not live: a live show's surfaces
    /// are not changed). Between shows, or before going live, the scene shows at once; while a
    /// show runs it waits for the room to be quiet. `by_hand` takes the room over from presence
    /// (a person chose it); a rule's atmosphere does not. Returns whether it was put up.
    pub fn apply_ambient_preset_by(&mut self, preset: AmbientPreset, by_hand: bool) -> bool {
        let sharp = self.surface_sharpness();
        let sharp = move |s: &str| sharp.get(s).cloned().unwrap_or_else(Sharpness::flat);
        let parts = self.surface_parts();
        let when = self.atmosphere_when();
        let label = format!("Apply {} atmosphere", preset.label());
        self.commit();
        let ok = if self.project.surfaces.is_empty() {
            if self.show_mode {
                self.status = "Map a surface first: an atmosphere needs somewhere to go.".into();
                return false;
            }
            let done = self.edit_named(label, |p| {
                ensure_a_surface(p);
                lay_atmosphere_when(p, preset, &sharp, when);
            });
            if done {
                self.keep_room_ambient();
            }
            done
        } else {
            self.edit_ambient_named(&label, |p| {
                lay_atmosphere_with_parts(p, preset, &sharp, when, &parts);
            });
            true
        };
        if !ok || self.project.ambient.pieces.is_empty() {
            return false;
        }
        self.exit_game_mode_for_content(preset.label());
        crate::lab::lint::refresh_all_ambient(self);
        if self.wall_can_be_borrowed() {
            self.ambient_show(true);
        }
        self.invalidate_frame_scenes();
        if by_hand {
            self.take_over_scene(&format!("the {} atmosphere was chosen", preset.label()));
        }
        self.status = format!("Atmosphere \"{}\" is on", preset.label());
        true
    }
}

/// When a manual override ends by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TakeoverEnd {
    /// Until the next part of the day where the scene changes (or at least 30 min away).
    #[default]
    UntilNextPart,
    /// For two hours from the hand change.
    ForTwoHours,
    /// Kept until Resume Auto (or until the room is empty when camera presence is active).
    UntilISay,
}

/// What was changed by hand when the manual override started.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TakeoverKind {
    /// Only Ambient brightness was changed; the room clock and day-part pieces keep moving.
    Brightness {
        /// Brightness before the hand change, restored when the override ends.
        previous_level: f64,
    },
    /// The scene (On Now, an atmosphere, or pieces) was set by hand; those pieces are pinned
    /// while the room clock keeps moving.
    Scene {
        /// Piece ids active at the moment of the hand change.
        #[serde(default)]
        pinned_pieces: Vec<String>,
        /// Hour used to render those pinned pieces on the wall.
        #[serde(default)]
        pinned_hour: Option<f64>,
        /// True when the room switch was set to On Now.
        #[serde(default)]
        on_now: bool,
    },
    /// The room switch was set to Off by hand.
    Off,
}

/// Plain-English summary and choices shown in the Ambient UI while an override holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeoverView {
    /// Active end choice.
    pub end: TakeoverEnd,
    /// Target day-part label for the first choice (e.g. `"Evening"`).
    pub until_part: String,
    /// Calm headline, e.g. `"Yours until Evening"`, `"Yours for 2 hours"`, or `"Yours until I say"`.
    pub yours: String,
    /// Secondary explanation of what is held and any empty-room early end.
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct PersistedTakeover {
    why: String,
    kind: TakeoverKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    previous_level: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    override_level: Option<f64>,
    end: TakeoverEnd,
    until_part: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until_unix_secs: Option<f64>,
    started_unix_secs: f64,
}

impl Default for PersistedTakeover {
    fn default() -> Self {
        Self {
            why: String::new(),
            kind: TakeoverKind::Off,
            previous_level: None,
            override_level: None,
            end: TakeoverEnd::UntilNextPart,
            until_part: String::new(),
            until_unix_secs: None,
            started_unix_secs: 0.0,
        }
    }
}

const TWO_HOURS_SECS: f64 = 7200.0;
const MIN_PART_HOLD_HOURS: f64 = 0.5;

impl Editor {
    /// UTC seconds since Unix epoch on the room's clock (`fixed_clock_secs` when pinned in tests).
    #[must_use]
    pub(super) fn wall_utc_secs(&self) -> f64 {
        if let Some(secs) = self.fixed_clock_secs {
            let midnight = lumap_sources::timepiece::FIXED_DATE_UNIX.div_euclid(86_400) * 86_400;
            return midnight as f64 + secs;
        }
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0.0, |d| d.as_secs_f64())
    }

    fn override_file_path(&self) -> Option<std::path::PathBuf> {
        self.room_file
            .as_ref()
            .map(|p| p.with_file_name("ambient-override.toml"))
    }

    /// Picks the next day-part boundary (where the scene changes when it follows the clock,
    /// or the next part of the day otherwise); if under 30 min away, holds to the one after.
    fn next_override_part(&self, hour: f64) -> (String, f64) {
        let sun = self.today_sun();
        let parts = self.project.ambient.effective_day_parts(sun);
        let h = if hour.is_finite() {
            hour.rem_euclid(24.0)
        } else {
            0.0
        };
        let mut upcoming: Vec<(usize, f64)> = parts
            .iter()
            .enumerate()
            .map(|(i, part)| {
                let mut delta = (part.hours.from - h).rem_euclid(24.0);
                if delta < 1e-6 {
                    delta = 24.0;
                }
                (i, delta)
            })
            .collect();
        upcoming.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut chosen = upcoming[0];
        if self.project.ambient.follows_the_clock() {
            let ids_at = |at_h: f64| -> Vec<&str> {
                self.project
                    .ambient_pieces_at_with_sun(Some(at_h), sun)
                    .into_iter()
                    .map(|(p, _)| p.id.as_str())
                    .collect()
            };
            if let Some(&changed) = upcoming.iter().find(|&&(i, _)| {
                let b = parts[i].hours.from;
                ids_at((b - 0.01).rem_euclid(24.0)) != ids_at((b + 0.01).rem_euclid(24.0))
            }) {
                chosen = changed;
            }
        }
        let (mut idx, mut delta) = chosen;
        if delta < MIN_PART_HOLD_HOURS {
            for _ in 0..parts.len() {
                idx = (idx + 1) % parts.len();
                delta = (parts[idx].hours.from - h).rem_euclid(24.0);
                if delta < 1e-6 {
                    delta = 24.0;
                }
                if delta >= MIN_PART_HOLD_HOURS {
                    break;
                }
            }
        }
        (parts[idx].label.to_string(), delta)
    }

    fn takeover_expired(&self, t: &super::ambient_presence::Takeover, now: f64) -> bool {
        let effective_wall = |started: f64| {
            let wall = self.wall_utc_secs();
            if self.fixed_clock_secs.is_some() && wall + 1.0 < started {
                wall + 86_400.0
            } else {
                wall
            }
        };
        match t.end {
            TakeoverEnd::UntilISay => false,
            TakeoverEnd::UntilNextPart => t
                .until_unix_secs
                .is_some_and(|until| effective_wall(t.started_unix_secs) >= until),
            TakeoverEnd::ForTwoHours => {
                let by_app = now >= t.since && (now - t.since) >= TWO_HOURS_SECS;
                let by_wall = t
                    .until_unix_secs
                    .is_some_and(|until| effective_wall(t.started_unix_secs) >= until);
                by_app || by_wall
            }
        }
    }

    /// Seconds to wait after the last override fader update before queueing `ambient-override.toml`.
    const TAKEOVER_SETTLE_SECS: f64 = 1.0;

    /// Schedules a debounced override save so moving a fader writes once after settling.
    pub(super) fn schedule_takeover_save(&mut self, now: f64) {
        self.presence.takeover_save_due = Some(now + Self::TAKEOVER_SETTLE_SECS);
    }

    /// Immediately queues any pending debounced override save (called on close/flush).
    pub(super) fn flush_takeover_save(&mut self) {
        if self.presence.takeover_save_due.is_some() {
            self.queue_takeover_save();
        }
    }

    /// Queues writing or removing `ambient-override.toml` on the background writer thread.
    pub(super) fn queue_takeover_save(&mut self) {
        self.presence.takeover_save_due = None;
        let Some(path) = self.override_file_path() else {
            return;
        };
        let contents = match &self.presence.takeover {
            None => None,
            Some(t) => {
                let override_level = match &t.kind {
                    TakeoverKind::Brightness { .. } => Some(self.project.ambient.level),
                    _ if t.previous_level.is_some() => Some(self.project.ambient.level),
                    _ => None,
                };
                let persisted = PersistedTakeover {
                    why: t.why.clone(),
                    kind: t.kind.clone(),
                    previous_level: t.previous_level,
                    override_level,
                    end: t.end,
                    until_part: t.until_part.clone(),
                    until_unix_secs: t.until_unix_secs,
                    started_unix_secs: t.started_unix_secs,
                };
                match toml::to_string_pretty(&persisted) {
                    Ok(raw) => Some(raw),
                    Err(e) => {
                        if !self.presence.takeover_save_warned {
                            self.presence.takeover_save_warned = true;
                            log::warn!("ambient override encode: {e}");
                        }
                        return;
                    }
                }
            }
        };
        self.disk_writer
            .enqueue(crate::disk_writer::WriteJob::Override(
                crate::disk_writer::OverrideJob { path, contents },
            ));
    }

    /// Loads any persisted manual override from `ambient-override.toml` beside the room file.
    pub fn hydrate_takeover(&mut self) {
        if self.presence.hydrated {
            return;
        }
        self.presence.hydrated = true;
        let Some(path) = self.override_file_path() else {
            return;
        };
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(saved) = toml::from_str::<PersistedTakeover>(&raw) else {
            return;
        };
        let now = self.sources.time();
        let restored = super::ambient_presence::Takeover {
            since: now,
            why: saved.why,
            kind: saved.kind,
            previous_level: saved.previous_level,
            end: saved.end,
            until_part: saved.until_part,
            until_unix_secs: saved.until_unix_secs,
            started_unix_secs: saved.started_unix_secs,
        };
        if self.takeover_expired(&restored, now) {
            self.finish_restored_expired(&restored);
            return;
        }
        match &restored.kind {
            TakeoverKind::Brightness { .. } => {
                if let Some(lvl) = saved.override_level {
                    self.project.ambient.level = lvl.clamp(0.0, 1.0);
                }
            }
            TakeoverKind::Scene { on_now, .. } => {
                if let Some(lvl) = saved.override_level {
                    self.project.ambient.level = lvl.clamp(0.0, 1.0);
                }
                if *on_now && self.wall_can_be_borrowed() && !self.ambient.asked_for() {
                    self.ambient_show(true);
                }
            }
            TakeoverKind::Off => {
                self.project.ambient.enabled = false;
                if self.ambient.asked_for() || self.ambient.showing() {
                    self.ambient_show(false);
                }
            }
        }
        self.presence.takeover = Some(restored);
        self.send_override_feedback(true);
        self.invalidate_frame_scenes();
    }

    fn finish_restored_expired(&mut self, restored: &super::ambient_presence::Takeover) {
        let prev_lvl = match &restored.kind {
            TakeoverKind::Brightness { previous_level } => Some(*previous_level),
            _ => restored.previous_level,
        };
        if let Some(lvl) = prev_lvl {
            self.project.ambient.level = lvl.clamp(0.0, 1.0);
            self.presence.last_level = Some(self.project.ambient.level);
        }
        match restored.kind {
            TakeoverKind::Off => {
                self.project.ambient.enabled = true;
                if self.ambient.asked_for() {
                    self.ambient_show(false);
                }
            }
            TakeoverKind::Scene { on_now: true, .. } if self.ambient.asked_for() => {
                self.ambient_show(false);
            }
            _ => {}
        }
        self.queue_takeover_save();
        self.keep_room_ambient();
        if self.show_mode {
            self.keep_ambient_live();
        }
        self.invalidate_frame_scenes();
    }

    pub(super) fn tick_takeover(&mut self, now: f64) {
        self.hydrate_takeover();
        if self
            .presence
            .takeover_save_due
            .is_some_and(|due| now >= due)
        {
            self.queue_takeover_save();
        }
        if self.presence.takeover.is_none() {
            self.presence.last_level = Some(self.project.ambient.level);
            return;
        }
        let expired = self
            .presence
            .takeover
            .as_ref()
            .is_some_and(|t| self.takeover_expired(t, now));
        if expired {
            self.resume_auto();
            self.status = "Manual override ended: automation resumed.".into();
        }
    }

    fn snapshot_scene_kind(&self) -> TakeoverKind {
        let sun = self.today_sun();
        let hour = self.scene_hour();
        let pinned_pieces = self
            .project
            .ambient_pieces_at_with_sun(hour, sun)
            .into_iter()
            .map(|(p, _)| p.id.clone())
            .collect();
        TakeoverKind::Scene {
            pinned_pieces,
            pinned_hour: self
                .project
                .ambient
                .follows_the_clock()
                .then_some(hour)
                .flatten(),
            on_now: self.ambient.asked_for(),
        }
    }

    pub(super) fn take_over_from_why(&mut self, why: &str) -> bool {
        if why.starts_with("Off ") || !self.project.ambient.enabled {
            return self.apply_takeover(why, TakeoverKind::Off);
        }
        if why == "changed from a controller" {
            if let Some(prev) = self.presence.last_level {
                if (self.project.ambient.level - prev).abs() > 1e-9 {
                    return self.take_over_brightness(why, prev);
                }
            }
        }
        self.take_over_scene(why)
    }

    pub(super) fn take_over_brightness(&mut self, why: &str, previous_level: f64) -> bool {
        self.apply_takeover(why, TakeoverKind::Brightness { previous_level })
    }

    pub(super) fn take_over_scene(&mut self, why: &str) -> bool {
        let kind = self.snapshot_scene_kind();
        self.apply_takeover(why, kind)
    }

    fn apply_takeover(&mut self, why: &str, kind: TakeoverKind) -> bool {
        self.hydrate_takeover();
        if self.rule_is_acting() || !self.automation_watches_ambient() {
            return false;
        }
        let now = self.sources.time();
        let wall = self.wall_utc_secs();
        let (part, delta_h) = self.next_override_part(self.local_hour());
        let fresh = self.presence.takeover.is_none();
        if let Some(t) = &mut self.presence.takeover {
            t.since = now;
            t.why = why.to_string();
            match (&t.kind, kind) {
                (TakeoverKind::Brightness { previous_level }, TakeoverKind::Brightness { .. }) => {
                    t.kind = TakeoverKind::Brightness {
                        previous_level: *previous_level,
                    };
                }
                (TakeoverKind::Brightness { previous_level }, next) => {
                    t.previous_level.get_or_insert(*previous_level);
                    t.kind = next;
                }
                (_, TakeoverKind::Brightness { previous_level }) => {
                    t.previous_level.get_or_insert(previous_level);
                }
                (_, next) => {
                    t.kind = next;
                }
            }
        } else {
            self.presence.takeover = Some(super::ambient_presence::Takeover {
                since: now,
                why: why.to_string(),
                kind,
                previous_level: None,
                end: TakeoverEnd::UntilNextPart,
                until_part: part,
                until_unix_secs: Some(wall + delta_h * 3600.0),
                started_unix_secs: wall,
            });
        }
        if fresh {
            self.queue_takeover_save();
            self.send_override_feedback(true);
            self.invalidate_frame_scenes();
        } else {
            self.schedule_takeover_save(now);
        }
        true
    }

    /// Changes when the active manual override ends by itself. Returns whether an override holds.
    pub fn set_takeover_end(&mut self, end: TakeoverEnd) -> bool {
        self.hydrate_takeover();
        let now = self.sources.time();
        let wall = self.wall_utc_secs();
        let (part, delta_h) = self.next_override_part(self.local_hour());
        let Some(t) = &mut self.presence.takeover else {
            return false;
        };
        t.end = end;
        t.until_part = part;
        t.started_unix_secs = wall;
        t.until_unix_secs = match end {
            TakeoverEnd::UntilNextPart => Some(wall + delta_h * 3600.0),
            TakeoverEnd::ForTwoHours => {
                t.since = now;
                Some(wall + TWO_HOURS_SECS)
            }
            TakeoverEnd::UntilISay => None,
        };
        self.queue_takeover_save();
        true
    }

    /// Plain-English status and end choices for the active manual override, if any.
    #[must_use]
    pub fn takeover_view(&self) -> Option<TakeoverView> {
        let t = self.presence.takeover.as_ref()?;
        let part = if t.until_part.is_empty() {
            self.next_override_part(self.local_hour()).0
        } else {
            t.until_part.clone()
        };
        let yours = match t.end {
            TakeoverEnd::UntilNextPart => format!("Yours until {part}"),
            TakeoverEnd::ForTwoHours => "Yours for 2 hours".to_string(),
            TakeoverEnd::UntilISay => "Yours until I say".to_string(),
        };
        let what = match &t.kind {
            TakeoverKind::Brightness { .. } => {
                "brightness only -- the rest of the day keeps moving".to_string()
            }
            TakeoverKind::Scene { .. } => {
                format!("{} -- pieces pinned, clock keeps running", t.why)
            }
            TakeoverKind::Off => format!("{} -- clock keeps running", t.why),
        };
        let expiry = self.project.ambient.presence.override_expiry_secs;
        let ends = if self.presence.seeing && expiry > 0.0 {
            format!(
                " It ends by itself after {:.0} min with nobody in the room.",
                (expiry / 60.0).ceil()
            )
        } else {
            String::new()
        };
        Some(TakeoverView {
            end: t.end,
            until_part: part,
            yours,
            detail: format!("{what}.{ends}"),
        })
    }
}

#[cfg(test)]
#[path = "ambient_atmosphere_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod takeover_tests {
    use super::*;
    use crate::state::ambient::{Content, Put};
    use lumap_core::project::{day_part, demo_project};

    fn timed_room(hour: f64, parts: &[(&str, &str)]) -> Editor {
        let mut e = Editor::new(demo_project(), None);
        let surf = e.project.surfaces[0].id.clone();
        let src = e.project.sources[0].id.clone();
        for (id, part_name) in parts {
            e.ambient_put(Put {
                id: (*id).into(),
                hours: Some(Some(day_part(part_name).unwrap().hours)),
                ..Put {
                    id: String::new(),
                    surface: surf.clone(),
                    content: Content::Source(src.clone()),
                    opacity: None,
                    blend: None,
                    hours: None,
                    sound: None,
                }
            })
            .unwrap();
        }
        e.ambient_settings(|a| a.enabled = true);
        e.fixed_clock_secs = Some(hour * 3600.0);
        e.enter_show_mode();
        e
    }

    #[test]
    fn brightness_at_noon_gives_evening_scene_at_eight_with_no_camera() {
        // Day piece (until Dusk) + Evening piece (20:00..23:00), no camera presence.
        let mut e = timed_room(12.0, &[("evening", "evening")]);
        assert!(!e.project.ambient.presence.enabled);
        e.tick_show(0.0);
        assert!(e.current_ambient_pieces().is_empty());

        assert!(e.ambient_settings(|a| a.level = 0.4));
        let view = e.takeover_view().unwrap();
        assert_eq!(view.yours, "Yours until Evening");
        assert_eq!(view.until_part, "Evening");
        assert_eq!(view.end, TakeoverEnd::UntilNextPart);

        // At 20:00, the override ends by itself, brightness returns, and Evening shows.
        e.fixed_clock_secs = Some(20.0 * 3600.0);
        e.tick_show(1.0);
        assert!(e.presence.takeover.is_none());
        assert_eq!(e.project.ambient.level, 1.0);
        assert_eq!(e.ambient_time, Some(20.0));
        let active: Vec<&str> = e
            .current_ambient_pieces()
            .into_iter()
            .map(|(p, _)| p.id.as_str())
            .collect();
        assert_eq!(active, ["evening"]);
    }

    #[test]
    fn bare_brightness_touch_pauses_no_day_parts_even_until_i_say() {
        let mut e = timed_room(12.0, &[("midday", "midday"), ("evening", "evening")]);
        e.tick_show(0.0);
        assert!(e.ambient_settings(|a| a.level = 0.5));
        assert!(e.set_takeover_end(TakeoverEnd::UntilISay));
        assert_eq!(e.takeover_view().unwrap().yours, "Yours until I say");

        e.fixed_clock_secs = Some(20.5 * 3600.0);
        e.tick_show(1.0);
        // Override is still Yours until I say, yet clock and pieces moved to Evening.
        assert!(e.presence.takeover.is_some());
        assert_eq!(e.project.ambient.level, 0.5);
        assert_eq!(e.ambient_time, Some(20.5));
        let active: Vec<&str> = e
            .current_ambient_pieces()
            .into_iter()
            .map(|(p, _)| p.id.as_str())
            .collect();
        assert_eq!(active, ["evening"]);
    }

    #[test]
    fn under_30_min_boundary_holds_to_the_part_after() {
        // At 19:40, Evening (20:00) is 20 min away (< 30 min), so it holds until Night (23:00).
        let mut e = timed_room(19.0 + 40.0 / 60.0, &[("evening", "evening")]);
        e.tick_show(0.0);
        assert!(e.ambient_settings(|a| a.level = 0.3));
        assert_eq!(e.takeover_view().unwrap().yours, "Yours until Night");

        // At 20:00 the override still holds; at 23:00 it ends.
        e.fixed_clock_secs = Some(20.0 * 3600.0);
        e.tick_show(1.0);
        assert!(e.presence.takeover.is_some());
        e.fixed_clock_secs = Some(23.0 * 3600.0);
        e.tick_show(2.0);
        assert!(e.presence.takeover.is_none());
        assert_eq!(e.project.ambient.level, 1.0);
    }

    #[test]
    fn scene_override_pins_pieces_without_freezing_room_clock() {
        let mut e = timed_room(12.0, &[("midday", "midday"), ("evening", "evening")]);
        e.tick_show(0.0);
        assert!(e.set_room_mode(crate::state::ambient_studio::RoomMode::OnNow));
        assert!(e.set_takeover_end(TakeoverEnd::ForTwoHours));
        assert_eq!(e.takeover_view().unwrap().yours, "Yours for 2 hours");

        // 1.5 hours later (13:30, Afternoon): clock moved to 13.5, midday stays pinned.
        e.fixed_clock_secs = Some(13.5 * 3600.0);
        e.tick_show(1.0);
        assert_eq!(e.ambient_time, Some(13.5));
        assert_eq!(e.current_ambient_pieces()[0].0.id, "midday");

        // After 2 hours (14:05): override ends and Auto resumes.
        e.fixed_clock_secs = Some((14.0 + 5.0 / 60.0) * 3600.0);
        e.tick_show(2.0);
        assert!(e.presence.takeover.is_none());
        assert!(e.current_ambient_pieces().is_empty());
    }
}
