//! The Library's lights: their tiles, putting one on a surface, and the card with a light's
//! brightness, warmth and softness.

#![allow(clippy::unnecessary_wraps)]
use super::super::super::{Editor, Selection};
use super::super::finish_drag;
use super::super::param_menu::{moved, param_menu};
use super::content::{LibraryState, Tile, PREVIEW_EVERY};
use super::content_drop::TAG_ONE_SURFACE;
use super::library_menu::LibraryMenu;
use eframe::egui::{self, RichText};
use lumap_core::lamps::{
    light_in_use, light_of, LightSettings, LightShape, MAX_WARMTH_K, MIN_WARMTH_K,
};
use lumap_core::looks::LOOKS;
use lumap_core::params::ParamValue;
use lumap_core::project::{Project, Source, SourceKind};
use lumap_session::room_lights::MatchState;
use lumap_sources::light_shapes::{LightRoom, ShapedLight};

/// The switch that gives the controllers to a light.
pub const MATCH_LIGHT: &str = "Controllers match this light";
/// Gives them back to it after something else took them.
pub const MATCH_AGAIN: &str = "Match this light again";
/// The look that is listed with the lights too: light through a window that is not there.
const WINDOW_LIGHT: &str = "Window light";
/// The size of a tile's picture: enough for the tile on a sharp screen.
const PREVIEW_SIDE: u32 = 120;
/// Surfaces whose shapes differ by less than this share one light.
const SAME_SHAPE: f64 = 0.08;

/// The light on surface `sid`, when it is one the Library makes.
pub(super) fn shape_on(project: &Project, source_id: &str) -> Option<LightShape> {
    light_of(project, source_id)
        .map(|l| l.shape)
        .filter(|s| *s != LightShape::Flat)
}

/// The Library's lights that match what was typed.
pub(super) fn matching(query: &str) -> Vec<LightShape> {
    LightShape::OFFERED
        .into_iter()
        .filter(|s| {
            let words = format!("light lamp glow warm white solid {}", s.blurb());
            super::content::matches_query(query, s.label(), &words)
        })
        .collect()
}

/// *Window light*, listed with the lights when only they are shown (with everything shown it is
/// among the looks already).
pub(super) fn window_light(query: &str) -> Option<usize> {
    let i = LOOKS.iter().position(|l| l.name == WINDOW_LIGHT)?;
    super::content::matches_query(query, LOOKS[i].name, "light sun window").then_some(i)
}

/// The tiles, each with its picture drawn by the code that lights the wall.
pub(super) fn tiles(
    ui: &mut egui::Ui,
    editor: &Editor,
    library: &mut LibraryState,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    shapes: &[LightShape],
) {
    let now = ui.input(|i| i.time);
    for shape in shapes {
        super::content::add_tagged_tile(
            ui,
            editor,
            menu,
            clicked,
            Tile::Light(*shape),
            shape.label(),
            shape.blurb(),
            TAG_ONE_SURFACE,
            |ctx| {
                preview(ctx, library, *shape, now).map(|t| {
                    let [w, h] = t.size();
                    (t.id(), (w as u32, h as u32))
                })
            },
        );
    }
}

/// A tile's light and its picture.
pub(super) struct Preview {
    light: ShapedLight,
    at: f64,
    texture: egui::TextureHandle,
}

fn preview(
    ctx: &egui::Context,
    library: &mut LibraryState,
    shape: LightShape,
    now: f64,
) -> Option<egui::TextureHandle> {
    let image = |light: &mut ShapedLight| {
        let frame = light.frame(now);
        egui::ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.rgba,
        )
    };
    if let Some(kept) = library.lights.get_mut(&shape) {
        if !library.paused && now - kept.at >= PREVIEW_EVERY {
            if shape != LightShape::PictureLight {
                kept.texture
                    .set(image(&mut kept.light), egui::TextureOptions::LINEAR);
            }
            kept.at = now;
        }
        return Some(kept.texture.clone());
    }
    let mut light = ShapedLight::with_side(LightSettings::new(shape), [1.0; 4], PREVIEW_SIDE);
    light.set_aspect(Some(16.0 / 9.0));
    light.set_room(LightRoom {
        night_warmth: Some(0.0),
        calm: library.paused,
    });
    let texture = ctx.load_texture(
        format!("light-preview-{}", shape.slug()),
        image(&mut light),
        egui::TextureOptions::LINEAR,
    );
    library.lights.insert(
        shape,
        Preview {
            light,
            at: now,
            texture: texture.clone(),
        },
    );
    Some(texture)
}

