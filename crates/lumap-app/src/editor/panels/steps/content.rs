//! Step 3, Content: the library. Tiles for the built-in looks (with small moving previews), your
//! media, live inputs and test patterns. Click a tile to put it on the selected surface, or on
//! every surface of the projector when none is selected; or drag it onto a surface on the
//! canvas.

use super::super::super::canvas::CanvasState;
use super::super::super::{Editor, Selection};
use super::super::{describe, Actions, PanelState};
pub use super::content_drop::canvas_drop;
pub(super) use super::content_drop::grid;
use super::content_drop::{filters, source_menu};
use super::content_previews::{look_preview, pattern_preview, tile_response};
use super::content_widgets::{self, WidgetPreset};
use eframe::egui::{self, RichText};
use lumap_core::looks::LOOKS;
use lumap_core::project::{
    GeneratorCategory, PaintInput, RoomEffect, Source, SourceKind, TestPattern, OWN_SOURCE,
};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// Side of a tile's preview, in points.
pub const TILE: f32 = 96.0;
/// Pixels a look's preview is rendered at.
pub(super) const PREVIEW_PX: u32 = 72;
/// How often a visible look preview moves on.
pub(super) const PREVIEW_EVERY: f64 = 0.12;
/// At most this many previews are redrawn per frame; the rest keep their last picture.
const PREVIEWS_PER_FRAME: usize = 3;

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
    /// Paint drawn on the wall with a light or a hand.
    Paint(PaintInput),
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
    /// Live clocks, now-playing, device status, and notifications widgets.
    Widgets,
    /// Room-aware effects, paint with light/hand, camera, and scanned room features.
    RoomEffects,
    /// Media and live inputs already in the show.
    Media,
    /// Test patterns and white.
    Patterns,
}

/// The library's own state: the filter and the moving previews.
#[derive(Default)]
pub struct LibraryState {
    /// Which tiles are shown.
    pub filter: Filter,
    /// Case-insensitive text filter across looks, widgets, effects, media, and patterns.
    pub search: String,
    /// Look previews: when each was last drawn, and its texture.
    pub(super) previews: HashMap<usize, (f64, egui::TextureHandle)>,
    /// Pattern previews, drawn once.
    pub(super) patterns: HashMap<&'static str, egui::TextureHandle>,
    /// Widget previews, drawn once.
    pub(super) widgets: HashMap<WidgetPreset, egui::TextureHandle>,
    /// Look previews still allowed to move on this frame.
    pub(super) budget: usize,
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

