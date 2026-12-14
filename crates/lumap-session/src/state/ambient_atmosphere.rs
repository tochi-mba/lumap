//! Atmospheres: whole ambient scenes in one click, from the Ambient workspace, the command
//! palette, Perform or the LIVE LOCK console.
//!
//! An atmosphere is a look behind everything (a backdrop that clears behind text), a few
//! widgets (a clock, what is playing, the room's devices), a room lamp shade, a style pack and
//! a built-in soundscape. On a room mapped as one surface the widgets get zones of it that never
//! overlap, placed where the projector is sharp; with more surfaces they go onto the others.
//! It is one undo step, and it works live: a room that is always on is always live.

use super::Editor;
use lumap_core::ambient::zones::{lay_out, Sharpness, Want};
use lumap_core::game::AmbientLampMode;
use lumap_core::geom::Vec2;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{
    BlendMode, ClockFace, DeviceStatus, NowPlaying, Piece, Project, Source, SourceKind, OWN_SOURCE,
};
use lumap_core::style_pack::StylePack;
use lumap_sources::soundscape::Soundscape;
use std::collections::HashMap;

/// A whole ambient scene in one click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientPreset {
    /// Candlelight behind a clock with hands and what is playing; a warm lamp and a fire.
    WarmRoom,
    /// A quiet aurora behind a clock with digits, what is playing and the devices; a focus hum.
    DeskFocus,
    /// Stars behind an orbit clock; a soft violet lamp and a night garden.
    CalmNight,
    /// Rain on the glass behind a clock with digits and the devices; rain on the window.
    RainyDay,
}

/// A widget an atmosphere puts up.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Widget {
    Clock(ClockFace),
    Music,
    Status,
}

/// One widget, how tall it is on its surface (0 to 1), how wide for its height, and where its
/// middle would like to be on the surface.
type Placed = (Widget, f64, f64, [f64; 2]);

/// What an atmosphere is made of.
struct Recipe {
    look: &'static str,
    /// The colour drawn when the look is not there.
    fallback: [f32; 4],
    look_opacity: f64,
    widgets: &'static [Placed],
    level: f64,
    lamp: [u8; 3],
    pack: StylePack,
    sound: Soundscape,
}

/// The ids an atmosphere's pieces have, look first.
pub const PIECE_IDS: [&str; 4] = ["atmo-look", "atmo-clock", "atmo-music", "atmo-status"];

impl AmbientPreset {
    /// Every atmosphere, in card order.
    pub const ALL: [Self; 4] = [
        Self::WarmRoom,
        Self::DeskFocus,
        Self::CalmNight,
        Self::RainyDay,
    ];

    /// Its name on its card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmRoom => "Warm room",
            Self::DeskFocus => "Desk focus",
            Self::CalmNight => "Calm night",
            Self::RainyDay => "Rainy day",
        }
    }

    /// What it brings, in a line.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::WarmRoom => "Candlelight, a clock with hands, what is playing, a fire.",
            Self::DeskFocus => "A quiet aurora, a clock with digits, music, devices, a hum.",
            Self::CalmNight => "Stars, an orbit clock, a violet lamp, a night garden.",
            Self::RainyDay => "Rain on the glass, a clock with digits, devices, the rain.",
        }
    }

    fn recipe(self) -> Recipe {
        match self {
            Self::WarmRoom => Recipe {
                look: "Candlelight",
                fallback: [1.0, 0.65, 0.25, 1.0],
                look_opacity: 0.9,
                widgets: &[
                    (Widget::Clock(ClockFace::Analog), 0.38, 1.0, [0.78, 0.32]),
                    (Widget::Music, 0.16, 3.2, [0.5, 0.84]),
                ],
                level: 0.85,
                lamp: [255, 150, 70],
                pack: StylePack::Organic,
                sound: Soundscape::Hearth,
            },
            Self::DeskFocus => Recipe {
                look: "Northern lights",
                fallback: [0.1, 0.25, 0.3, 1.0],
                look_opacity: 0.4,
                widgets: &[
                    (Widget::Clock(ClockFace::Digital), 0.3, 2.4, [0.5, 0.3]),
                    (Widget::Music, 0.14, 3.2, [0.5, 0.68]),
                    (Widget::Status, 0.1, 3.5, [0.5, 0.9]),
                ],
                level: 0.9,
                lamp: [235, 240, 255],
                pack: StylePack::Minimal,
                sound: Soundscape::Focus,
            },
            Self::CalmNight => Recipe {
                look: "Starfield",
                fallback: [0.08, 0.06, 0.18, 1.0],
                look_opacity: 0.8,
                widgets: &[(Widget::Clock(ClockFace::Orbit), 0.34, 1.0, [0.78, 0.3])],
                level: 0.55,
                lamp: [168, 85, 247],
                pack: StylePack::Gallery,
                sound: Soundscape::Night,
            },
            Self::RainyDay => Recipe {
                look: "Rain on glass",
                fallback: [0.2, 0.3, 0.45, 1.0],
                look_opacity: 0.85,
                widgets: &[
                    (Widget::Clock(ClockFace::Digital), 0.24, 2.4, [0.24, 0.2]),
                    (Widget::Status, 0.1, 3.5, [0.5, 0.88]),
                ],
                level: 0.7,
                lamp: [120, 160, 220],
                pack: StylePack::RetroLcd,
                sound: Soundscape::Rain,
            },
        }
    }

    /// The soundscape it brings.
    #[must_use]
    pub fn soundscape(self) -> Soundscape {
        self.recipe().sound
    }

    /// The style pack it gives the scene.
    #[must_use]
    pub fn style_pack(self) -> StylePack {
        self.recipe().pack
    }

    /// The shade the room lamp holds while it shows.
    #[must_use]
    pub fn lamp(self) -> [u8; 3] {
        self.recipe().lamp
    }
}

