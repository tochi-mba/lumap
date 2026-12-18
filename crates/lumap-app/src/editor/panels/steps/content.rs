//! Step 3, Content: the library. Tiles for the built-in looks (with small moving previews), your
//! media, live inputs and test patterns. Click a tile to put it on the selected surface, or on
//! every surface of the projector when none is selected; or drag it onto a surface on the
//! canvas.

use super::super::super::canvas::CanvasState;
use super::super::super::{Editor, Selection};
use super::super::{describe, Actions, PanelState};
pub use super::content_drop::canvas_drop;
pub(super) use super::content_drop::grid;
use super::content_drop::{filters, header_add_menu};
#[cfg(test)]
pub use super::content_previews::MOVES_WITH_MUSIC;
use super::content_previews::{look_preview, pattern_preview, tile_response};
pub use super::content_widgets::WidgetPreset;
use super::library_menu::LibraryMenu;
use super::{content_drop, content_widgets};
use eframe::egui::{self, RichText};
use lumap_core::illusion::{IllusionConfig, IllusionShape};
use lumap_core::looks::LOOKS;
use lumap_core::pet::PetConfig;
use lumap_core::project::{
    GeneratorCategory, PaintInput, RoomEffect, Source, SourceKind, TestPattern, OWN_SOURCE,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Side of a tile's preview, in points.
pub const TILE: f32 = 96.0;
/// How often a visible look preview moves on.
pub(super) const PREVIEW_EVERY: f64 = 0.12;
/// At most this many previews are redrawn per frame; the rest keep their last picture.
const PREVIEWS_PER_FRAME: usize = 3;

/// The All view's button that shows the look categories after the first.
pub const MORE_LOOKS: &str = "Show every look";
/// The same button once they are shown: back to the first category only.
pub const FEWER_LOOKS: &str = "Show fewer looks";
/// The `+ Add` submenu holding the inputs most shows never need.
pub const ADVANCED: &str = "Advanced";
/// The header of Project Media's fold holding the Spout receiver row.
pub const SPOUT_FOLD: &str = "Video from another app (Spout)";

/// What a tile puts on a surface.
#[derive(Debug, Clone, PartialEq)]
pub enum Tile {
    /// A built-in look (index into `LOOKS`).
    Look(usize),
    /// Content already in the show.
    Source(String),
    /// A built-in live widget (now playing, device status, clock, notifications).
    Widget(WidgetPreset),
    /// A test pattern.
    Pattern(TestPattern),
    /// Plain white.
    White,
    /// A room effect, drawn from the projector's scan.
    Room(RoomEffect),
    /// Paint drawn on the wall with a light, a hand, or a controller.
    Paint(PaintInput),
    /// Built-in procedural Mote creature.
    Pet,
    /// Built-in view-dependent 3D illusion object.
    Illusion(IllusionShape),
    /// The live camera.
    Camera,
}

/// Which top-level section the library focuses on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    /// Everything, in sections.
    #[default]
    All,
    /// Built-in animated looks, grouped by category.
    Looks,
    /// Every live widget: the clocks, the music, the devices, the notifications and every
    /// room widget kind.
    Widgets,
    /// Room-aware effects, paint with light/hand, and scanned room features.
    RoomEffects,
    /// Procedural Mote Pet and 3D illusions.
    Creatures3d,
    /// User project media and live inputs (Camera, Spout).
    Media,
    /// Test patterns and white solid.
    Patterns,
}

/// The library's own state: the filter and the moving previews.
#[derive(Default)]
pub struct LibraryState {
    /// Which tiles are shown.
    pub filter: Filter,
    /// Case-insensitive text filter across looks, widgets, effects, media, and patterns.
    pub search: String,
    /// The All view shows every look category, not only the first.
    pub more_looks: bool,
    /// Look previews: when each was last drawn, and its texture.
    pub(super) previews: HashMap<usize, (f64, egui::TextureHandle)>,
    /// Pattern previews, drawn once.
    pub(super) patterns: HashMap<&'static str, egui::TextureHandle>,
    /// Widget previews, drawn once.
    pub(super) widgets: HashMap<WidgetPreset, egui::TextureHandle>,
    /// Look previews still allowed to move on this frame.
    pub(super) budget: usize,
    /// Eco is on: a look preview, once drawn, holds still.
    pub(super) paused: bool,
    /// A visible look tile had no picture yet this frame (the budget ran out before it).
    pub(super) missing: bool,
    /// The tile that was pressed last, while its press is the last thing that changed the show.
    pressed: Option<Pressed>,
}

