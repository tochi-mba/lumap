//! Step 3, Content: the library. Tiles for the built-in looks (with small moving previews), your
//! media, live inputs and test patterns. Click a tile to put it on the selected surface, or on
//! every surface of the projector when none is selected; or drag it onto a surface on the
//! canvas.

use super::super::super::canvas::CanvasState;
use super::super::super::handles::{contains, handles, Mapping};
use super::super::super::{Editor, Selection};
use super::super::{describe, Actions, PanelState};
use super::content_features;
use super::content_previews::{look_preview, pattern_preview, tile_response};
use super::content_widgets::{self, WidgetPreset};
use eframe::egui::{self, RichText, Stroke};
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
            let source_id = match p.sources.iter().find(|s| s.kind == kind) {
                Some(existing) => existing.id.clone(),
                None => {
                    let fresh = p.fresh_id(kind.label());
                    p.sources.push(Source {
                        id: fresh.clone(),
                        kind,
                    });
                    added_source = true;
                    fresh
                }
            };
            last_source.clone_from(&source_id);
            if let Some(s) = p.surface_mut(&sid) {
                s.source = source_id;
            }
        }
    }) {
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

/// What the projector's scan says about surface `id`, `None` without a scan that sees it.
pub fn seen(editor: &Editor, id: &str) -> Option<crate::editor::scan::surface::Seen> {
    let surface = editor.project.surface(id)?;
    let scan = editor.scans.get(&surface.output)?;
    crate::editor::scan::surface::seen(&scan, surface)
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
fn targets(editor: &Editor, canvas: &CanvasState) -> Vec<String> {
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
                                                    let h = look_preview(ctx, lib, i, now);
                                                    Some((h.id(), (PREVIEW_PX, PREVIEW_PX)))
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
                    if matches!(filter, Filter::All | Filter::RoomEffects) {
                        let room_fx: Vec<RoomEffect> = RoomEffect::ALL
                            .into_iter()
                            .filter(|e| {
                                matches_query(&query, e.label(), &format!("room {}", e.blurb()))
                            })
                            .collect();
                        let paint_fx: Vec<(PaintInput, &str)> = [
                            (PaintInput::Light, "Paint with light"),
                            (PaintInput::Hand, "Paint with your hand"),
                        ]
                        .into_iter()
                        .filter(|(input, name)| {
                            matches_query(&query, name, &format!("paint {}", input.label()))
                        })
                        .collect();
                        let show_cam = matches_query(&query, "Camera", "room The camera, live");
                        if !room_fx.is_empty() || !paint_fx.is_empty() || show_cam {
                            shown_any = true;
                            let scans = editor.scans.ready().len();
                            crate::theme::section_header(
                                ui,
                                if scans == 0 {
                                    "Room-aware effects · scan needed"
                                } else {
                                    "Room-aware effects"
                                },
                            );
                            if scans > 0 {
                                ui.label(
                                    RichText::new(format!(
                                        "{scans} projector scan{} ready · effects follow the scanned wall",
                                        if scans == 1 { "" } else { "s" }
                                    ))
                                    .weak()
                                    .small(),
                                );
                            } else {
                                ui.label(
                                    RichText::new(
                                        "Scan in Setup once, then these effects follow the real wall.",
                                    )
                                    .weak()
                                    .small(),
                                );
                            }
                            grid(ui, |ui| {
                                for e in room_fx {
                                    let (r, _) = tile_response(
                                        ui,
                                        &Tile::Room(e),
                                        e.label(),
                                        e.blurb(),
                                        |_| None,
                                    );
                                    if r.clicked() {
                                        clicked = Some(Tile::Room(e));
                                    }
                                }
                                for (input, name) in paint_fx {
                                    let (r, _) = tile_response(
                                        ui,
                                        &Tile::Paint(input),
                                        name,
                                        input.label(),
                                        |_| None,
                                    );
                                    if r.clicked() {
                                        clicked = Some(Tile::Paint(input));
                                    }
                                }
                                if show_cam {
                                    let (r, _) = tile_response(
                                        ui,
                                        &Tile::Camera,
                                        "Camera",
                                        "The camera, live",
                                        |_| None,
                                    );
                                    if r.clicked() {
                                        clicked = Some(Tile::Camera);
                                    }
                                }
                            });
                            if query.is_empty() {
                                super::roomview::library_section(ui, editor);
                            }
                        }
                        if content_features::section(ui, editor, canvas, &query) {
                            shown_any = true;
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
                let surfaces = targets(editor, canvas);
                if surfaces.is_empty() {
                    editor.status = "Add a surface in step 2, Map, first.".into();
                } else {
                    apply_tile_to_surfaces(editor, &t, &surfaces);
                }
            }
            if animated_visible {
                // Moving previews only move while visible animated tiles are on screen.
                ui.ctx()
                    .request_repaint_after(Duration::from_secs_f64(PREVIEW_EVERY));
            }
        });
}

fn filters(ui: &mut egui::Ui, filter: &mut Filter) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(filter, Filter::All, "All");
        ui.selectable_value(filter, Filter::Looks, "Looks");
        ui.selectable_value(filter, Filter::Widgets, "Widgets");
        ui.selectable_value(filter, Filter::RoomEffects, "Room");
        ui.selectable_value(filter, Filter::Media, "Your media");
        ui.selectable_value(filter, Filter::Patterns, "Patterns");
    });
}

fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(6.0);
}

/// Settings or removal for content in the show (the tile's right-click menu).
fn source_menu(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    if ui.button("Settings").clicked() {
        editor.selection = Selection::Source(id.to_string());
        editor.extra_selected.clear();
        ui.close();
    }
    let used = editor.project.source_in_use(id);
    if ui
        .add_enabled(!used, egui::Button::new("Remove"))
        .on_disabled_hover_text("A surface or a room view still shows it")
        .clicked()
    {
        let id = id.to_string();
        editor.edit(|p| p.sources.retain(|s| s.id != id));
        editor.reload_sources();
        ui.close();
    }
}