impl Widget {
    fn id(self) -> &'static str {
        match self {
            Self::Clock(_) => PIECE_IDS[1],
            Self::Music => PIECE_IDS[2],
            Self::Status => PIECE_IDS[3],
        }
    }

    /// What it shows, for a place `wide` times as wide as tall.
    fn kind(self, wide: f64) -> SourceKind {
        match self {
            Self::Clock(face) => SourceKind::Clock {
                face,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: face == ClockFace::Digital,
            },
            Self::Music => SourceKind::NowPlaying(NowPlaying {
                wide: wide as f32,
                ..NowPlaying::default()
            }),
            Self::Status => SourceKind::DeviceStatus(DeviceStatus {
                wide: wide as f32,
                ..DeviceStatus::default()
            }),
        }
    }
}

/// A piece showing a source made for it: the source goes in, replacing one of the same id.
fn put_own(p: &mut Project, piece: Piece, kind: SourceKind) {
    p.sources.retain(|s| s.id != piece.source);
    p.sources.push(Source {
        id: piece.source.clone(),
        kind,
    });
    p.ambient.put(piece);
}

/// Replaces the ambient scene of `p` with `preset`'s, on the surfaces `p` has. `sharp` says
/// where each surface (by id) is sharp. The scene is switched on to come between shows, and the
/// room lamp holds the atmosphere's shade while it shows. Returns how many pieces it made.
pub fn lay_atmosphere(
    p: &mut Project,
    preset: AmbientPreset,
    sharp: &dyn Fn(&str) -> Sharpness,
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
    p.game.lightbar.ambient_lamp = AmbientLampMode::Fixed;
    p.game.lightbar.ambient_rgb = recipe.lamp;

    // The look, behind everything on the first surface, with the atmosphere's sound.
    let look = lumap_core::looks::find(recipe.look).map_or(
        SourceKind::Solid {
            color: recipe.fallback,
        },
        lumap_core::looks::Look::source_kind,
    );
    let look_id = PIECE_IDS[0];
    put_own(
        p,
        Piece {
            opacity: recipe.look_opacity,
            blend_mode: BlendMode::Normal,
            backdrop: true,
            sound: Some(PieceSound::new(recipe.sound.path())),
            ..Piece::new(look_id, &primary, &format!("{OWN_SOURCE}{look_id}"))
        },
        look,
    );

    // The widgets: on the other surfaces in turn, or all on the one there is.
    let others = &surfaces[1..];
    let mut on: HashMap<&str, Vec<Placed>> = HashMap::new();
    for (i, w) in recipe.widgets.iter().enumerate() {
        let target = others.get(i % others.len().max(1)).unwrap_or(&primary);
        on.entry(target.as_str()).or_default().push(*w);
    }
    let mut made = 1;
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

    /// Puts up an atmosphere in place of the ambient scene, as one undo step, live or not.
    /// An empty show gets a projector and a surface first (not live: a live show's surfaces
    /// are not changed). Between shows, or before going live, the scene shows at once; while a
    /// show runs it waits for the room to be quiet. Returns whether it was put up.
    pub fn apply_ambient_preset(&mut self, preset: AmbientPreset) -> bool {
        let sharp = self.surface_sharpness();
        let sharp = move |s: &str| sharp.get(s).cloned().unwrap_or_else(Sharpness::flat);
        let label = format!("Apply {} atmosphere", preset.label());
        self.commit();
        let ok = if self.project.surfaces.is_empty() {
            if self.show_mode {
                self.status = "Map a surface first: an atmosphere needs somewhere to go.".into();
                return false;
            }
            let done = self.edit_named(label, |p| {
                ensure_a_surface(p);
                lay_atmosphere(p, preset, &sharp);
            });
            if done {
                self.keep_room_ambient();
            }
            done
        } else {
            self.edit_ambient_named(&label, |p| {
                lay_atmosphere(p, preset, &sharp);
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
        self.take_over(&format!("the {} atmosphere was chosen", preset.label()));
        self.status = format!("Atmosphere \"{}\" is on", preset.label());
        true
    }
}

#[cfg(test)]
#[path = "ambient_atmosphere_tests.rs"]
mod tests;
