//! Atmospheres: whole ambient scenes in one click, from the Ambient workspace, the command
//! palette, Perform or the LIVE LOCK console.
//!
//! An atmosphere is a look behind everything (a backdrop that clears behind text; a day look
//! and a night look, or the season drifting over it, for the living-room suites), a few
//! widgets (a clock, what is playing, the room's devices, a panel), the room lamp (a shade,
//! how it follows the day and how it moves), a style pack and a built-in soundscape. What each
//! is made of is in [`super::ambient_recipes`]. On a room mapped as one surface the widgets get
//! zones of it that never overlap, placed where the projector is sharp; with more surfaces they
//! go onto the others. It is one undo step, and it works live: a room that is always on is
//! always live.

pub use super::ambient_recipes::{month_of_day, AmbientPreset, Season, When, PIECE_IDS};
use super::ambient_recipes::{Backdrop, Placed, SEASON_LAYER};
use super::Editor;
use lumap_core::ambient::zones::{lay_out, Sharpness, Want};
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{
    BlendMode, Hours, Piece, PieceLayer, Project, Source, SourceKind, OWN_SOURCE,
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

/// Replaces the ambient scene of `p` with `preset`'s, on the surfaces `p` has, for a day in
/// autumn with the sun up from 7 to 19 ([`When::default`]). See [`lay_atmosphere_when`].
#[cfg(test)]
pub fn lay_atmosphere(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
) -> usize {
    lay_atmosphere_when(p, preset, sharp, When::default())
}

/// Replaces the ambient scene of `p` with `preset`'s, on the surfaces `p` has. `sharp` says
/// where each surface (by id) is sharp; `when` gives the season and the hours of daylight. The
/// scene is switched on to come between shows, and the room lamp takes the atmosphere's shade,
/// mode and effect while it shows. Returns how many pieces it made.
pub fn lay_atmosphere_when(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
    when: When,
) -> usize {
    let surfaces: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
    let Some(primary) = surfaces.first().cloned() else {
        return 0;
    };
    let recipe = preset.recipe();
    p.ambient.pieces.clear();
    p.ambient.enabled = true;
    p.ambient.adapt_to_room_light = true;
    p.ambient.level = recipe.level;
    p.ambient.style_pack = Some(recipe.pack);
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

    // The widgets: on the other surfaces in turn, or all on the one there is.
    let others = &surfaces[1..];
    let mut on: HashMap<&str, Vec<Placed>> = HashMap::new();
    for (i, w) in recipe.widgets.iter().enumerate() {
        let target = others.get(i % others.len().max(1)).unwrap_or(&primary);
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
/// piece and a night piece on `when`'s hours, or one piece with the season as a layer over it.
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
    for (i, name) in looks.iter().take(pieces).enumerate() {
        let id = PIECE_IDS[i];
        let hours = match (backdrop, i) {
            (Backdrop::DayNight { .. }, 0) => Some(when.day),
            (Backdrop::DayNight { .. }, _) => Some(Hours {
                from: when.day.until,
                until: when.day.from,
            }),
            _ => None,
        };
        put_own(
            p,
            Piece {
                opacity,
                blend_mode: BlendMode::Normal,
                backdrop: true,
                hours,
                sound: sound.cloned(),
                ..Piece::new(id, surface, &format!("{OWN_SOURCE}{id}"))
            },
            look_kind(name, fallback),
        );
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
    p.surfaces.push(lumap_core::project::Surface {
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
        warp: lumap_core::warp::WarpKind::default(),
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
    });
}

impl Editor {
    /// Where each surface is sharp, from the projectors' scans: flat for a surface whose
    /// projector was never scanned.
    #[must_use]
    pub fn surface_sharpness(&self) -> HashMap<String, Sharpness> {
        let ready = self.scans.ready();
        let bands: Vec<crate::scan::text_bands::TextBand> = ready
            .iter()
            .flat_map(|scan| crate::scan::text_bands::suggest_text_bands(scan, 48, 6))
            .collect();
        self.project
            .surfaces
            .iter()
            .map(|s| {
                let mine: Vec<([f64; 4], f64)> = bands
                    .iter()
                    .filter(|b| b.projector == s.output)
                    .map(|b| (b.rect, b.score))
                    .collect();
                (s.id.clone(), Sharpness::from_bands(&s.warp, &mine))
            })
            .collect()
    }

    /// The season here today and today's hours of daylight: the sun's own when the ambient
    /// schedule follows the sun, else 7 to 19. South of the equator (by the room's location)
    /// the seasons turn the other way.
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
        let day = self
            .today_sun()
            .filter(|s| s.sunrise.is_finite() && s.sunset.is_finite())
            .map(|s| Hours {
                from: s.sunrise.rem_euclid(24.0),
                until: s.sunset.rem_euclid(24.0),
            })
            .filter(|h| (h.until - h.from).rem_euclid(24.0) > 1.0)
            .unwrap_or(When::default().day);
        When {
            season: Season::of_month(month_of_day(local_day), southern),
            day,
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
                lay_atmosphere_when(p, preset, &sharp, when);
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
            self.take_over(&format!("the {} atmosphere was chosen", preset.label()));
        }
        self.status = format!("Atmosphere \"{}\" is on", preset.label());
        true
    }
}

#[cfg(test)]
#[path = "ambient_atmosphere_tests.rs"]
mod tests;