/// While a tile is dragged over the canvas, lights up the surface under the pointer; on release,
/// puts the tile on it.
pub fn canvas_drop(ctx: &egui::Context, editor: &mut Editor, canvas: &CanvasState) {
    if canvas.is_stage() || !egui::DragAndDrop::has_payload_of_type::<Tile>(ctx) {
        return;
    }
    let Some(rect) = canvas.last_rect else {
        return;
    };
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    let sid = if canvas.is_room() {
        let c = lumap_core::geom::Vec2::new(
            f64::from((pos.x - rect.min.x) / rect.width().max(1.0)),
            f64::from((pos.y - rect.min.y) / rect.height().max(1.0)),
        );
        let Some(sid) = crate::editor::room_canvas::surface_at(editor, c) else {
            return;
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .circle_stroke(pos, 16.0, Stroke::new(3.0, crate::theme::SIGNAL));
        sid
    } else {
        let Some(out) = super::map::current_projector(editor, canvas) else {
            return;
        };
        let map = Mapping { rect };
        let p = map.to_norm(pos);
        let target = editor
            .project
            .surfaces_for_output(&out)
            .iter()
            .rev()
            .find(|s| contains(&s.warp, p))
            .map(|s| (s.id.clone(), s.warp.clone()));
        let Some((sid, warp)) = target else {
            return;
        };
        let outline: Vec<egui::Pos2> = match &warp {
            lumap_core::warp::WarpKind::Quad(_) => handles(&warp, None)
                .into_iter()
                .map(|(_, q)| map.to_screen(q))
                .collect(),
            lumap_core::warp::WarpKind::Bezier(b) => {
                let n = 8u32;
                let mut pts = Vec::with_capacity(n as usize * 4);
                pts.extend((0..n).map(|k| b.evaluate(f64::from(k) / f64::from(n), 0.0)));
                pts.extend((0..n).map(|k| b.evaluate(1.0, f64::from(k) / f64::from(n))));
                pts.extend((0..n).map(|k| b.evaluate(1.0 - f64::from(k) / f64::from(n), 1.0)));
                pts.extend((0..n).map(|k| b.evaluate(0.0, 1.0 - f64::from(k) / f64::from(n))));
                pts.into_iter().map(|q| map.to_screen(q)).collect()
            }
        };
        ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("lumap-drop-target"),
        ))
        .with_clip_rect(rect)
        .add(egui::Shape::closed_line(
            outline,
            Stroke::new(3.0, crate::theme::SIGNAL),
        ));
        sid
    };
    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            apply_tile(editor, &Arc::unwrap_or_clone(tile), &sid);
            editor.selection = Selection::Surface {
                id: sid,
                mask: None,
            };
            editor.extra_selected.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    #[test]
    fn tiles_put_looks_media_patterns_and_white_on_a_surface() {
        let mut e = Editor::new(demo_project(), None);
        let anniversary = LOOKS
            .iter()
            .position(|l| l.name == "Anniversary")
            .unwrap_or_else(|| unreachable!());
        apply_tile(&mut e, &Tile::Look(anniversary), "wall-left");
        assert_eq!(
            e.project
                .surface("wall-left")
                .map(|s| s.source.clone())
                .as_deref(),
            Some("look-anniversary")
        );
        apply_tile(&mut e, &Tile::Source("bars".into()), "wall-left");
        assert_eq!(
            e.project
                .surface("wall-left")
                .map(|s| s.source.clone())
                .as_deref(),
            Some("bars")
        );
        let before = e.project.sources.len();
        apply_tile(&mut e, &Tile::Pattern(TestPattern::Grid), "wall-left");
        assert_eq!(e.project.sources.len(), before, "the demo's grid is reused");
        apply_tile(&mut e, &Tile::Pattern(TestPattern::Checker), "wall-left");
        assert_eq!(e.project.sources.len(), before + 1);
        apply_tile(&mut e, &Tile::White, "wall-right");
        apply_tile(&mut e, &Tile::White, "logo");
        assert_eq!(e.project.sources.len(), before + 2, "one white, shared");
        apply_tile(&mut e, &Tile::Look(usize::MAX), "wall-left");
        assert_eq!(Filter::default(), Filter::All);
        assert!(format!("{:?}", LibraryState::default()).contains("All"));
    }

    #[test]
    fn a_click_goes_to_the_selection_or_to_the_whole_projector() {
        let mut e = Editor::new(demo_project(), None);
        let canvas = CanvasState::default();
        assert_eq!(targets(&e, &canvas), ["wall-left"]);
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        e.extra_selected = vec!["wall-right".into()];
        assert_eq!(targets(&e, &canvas), ["logo", "wall-right"]);
        let empty = Editor::new(lumap_core::project::Project::default(), None);
        assert!(targets(&empty, &canvas).is_empty());
    }

    #[test]
    fn feature_quad_fits_bounding_box_when_contour_has_more_than_four_points() {
        use lumap_core::geom::Vec2;
        let outline = vec![
            Vec2::new(0.2, 0.2),
            Vec2::new(0.5, 0.15),
            Vec2::new(0.8, 0.25),
            Vec2::new(0.75, 0.6),
            Vec2::new(0.15, 0.55),
        ];
        let q = content_features::feature_quad(&outline).unwrap_or_else(|| unreachable!());
        assert_eq!(q[0], [0.15, 0.15]);
        assert_eq!(q[1], [0.8, 0.15]);
        assert_eq!(q[2], [0.8, 0.6]);
        assert_eq!(q[3], [0.15, 0.6]);
    }
}