/// A press of a tile, to take back with the next press of the same tile.
#[derive(Debug, Clone, PartialEq)]
struct Pressed {
    tile: Tile,
    /// What was selected before the press.
    was: (Selection, Vec<String>),
    /// What has been since: with another surface selected the tile goes on there too.
    now: (Selection, Vec<String>),
    /// How many undo steps the show had before and after it.
    steps: (usize, usize),
}

impl Pressed {
    /// Whether the next press takes it off: nothing has changed since, the selection included.
    fn holds(&self, editor: &Editor) -> bool {
        !editor.show_mode
            && self.steps.0 < self.steps.1
            && editor.history.undo_len() == self.steps.1
            && !editor.history.can_redo()
            && editor.selection == self.now.0
            && editor.extra_selected == self.now.1
    }
}

impl std::fmt::Debug for LibraryState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryState")
            .field("filter", &self.filter)
            .finish_non_exhaustive()
    }
}

/// The test patterns offered, with their names.
pub const PATTERNS: [(&str, TestPattern); 4] = [
    ("Grid", TestPattern::Grid),
    ("Colour bars", TestPattern::Bars),
    ("Checker", TestPattern::Checker),
    ("Grey ramp", TestPattern::Ramp),
];

/// Puts a tile on one surface as a single undo step.
pub fn apply_tile(editor: &mut Editor, tile: &Tile, surface: &str) {
    apply_tile_to_surfaces(editor, tile, &[surface.to_string()]);
}

/// The content a tile makes for surface `sid`: `None` for a look or content already in the
/// show (they need no new source), and for a room effect or paint on a surface that is gone.
pub(super) fn tile_kind(editor: &Editor, tile: &Tile, sid: &str) -> Option<SourceKind> {
    let projector = || editor.project.surface(sid).map(|s| s.output.clone());
    Some(match tile {
        Tile::Widget(preset) => preset.source_kind(&editor.project, sid),
        Tile::Pattern(p) => SourceKind::TestPattern { pattern: *p },
        Tile::White => SourceKind::Solid {
            color: [1.0, 1.0, 1.0, 1.0],
        },
        Tile::Room(effect) => SourceKind::Room {
            projector: projector()?,
            effect: *effect,
            color: [1.0, 1.0, 1.0, 1.0],
            speed: 1.0,
            text: String::new(),
            tuning: lumap_core::project::RoomTuning::default(),
        },
        Tile::Paint(input) => SourceKind::Paint {
            projector: projector()?,
            input: *input,
            brush: lumap_core::project::Brush::Neon,
            color: [0.84, 1.0, 0.25, 1.0],
            size: 12.0,
            fade_seconds: 0.0,
        },
        Tile::Pet => SourceKind::Pet(PetConfig::default()),
        Tile::Illusion(shape) => SourceKind::Illusion(IllusionConfig {
            shape: *shape,
            viewpoint: editor
                .project
                .viewpoints
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_default(),
            ..IllusionConfig::default()
        }),
        Tile::Camera => SourceKind::Camera {
            device: String::new(),
        },
        Tile::Look(_) | Tile::Source(_) => return None,
    })
}