/// Puts a light of `shape` on `surfaces` as one undo step. Every surface of another shape gets a
/// light of its own, drawn for it. A surface that has such a light keeps it as it is set, and a
/// light nothing shows is used again, with its settings, before a new one is made.
pub(super) fn put(editor: &mut Editor, shape: LightShape, surfaces: &[String], label: String) {
    let mut added = false;
    let done = editor.edit_named(label.clone(), |p| {
        let mut made: Vec<(f64, String)> = Vec::new();
        for sid in surfaces {
            let Some(surface) = p.surface(sid) else {
                continue;
            };
            if shape_on(p, &surface.source) == Some(shape) {
                continue;
            }
            let aspect = lumap_sources::surface_aspect(p, surface).unwrap_or(1.0);
            let alike = made
                .iter()
                .find(|(other, _)| (other / aspect).ln().abs() < SAME_SHAPE)
                .map(|(_, id)| id.clone());
            let id = alike.unwrap_or_else(|| {
                let resting = p
                    .sources
                    .iter()
                    .map(|s| s.id.clone())
                    .find(|id| shape_on(p, id) == Some(shape) && !light_in_use(p, id));
                let id = resting.unwrap_or_else(|| {
                    added = true;
                    make(p, shape)
                });
                made.push((aspect, id.clone()));
                id
            });
            if let Some(surface) = p.surface_mut(sid) {
                surface.source = id;
            }
        }
    });
    if !done {
        return;
    }
    editor.yield_stage_for_content("content");
    if added {
        editor.reload_sources();
    } else {
        editor.sync_live_sources();
    }
    editor.status = label;
}

fn make(p: &mut Project, shape: LightShape) -> String {
    let id = p.fresh_id(shape.slug());
    p.sources.push(Source {
        id: id.clone(),
        kind: SourceKind::Solid { color: [1.0; 4] },
    });
    LightSettings::new(shape).write(p, &id);
    id
}

/// The light whose settings a tile opens: the one on `surface`, else one of that shape.
pub(super) fn settings_of(project: &Project, shape: LightShape, surface: &str) -> Option<String> {
    let here = project.surface(surface).map(|s| s.source.clone());
    here.into_iter()
        .chain(project.sources.iter().map(|s| s.id.clone()))
        .find(|id| shape_on(project, id) == Some(shape))
}

/// The lights the card changes: `id` and the lights of the other surfaces selected with it.
fn chosen(editor: &Editor, id: &str) -> Vec<String> {
    let mut ids = vec![id.to_string()];
    if matches!(editor.selection, Selection::Surface { .. }) {
        for sid in editor.selected_surfaces() {
            if let Some(s) = editor.project.surface(&sid) {
                if light_of(&editor.project, &s.source).is_some() && !ids.contains(&s.source) {
                    ids.push(s.source.clone());
                }
            }
        }
    }
    ids
}

fn percent(v: f64) -> String {
    format!("{:.0} %", v * 100.0)
}

fn kelvin(v: f64) -> String {
    format!("{v:.0} K")
}