    let mut per_surface_kind: Vec<(String, SourceKind)> = Vec::with_capacity(surfaces.len());
    for sid in surfaces {
        let kind = match &tile {
            Tile::Widget(preset) => preset.source_kind(&editor.project, sid),
            Tile::Pattern(p) => SourceKind::TestPattern { pattern: *p },
            Tile::White => SourceKind::Solid {
                color: [1.0, 1.0, 1.0, 1.0],
            },
            Tile::Room(effect) => {
                let Some(projector) = editor.project.surface(sid).map(|s| s.output.clone()) else {
                    continue;
                };
                SourceKind::Room {
                    projector,
                    effect: *effect,
                    color: [1.0, 1.0, 1.0, 1.0],
                    speed: 1.0,
                }
            }
            Tile::Paint(input) => {
                let Some(projector) = editor.project.surface(sid).map(|s| s.output.clone()) else {
                    continue;
                };
                SourceKind::Paint {
                    projector,
                    input: *input,
                    brush: lumap_core::project::Brush::Neon,
                    color: [0.84, 1.0, 0.25, 1.0],
                    size: 12.0,
                    fade_seconds: 0.0,
                }
            }
            Tile::Camera => SourceKind::Camera {
                device: String::new(),
            },
            Tile::Look(_) | Tile::Source(_) => continue,
        };
        per_surface_kind.push((sid.clone(), kind));
    }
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
#[allow(clippy::too_many_lines)]
pub fn library(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &mut CanvasState,
    actions: &mut Actions,
) {
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::left("lumap-library")
        .default_size((vp_w * 0.26).clamp(220.0, 340.0))
        .size_range(200.0..=(vp_w * 0.36).max(220.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
            ui.horizontal(|ui| {
                ui.heading("Library");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button("+ generator", |ui| {
                        super::super::looks::generator_menu(ui, editor);
                    });
                    if ui
                        .small_button("+ clock")
                        .on_hover_text("Add a live vector/digital clock source")
                        .clicked()
                    {
                        let cid = editor.fresh_id("clock");
                        let source = Source {
                            id: cid.clone(),
                            kind: SourceKind::Clock {
                                face: lumap_core::project::ClockFace::Analog,
                                seconds: true,
                                hours24: true,
                                color: [1.0; 4],
                                glow: 0.0,
                                wide: false,
                            },
                        };
                        editor.edit(|p| p.sources.push(source));
                        editor.open_new_sources();
                        editor.selection = Selection::Source(cid);
                    }
                    if ui
                        .small_button("+ media")
                        .on_hover_text("Video, images, GIFs")
                        .clicked()
                    {
                        actions.add_media = true;
                    }
                });
            });
            let target_text = match &editor.selection {
                Selection::Surface { id, .. } => {
                    format!("Click a tile to put it on {id}, or drag it onto any surface.")
                }
                _ => {
                    "Click a tile to put it on every surface of this projector, or drag it onto one."
                        .into()
                }
            };
            let target_ids = targets(editor, canvas);
            ui.label(RichText::new(target_text).weak().small());
            warnings_summary(ui, editor, &target_ids);
            super::content_features::best_text_hint(ui, editor);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.library.search)
                        .desired_width((ui.available_width() - 32.0).max(80.0))
                        .hint_text("Search effects, looks, widgets, ledges…"),
                )
                .widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search library")
                });
                if !state.library.search.is_empty() && ui.small_button("×").clicked() {
                    state.library.search.clear();
                }
            });
            ui.add_space(4.0);
            filters(ui, &mut state.library.filter);
            ui.add_space(6.0);
            let now = ui.input(|i| i.time);
            state.library.budget = PREVIEWS_PER_FRAME;
            let query = state.library.search.trim().to_ascii_lowercase();
            let mut clicked: Option<Tile> = None;
            let mut animated_visible = false;
            let mut shown_any = false;
            egui::ScrollArea::vertical()
                .id_salt("lumap-library-tiles")
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    let filter = state.library.filter;
                    let has_ready_scan = !editor.scans.ready().is_empty();
                    if has_ready_scan && filter == Filter::All {
                        let (s, c) = super::room::library_section(ui, editor, canvas, &query);
                        shown_any |= s;
                        if c.is_some() {
                            clicked = c;
                        }
                    }
                    if matches!(filter, Filter::All | Filter::Looks) {
                        let cats: Vec<(GeneratorCategory, Vec<usize>)> = GeneratorCategory::ALL
                            .into_iter()
                            .filter_map(|category| {
                                let cat_label = category.label();
                                let cat_looks: Vec<usize> = (0..LOOKS.len())
                                    .filter(|&i| {
                                        LOOKS[i].category() == category
                                            && (query.is_empty()
                                                || LOOKS[i]
                                                    .name
                                                    .to_ascii_lowercase()
                                                    .contains(&query)
                                                || LOOKS[i]
                                                    .blurb
                                                    .to_ascii_lowercase()
                                                    .contains(&query)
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
                            for (category, cat_looks) in cats {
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
                                                    look_preview(ctx, lib, i, now)
                                                        .map(|h| (h.id(), (PREVIEW_PX, PREVIEW_PX)))
                                                },
                                            );
                                            if vis {
                                                animated_visible = true;
                                            }
                                            if r.clicked() {
                                                clicked = Some(Tile::Look(i));
                                            }
                                        }
                                    });
                                });
                            }
                        }
                    }
                    if matches!(filter, Filter::All | Filter::Widgets) {
                        let widgets: Vec<WidgetPreset> = WidgetPreset::ALL
                            .into_iter()
                            .filter(|p| {
                                matches_query(&query, p.label(), &format!("widget {}", p.blurb()))
                            })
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
                                }
                            });
                        }
                    }
                    if matches!(filter, Filter::All | Filter::Media) {
                        let media: Vec<(String, bool, String)> = editor
                            .project
                            .sources
                            .iter()
                            .filter(|s| !s.id.starts_with(OWN_SOURCE))
                            .filter_map(|s| {
                                let desc = describe(&s.kind);
                                matches_query(&query, &s.id, &desc)
                                    .then(|| (s.id.clone(), matches!(s.kind, SourceKind::Spout { .. }), desc))
                            })
                            .collect();
                        if !media.is_empty() || query.is_empty() {
                            shown_any = true;
                            crate::theme::section_header(ui, "In this show");
                            if media.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "Nothing yet. Add media, or drop files anywhere on the window.",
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
                                    let (r, _) = tile_response(
                                        ui,
                                        &Tile::Source(id.clone()),
                                        id,
                                        &hint,
                                        |ctx| frame.map(|f| thumbs.get(ctx, id, &f)),
                                    );
                                    if r.clicked() {
                                        clicked = Some(Tile::Source(id.clone()));
                                    }
                                    r.context_menu(|ui| source_menu(ui, editor, id));
                                }
                            });
                        }
                        if query.is_empty() {
                            ui.horizontal(|ui| {
                                if ui.button("Add media…").clicked() {
                                    actions.add_media = true;
                                }
                                if ui.button("Add frame folder…").clicked() {
                                    actions.add_folder = true;
                                }
                            });
                            crate::theme::section_header(ui, "Live input");
                            ui.horizontal_wrapped(|ui| {
                                let label = ui.label("New Spout sender");
                                let w = (ui.available_width() - 12.0).clamp(90.0, 160.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut state.spout_sender)
                                        .desired_width(w),
                                )
                                .labelled_by(label.id)
                                .on_hover_text(
                                    "The name another app (Resolume, TouchDesigner…) shares its video as",
                                );
                                if ui.button("Add Spout receiver").clicked() {
                                    editor.add_source(SourceKind::Spout {
                                        sender: state.spout_sender.trim().to_string(),
                                    });
                                }
                            });
                        }
                    }
                    if (filter == Filter::All && !has_ready_scan) || filter == Filter::RoomEffects {
                        let (s, c) = super::room::library_section(ui, editor, canvas, &query);
                        shown_any |= s;
                        if c.is_some() {
                            clicked = c;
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
                            if ui.button("Clear search").clicked() {
                                state.library.search.clear();
                            }
                        });
                    }
                });
            if let Some(t) = clicked {
                match t {
                    Tile::Room(effect) => {
                        let preferred = super::map::current_projector(editor, canvas);
                        if let Some(proj) =
                            super::room::target_projector(editor, preferred.as_deref())
                        {
                            if let Err(e) = super::room::apply_room_effect(editor, &proj, effect) {
                                editor.status = e;
                            }
                        } else {
                            editor.status = "Add a projector in step 1, Setup, first.".into();
                        }
                    }
                    Tile::Paint(input) => {
                        let preferred = super::map::current_projector(editor, canvas);
                        if let Some(proj) =
                            super::room::target_projector(editor, preferred.as_deref())
                        {
                            if let Err(e) = super::room::apply_paint_effect(editor, &proj, input) {
                                editor.status = e;
                            }
                        } else {
                            editor.status = "Add a projector in step 1, Setup, first.".into();
                        }
                    }
                    other => {
                        let mut surfaces = targets(editor, canvas);
                        if surfaces.is_empty() {
                            if let Some(proj) = super::map::current_projector(editor, canvas) {
                                if let Some(sid) = super::room::ensure_surface_for_tile(editor, &proj)
                                {
                                    surfaces.push(sid);
                                }
                            }
                        }
                        if surfaces.is_empty() {
                            editor.status = "Add a projector in step 1, Setup, first.".into();
                        } else {
                            apply_tile_to_surfaces(editor, &other, &surfaces);
                        }
                    }
                }
            }
            if animated_visible && !editor.power.pause_previews {
                // Moving previews only move while visible animated tiles are on screen and Eco isn't pausing them.
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(PREVIEW_EVERY));
            }
        });
}