/// Puts `tile` onto every surface in `surfaces` inside a single undo step.
#[allow(clippy::too_many_lines)]
pub fn apply_tile_to_surfaces(editor: &mut Editor, tile: &Tile, surfaces: &[String]) {
    if surfaces.is_empty() {
        return;
    }
    let tile = tile.clone();
    match &tile {
        Tile::Look(i) => {
            let Some(look) = LOOKS.get(*i).copied() else {
                return;
            };
            let label = if surfaces.len() == 1 {
                format!("{} on {}", look.name, surfaces[0])
            } else {
                format!("{} on {} surfaces", look.name, surfaces.len())
            };
            if editor.edit_named(label.clone(), |p| {
                for sid in surfaces {
                    look.apply(p, sid);
                }
            }) {
                editor.yield_stage_for_content(look.name);
                editor.reload_sources();
                editor.status = label;
            }
            return;
        }
        Tile::Source(id) => {
            let source = id.clone();
            let label = if surfaces.len() == 1 {
                format!("{source} on {}", surfaces[0])
            } else {
                format!("{source} on {} surfaces", surfaces.len())
            };
            if editor.edit_named(label.clone(), |p| {
                for sid in surfaces {
                    if let Some(s) = p.surface_mut(sid) {
                        s.source.clone_from(&source);
                    }
                }
            }) {
                editor.yield_stage_for_content(&source);
                editor.status = label;
            }
            return;
        }
        _ => {}
    }

    let per_surface_kind: Vec<(String, SourceKind)> = surfaces
        .iter()
        .filter_map(|sid| tile_kind(editor, &tile, sid).map(|kind| (sid.clone(), kind)))
        .collect();
    if per_surface_kind.is_empty() {
        return;
    }

    let mut added_source = false;
    let mut last_source = String::new();
    let label = if surfaces.len() == 1 {
        format!("Put content on {}", surfaces[0])
    } else {
        format!("Put content on {} surfaces", surfaces.len())
    };
    if editor.edit_named(label, |p| {
        for (sid, kind) in per_surface_kind {
            let source_id = if let Some(existing) = p.sources.iter().find(|s| s.kind == kind) {
                existing.id.clone()
            } else {
                let fresh = p.fresh_id(kind.label());
                p.sources.push(Source {
                    id: fresh.clone(),
                    kind,
                });
                added_source = true;
                fresh
            };
            last_source.clone_from(&source_id);
            if let Some(s) = p.surface_mut(&sid) {
                s.source = source_id;
            }
        }
    }) {
        editor.yield_stage_for_content("content");
        if added_source {
            editor.reload_sources();
        }
        editor.status = if surfaces.len() == 1 {
            format!("{last_source} on {}", surfaces[0])
        } else {
            format!("{last_source} on {} surfaces", surfaces.len())
        };
    }
}

fn warning_for_cached(ctx: &egui::Context, editor: &Editor, id: &str) -> Option<(String, String)> {
    #[derive(Clone)]
    struct CachedWarn {
        scan_ptr: usize,
        output: String,
        warp: lumap_core::warp::WarpKind,
        value: Option<(String, String)>,
    }
    let surface = editor.project.surface(id)?;
    let scan = editor.scans.get(&surface.output)?;
    let scan_ptr = Arc::as_ptr(&scan) as usize;
    let cache_id = egui::Id::NULL.with(("lumap-content-warn-cache", id));
    if let Some(hit) = ctx.data(|d| d.get_temp::<CachedWarn>(cache_id)) {
        if hit.scan_ptr == scan_ptr && hit.output == surface.output && hit.warp == surface.warp {
            return hit.value;
        }
    }
    let value = crate::editor::scan::surface::seen(&scan, surface).and_then(|seen| {
        let text = seen.warning(id)?;
        let more = seen
            .say(id)
            .or_else(|| seen.troubles.first().map(|t| t.text.clone()))
            .unwrap_or_default();
        Some((text, more))
    });
    ctx.data_mut(|d| {
        d.insert_temp(
            cache_id,
            CachedWarn {
                scan_ptr,
                output: surface.output.clone(),
                warp: surface.warp.clone(),
                value: value.clone(),
            },
        );
    });
    value
}

/// Warns, in the live colour, when the scan says surface `id` is out of focus or read badly:
/// what not to put on it. The full story is in the hover text.
pub fn warn(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    if let Some((text, more)) = warning_for_cached(ui.ctx(), editor, id) {
        ui.label(RichText::new(text).color(crate::theme::LIVE).small())
            .on_hover_text(more);
    }
}