/// One of the card's sliders: a drag is one undo step on every chosen light.
fn slider(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    ids: &[String],
    (param, text, hint): (&str, &str, &str),
    (low, high): (f64, f64),
    show: fn(f64) -> String,
) {
    let address = format!("/source/{}/{param}", ids[0]);
    let Some(mut value) = editor.get_param(&address).and_then(|v| v.as_f64()) else {
        return;
    };
    let shares = high <= 1.0;
    let r = ui
        .add(
            egui::Slider::new(&mut value, low..=high)
                .custom_formatter(move |v, _| show(v))
                .custom_parser(move |typed| {
                    let typed = typed.trim().trim_end_matches(['%', 'K', 'k']).trim();
                    let v: f64 = typed.parse().ok()?;
                    Some(if shares { v / 100.0 } else { v })
                })
                .text(text),
        )
        .on_hover_text(hint);
    param_menu(&r, editor, &address, Some((low, high)), show);
    if moved(&r) {
        editor.set_source_params(ids, param, &ParamValue::Number(value));
        editor.sync_live_sources();
    }
    finish_drag(editor, &r);
}

/// A light's settings: what it is, its three sliders and the controllers. Nothing for a solid
/// that is not a light.
pub(in crate::editor::panels) fn card(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let Some(light) = light_of(&editor.project, id) else {
        return;
    };
    let ids = chosen(editor, id);
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Light settings").strong());
        ui.label(RichText::new(light.shape.blurb()).weak().small());
        if ids.len() > 1 {
            ui.label(RichText::new(format!("Changes {} lights together.", ids.len())).small());
        }
        slider(
            ui,
            editor,
            &ids,
            (
                "brightness",
                "Brightness",
                "How bright it looks. It burns warmer as it dims, as a lamp does.",
            ),
            (0.0, 1.0),
            percent,
        );
        slider(
            ui,
            editor,
            &ids,
            (
                "warmth",
                "Warmth",
                "Lower is redder: 1900 K is a candle, 2700 K a lamp, 6500 K daylight.",
            ),
            (f64::from(MIN_WARMTH_K), f64::from(MAX_WARMTH_K)),
            kelvin,
        );
        slider(
            ui,
            editor,
            &ids,
            (
                "softness",
                "Softness",
                "How gently it fades. It is black before the surface's edge at any setting.",
            ),
            (0.0, 1.0),
            percent,
        );
        controllers(ui, editor, id, light);
    });
    ui.add_space(4.0);
}

fn controllers(ui: &mut egui::Ui, editor: &mut Editor, id: &str, light: LightSettings) {
    let mut on = light.match_controllers;
    let r = crate::theme::toggle(ui, &mut on, MATCH_LIGHT).on_hover_text(
        "A controller in the hand glows in this light's colour and flickers with it.",
    );
    if r.changed() {
        let source = id.to_string();
        editor.edit_named(MATCH_LIGHT, |p| {
            lumap_core::lamps::apply_light(
                p,
                &source,
                &["match_controllers"],
                &ParamValue::Bool(on),
            );
        });
        editor.match_light_again();
    }
    if !on {
        return;
    }
    let lamps = !editor.game.pads.pads.is_empty();
    let says = match editor.light_match() {
        Some(MatchState::Matching) if !lamps => "Connect a controller and it takes this light.",
        Some(MatchState::Matching) => "The controllers glow with this light.",
        Some(MatchState::NotShown) => {
            "This light is not on the wall now, so the controllers have their own light."
        }
        Some(MatchState::Taken) => "Something else set the controllers' light since.",
        Some(MatchState::LampOff) => "The Room Lamp is off. Switch it on to use this.",
        None => return,
    };
    ui.label(RichText::new(says).weak().small());
    if editor.light_match() == Some(MatchState::Taken) && ui.small_button(MATCH_AGAIN).clicked() {
        editor.match_light_again();
    }
}

/// The card in the Library when no surface is selected: the tiles then go on every surface of
/// the projector, and so does this. With a surface selected the card is in the panel on the
/// right, with the surface.
pub(super) fn library_card(ui: &mut egui::Ui, editor: &mut Editor, targets: &[String]) {
    if matches!(
        editor.selection,
        Selection::Surface { .. } | Selection::Source(_)
    ) {
        return;
    }
    let lit = targets.iter().find_map(|sid| {
        let source = &editor.project.surface(sid)?.source;
        shape_on(&editor.project, source).map(|_| source.clone())
    });
    if let Some(id) = lit {
        card(ui, editor, &id);
    }
}

#[cfg(test)]
#[path = "lights_ui_tests.rs"]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