fn warnings_summary(ui: &mut egui::Ui, editor: &mut Editor, ids: &[String]) {
    let warnings: Vec<(String, String, String)> = ids
        .iter()
        .filter_map(|id| {
            warning_for_cached(ui.ctx(), editor, id).map(|(text, more)| (id.clone(), text, more))
        })
        .collect();
    let mut select_surface: Option<String> = None;
    match warnings.as_slice() {
        [] => {}
        [(id, text, more)] => {
            if ui
                .add(
                    egui::Button::new(RichText::new(text).color(crate::theme::LIVE).small())
                        .frame(false),
                )
                .on_hover_text(format!("{more}\n\nClick to select {id}"))
                .clicked()
            {
                select_surface = Some(id.clone());
            }
        }
        many => {
            let header = RichText::new(format!("{} surface scan warnings", many.len()))
                .color(crate::theme::LIVE)
                .small();
            egui::CollapsingHeader::new(header)
                .id_salt("content-scan-warnings")
                .default_open(false)
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("content-scan-warnings-scroll")
                        .max_height(130.0)
                        .show(ui, |ui| {
                            for (id, text, more) in many {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(text).color(crate::theme::LIVE).small(),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(format!("{more}\n\nClick to select {id}"))
                                    .clicked()
                                {
                                    select_surface = Some(id.clone());
                                }
                            }
                        });
                });
        }
    }
    if let Some(id) = select_surface {
        editor.selection = Selection::Surface { id, mask: None };
        editor.extra_selected.clear();
    }
}

fn missing_media(
    ui: &mut egui::Ui,
    editor: &Editor,
    media: &[(String, bool, String)],
    actions: &mut Actions,
) {
    let base = editor.base_dir();
    let now = ui.input(|input| input.time);
    for (id, live, _) in media {
        if *live || editor.sources.frame(id).is_some() {
            continue;
        }
        let Some(path) = editor
            .project
            .sources
            .iter()
            .find(|s| s.id == *id)
            .and_then(|s| s.kind.path())
        else {
            continue;
        };
        let path = lumap_sources::resolve(path, &base);
        let key = ui.make_persistent_id(("media-file", &path));
        let missing = match ui.data(|data| data.get_temp::<(f64, bool)>(key)) {
            Some((at, missing)) if now - at < 2.0 => missing,
            _ => {
                let missing = matches!(path.try_exists(), Ok(false));
                ui.data_mut(|data| data.insert_temp(key, (now, missing)));
                missing
            }
        };
        if missing {
            ui.push_id(id, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{id}: file missing")).color(crate::theme::WARNING),
                    )
                    .on_hover_text(path.display().to_string());
                    if ui.small_button("Relink file...").clicked() {
                        actions.relink_source = Some(id.clone());
                    }
                });
            });
        }
    }
}

pub(super) fn matches_query(query: &str, name: &str, blurb: &str) -> bool {
    query.is_empty()
        || name.to_ascii_lowercase().contains(query)
        || blurb.to_ascii_lowercase().contains(query)
}

/// Where a click on a tile goes: the selected surface, or every surface of the projector.
pub(super) fn targets(editor: &Editor, canvas: &CanvasState) -> Vec<String> {
    if let Selection::Surface { id, .. } = &editor.selection {
        let mut all = vec![id.clone()];
        all.extend(editor.extra_selected.iter().cloned());
        return all;
    }
    super::map::current_projector(editor, canvas).map_or_else(Vec::new, |out| {
        editor
            .project
            .surfaces_for_output(&out)
            .iter()
            .map(|s| s.id.clone())
            .collect()
    })
}

/// The library, as the left panel on Content.
/// Inner UI for the Design workspace's Library left rail.
#[allow(clippy::too_many_lines)]
pub fn library_contents(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &mut CanvasState,
    actions: &mut Actions,
) {
    ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Asset browser").weak().small());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            header_add_menu(ui, editor, &state.spout_sender, actions);
        });
    });
    let target_ids = targets(editor, canvas);
    let apply_to_text = match &editor.selection {
        Selection::Surface { id, .. } => {
            let count = editor.selected_surfaces().len();
            if count > 1 {
                format!("Apply to: {count} surfaces (or drag onto canvas)")
            } else {
                format!("Apply to: {id} (or drag onto canvas)")
            }
        }
        _ => super::map::current_projector(editor, canvas).map_or_else(
            || "Apply to: No projector yet".into(),
            |out| match target_ids.len() {
                0 => format!("Apply to: a new surface on {out}"),
                1 => format!("Apply to: {}", target_ids[0]),
                count => format!("Apply to: all {count} surfaces on {out}"),
            },
        ),
    };
    let bulk = target_ids.len() > 1;
    let scope = crate::theme::notice(
        ui,
        &apply_to_text,
        if bulk {
            crate::theme::WARNING
        } else {
            crate::theme::SIGNAL
        },
    );
    let scope = scope.on_hover_text("Drag onto the canvas to target one surface.");
    crate::editor::ghost_overlay::Destination::Library.point(&scope);
    warnings_summary(ui, editor, &target_ids);
    super::content_features::best_text_hint(ui, editor);
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut state.library.search)
            .desired_width(ui.available_width())
            .hint_text("Search effects, looks and media"),
    )
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search library"));
    let filtered = state.library.filter != Filter::All;
    let searching = !state.library.search.is_empty();
    if searching || filtered {
        ui.horizontal_wrapped(|ui| {
            if searching && ui.small_button("Clear search").clicked() {
                state.library.search.clear();
            }
            if filtered && ui.small_button("Reset filters").clicked() {
                state.library.filter = Filter::All;
            }
        });
    }
    ui.add_space(4.0);
    filters(ui, &mut state.library.filter);
    ui.add_space(6.0);
    let now = ui.input(|i| i.time);
    state.library.budget = PREVIEWS_PER_FRAME;
    state.library.paused = editor.power.pause_previews || ui.style().animation_time == 0.0;
    state.library.missing = false;
    let query = state.library.search.trim().to_ascii_lowercase();
    let mut clicked: Option<Tile> = None;
    if state
        .library
        .pressed
        .as_ref()
        .is_some_and(|p| !p.holds(editor))
    {
        state.library.pressed = None;
    }
    let on = state.library.pressed.as_ref().map(|p| p.tile.clone());
    if let Some(tile) = &on {
        if ui
            .button("Take off the last library choice")
            .on_hover_text("Restore the picture and selection from before this choice")
            .clicked()
        {
            press_tile(editor, canvas, &mut state.library, tile.clone());
            return;
        }
    }
    let mut menu = LibraryMenu::new(super::map::current_projector(editor, canvas), on);
    let mut animated_visible = false;
    let mut shown_any = false;
    egui::ScrollArea::vertical()
        .id_salt("lumap-library-tiles")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            let filter = state.library.filter;
            if matches!(filter, Filter::All | Filter::Looks) {
                let cats: Vec<(GeneratorCategory, Vec<usize>)> = GeneratorCategory::ALL
                    .into_iter()
                    .filter_map(|category| {
                        let cat_label = category.label();
                        let cat_looks: Vec<usize> = (0..LOOKS.len())
                            .filter(|&i| {
                                LOOKS[i].category() == category
                                    && (query.is_empty()
                                        || LOOKS[i].name.to_ascii_lowercase().contains(&query)
                                        || LOOKS[i].blurb.to_ascii_lowercase().contains(&query)
                                        || cat_label.to_ascii_lowercase().contains(&query))
                            })
                            .collect();
                        (!cat_looks.is_empty()).then_some((category, cat_looks))
                    })
                    .collect();
                if !cats.is_empty() {
                    shown_any = true;
                    let look_count: usize = cats.iter().map(|(_, v)| v.len()).sum();
                    crate::theme::section_header(ui, &format!("Looks ({look_count})"));
                    // The All view opens on the first category; the rest wait behind one button
                    // so the first screen is not a wall of tiles. A search shows every match.
                    let folded = filter == Filter::All && query.is_empty();
                    let shown = if folded && !state.library.more_looks { 1 } else { cats.len() };
                    let more = (folded && cats.len() > 1).then(|| {
                        let rest = &cats[1..];
                        let names: Vec<&str> = rest.iter().map(|(c, _)| c.label()).collect();
                        (rest.iter().map(|(_, v)| v.len()).sum::<usize>(), names.join(", "))
                    });
                    for (category, cat_looks) in cats.into_iter().take(shown) {
                        egui::CollapsingHeader::new(format!(
                            "{} ({})",
                            category.label(),
                            cat_looks.len()
                        ))
                        .id_salt(("lumap-library-cat", category))
                        .default_open(true)
                        .show(ui, |ui| {
                            grid(ui, |ui| {
                                for i in cat_looks {
                                    let lib = &mut state.library;
                                    let (r, vis) = tile_response(
                                        ui,
                                        &Tile::Look(i),
                                        LOOKS[i].name,
                                        LOOKS[i].blurb,
                                        |ctx| {
                                            look_preview(ctx, lib, i, now).map(|h| {
                                                let [w, h_px] = h.size();
                                                (h.id(), (w as u32, h_px as u32))
                                            })
                                        },
                                    );
                                    if vis {
                                        animated_visible = true;
                                    }
                                    if r.clicked() {
                                        clicked = Some(Tile::Look(i));
                                    }
                                    menu.attach(ui, &r, editor, &Tile::Look(i), LOOKS[i].name);
                                }
                            });
                        });
                    }
                    if let Some((n, names)) = more {
                        content_drop::more_looks_toggle(ui, &mut state.library.more_looks, n, &names);
                    }
                }
            }
            if matches!(filter, Filter::All | Filter::Widgets) {
                let widgets: Vec<WidgetPreset> = WidgetPreset::ALL
                    .into_iter()
                    .filter(|p| matches_query(&query, p.label(), &format!("widget {}", p.blurb())))
                    .collect();
                if !widgets.is_empty() {
                    shown_any = true;
                    crate::theme::section_header(ui, &format!("Live widgets ({})", widgets.len()));
                    grid(ui, |ui| {
                        for preset in widgets {
                            let lib = &mut state.library;
                            let (r, _) = tile_response(
                                ui,
                                &Tile::Widget(preset),
                                preset.label(),
                                preset.blurb(),
                                |ctx| {
                                    let h = content_widgets::preview_texture(
                                        ctx,
                                        &mut lib.widgets,
                                        preset,
                                    );
                                    let [w, px_h] = h.size();
                                    Some((h.id(), (w as u32, px_h as u32)))
                                },
                            );
                            if r.clicked() {
                                clicked = Some(Tile::Widget(preset));
                            }
                            menu.attach(ui, &r, editor, &Tile::Widget(preset), preset.label());
                        }
                    });
                }
            }
            if matches!(filter, Filter::All | Filter::Creatures3d) {
                let show_pet = matches_query(&query, "Mote Pet", "creature mascot pet interactive");
                let shapes: Vec<IllusionShape> = IllusionShape::ALL
                    .into_iter()
                    .filter(|s| matches_query(&query, s.label(), "3d illusion perspective globe box sprite"))
                    .collect();
                if show_pet || !shapes.is_empty() {
                    shown_any = true;
                    crate::theme::section_header(
                        ui,
                        &format!("Creatures & 3D ({})", usize::from(show_pet) + shapes.len()),
                    );
                    grid(ui, |ui| {
                        if show_pet {
                            let (r, _) = tile_response(
                                ui,
                                &Tile::Pet,
                                "Mote Pet",
                                "Interactive room mascot with poses and moods",
                                |_| None,
                            );
                            if r.clicked() {
                                clicked = Some(Tile::Pet);
                            }
                            menu.attach(ui, &r, editor, &Tile::Pet, "Mote Pet");
                        }
                        for shape in shapes {
                            let (r, _) = tile_response(
                                ui,
                                &Tile::Illusion(shape),
                                shape.label(),
                                "Perspective-warped 3D illusion for an audience viewpoint",
                                |_| None,
                            );
                            if r.clicked() {
                                clicked = Some(Tile::Illusion(shape));
                            }
                            menu.attach(ui, &r, editor, &Tile::Illusion(shape), shape.label());
                        }
                    });
                }
            }
            if matches!(filter, Filter::All | Filter::RoomEffects) {
                let (s, c) = super::room::library_section(ui, editor, &query, &mut menu);
                shown_any |= s;
                shown_any |= super::content_features::section(
                    ui, editor, canvas, state, &query, actions,
                );
                if c.is_some() {
                    clicked = c;
                }
            }
            if matches!(filter, Filter::All | Filter::Media) {
                let media: Vec<(String, bool, String)> = editor
                    .project
                    .sources
                    .iter()
                    .filter(|s| {
                        !s.id.starts_with(OWN_SOURCE)
                            && !s.id.starts_with("look-")
                            && (state.show_made || !lumap_core::autoshow::is_made(&s.id))
                            && !matches!(s.kind, SourceKind::TestPattern { .. } | SourceKind::Solid { .. })
                    })
                    .filter_map(|s| {
                        let desc = describe(&s.kind);
                        matches_query(&query, &s.id, &desc).then(|| {
                            (
                                s.id.clone(),
                                matches!(s.kind, SourceKind::Spout { .. } | SourceKind::Camera { .. }),
                                desc,
                            )
                        })
                    })
                    .collect();
                let show_cam = matches_query(&query, "Camera", "live input webcam video");
                if !media.is_empty() || show_cam || query.is_empty() {
                    shown_any = true;
                    crate::theme::section_header(ui, "In this show");
                    if media.is_empty() {
                        ui.label(
                            RichText::new(
                                "No user media yet. Use + Add or drop video/images onto the window.",
                            )
                            .weak()
                            .small(),
                        );
                    }
                    grid(ui, |ui| {
                        for (id, live, desc) in &media {
                            let frame = editor.sources.frame(id).cloned();
                            let thumbs = &mut state.thumbs;
                            let hint = if *live {
                                format!("{desc} · Live input. Right-click for its settings.")
                            } else {
                                format!("{desc} · Right-click for its settings, or to remove it.")
                            };
                            let (r, _) =
                                tile_response(ui, &Tile::Source(id.clone()), id, &hint, |ctx| {
                                    frame.map(|f| thumbs.get(ctx, id, &f))
                                });
                            if r.clicked() {
                                clicked = Some(Tile::Source(id.clone()));
                            }
                            menu.attach(ui, &r, editor, &Tile::Source(id.clone()), id);
                        }
                    });
                }
                if matches!(filter, Filter::Media) {
                    missing_media(ui, editor, &media, actions);
                }
                if query.is_empty() || show_cam {
                    ui.horizontal(|ui| {
                        if ui.button("Add media…").clicked() {
                            actions.add_media = true;
                        }
                        if ui.button("Add frame folder…").clicked() {
                            actions.add_folder = true;
                        }
                    });
                    crate::theme::section_header(ui, "Live input");
                    if show_cam {
                        grid(ui, |ui| {
                            let (r, _) = tile_response(
                                ui,
                                &Tile::Camera,
                                "Camera",
                                "Live camera video feed",
                                |_| None,
                            );
                            if r.clicked() {
                                clicked = Some(Tile::Camera);
                            }
                            menu.attach(ui, &r, editor, &Tile::Camera, "Camera");
                        });
                    }
                    content_drop::spout_fold(ui, editor, &mut state.spout_sender);
                }
            }
            if matches!(filter, Filter::All | Filter::Patterns) {
                let pats: Vec<(&str, TestPattern)> = PATTERNS
                    .into_iter()
                    .filter(|(name, _)| matches_query(&query, name, "pattern A test pattern"))
                    .collect();
                let show_white = matches_query(&query, "White", "pattern Plain white light");
                if !pats.is_empty() || show_white {
                    shown_any = true;
                    crate::theme::section_header(
                        ui,
                        &format!("Patterns ({})", pats.len() + usize::from(show_white)),
                    );
                    grid(ui, |ui| {
                        for (name, p) in pats {
                            let lib = &mut state.library;
                            let (r, _) = tile_response(
                                ui,
                                &Tile::Pattern(p),
                                name,
                                "A test pattern",
                                |ctx| {
                                    let h = pattern_preview(ctx, lib, name, p);
                                    Some((h.id(), (96, 54)))
                                },
                            );
                            if r.clicked() {
                                clicked = Some(Tile::Pattern(p));
                            }
                            menu.attach(ui, &r, editor, &Tile::Pattern(p), name);
                        }
                        if show_white {
                            let (r, _) = tile_response(
                                ui,
                                &Tile::White,
                                "White",
                                "Plain white light",
                                |_| None,
                            );
                            if r.clicked() {
                                clicked = Some(Tile::White);
                            }
                            menu.attach(ui, &r, editor, &Tile::White, "White");
                        }
                    });
                }
            }
            if !shown_any && !query.is_empty() {
                ui.add_space(16.0);
                crate::theme::card_frame().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("No matches")
                            .family(crate::theme::strong_family())
                            .color(crate::theme::TEXT),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Nothing matches \"{}\".",
                            state.library.search.trim()
                        ))
                        .weak()
                        .small(),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new("Try a shorter name or search all categories.").weak());
                });
            }
        });
    menu.apply(editor, canvas, actions);
    if let Some(t) = clicked {
        press_tile(editor, canvas, &mut state.library, t);
    }
    if state.library.missing {
        // Tiles still without a picture get theirs a few a frame until every visible one has
        // one, Eco or not, without waiting for the mouse to move.
        ui.ctx().request_repaint();
    } else if animated_visible && !state.library.paused {
        // Moving previews only move while visible animated tiles are on screen and Eco isn't pausing them.
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(PREVIEW_EVERY));
    }
}

/// Puts tile `t` where the line at the top says, or takes it off again when the press before
/// this one put it there.
fn press_tile(editor: &mut Editor, canvas: &CanvasState, library: &mut LibraryState, t: Tile) {
    if let Some(last) = library.pressed.take() {
        if last.tile == t && last.holds(editor) {
            while editor.history.undo_len() > last.steps.0 && editor.undo() {}
            (editor.selection, editor.extra_selected) = last.was;
            editor.status = "Taken off: it is as it was before.".into();
            return;
        }
    }
    let was = (editor.selection.clone(), editor.extra_selected.clone());
    editor.commit();
    let before = editor.history.undo_len();
    put_tile(editor, canvas, t.clone());
    editor.commit();
    library.pressed = Some(Pressed {
        tile: t,
        was,
        now: (editor.selection.clone(), editor.extra_selected.clone()),
        steps: (before, editor.history.undo_len()),
    });
}

fn put_tile(editor: &mut Editor, canvas: &CanvasState, t: Tile) {
    match t {
        Tile::Room(effect) => {
            let preferred = super::map::current_projector(editor, canvas);
            if let Some(proj) = super::room::target_projector(editor, preferred.as_deref()) {
                if let Err(e) = super::room::apply_room_effect(editor, &proj, effect) {
                    editor.problem(e);
                }
            } else {
                editor.problem("Add a projector in Rig first.");
            }
        }
        Tile::Paint(input) => {
            let preferred = super::map::current_projector(editor, canvas);
            if let Some(proj) = super::room::target_projector(editor, preferred.as_deref()) {
                if let Err(e) = super::room::apply_paint_effect(editor, &proj, input) {
                    editor.problem(e);
                }
            } else {
                editor.problem("Add a projector in Rig first.");
            }
        }
        other => {
            let mut surfaces = targets(editor, canvas);
            if surfaces.is_empty() {
                if let Some(proj) = super::map::current_projector(editor, canvas) {
                    if let Some(sid) = super::room::ensure_surface_for_tile(editor, &proj) {
                        surfaces.push(sid);
                    }
                }
            }
            if surfaces.is_empty() {
                editor.problem("Add a projector in Rig first.");
            } else {
                apply_tile_to_surfaces(editor, &other, &surfaces);
            }
        }
    }
}
