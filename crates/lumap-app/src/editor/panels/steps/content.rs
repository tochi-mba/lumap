//! Step 3, Content: the library. Tiles for built-in looks, media, live inputs, Light (White,
//! warm/soft solids, Last Light), and Set up calibration tools (pixel-for-pixel Tool stage).

use super::super::super::canvas::CanvasState;
use super::super::super::outputs_paint::{
    render_tool_stage_bar, toggle_set_up_tool, ActiveToolStage,
};
use super::super::super::{Editor, Selection};
use super::super::{Actions, PanelState};
pub use super::content_drop::canvas_drop;
pub(super) use super::content_drop::grid;
use super::content_drop::{filters, header_add_menu, render_light_and_setup};
#[cfg(test)]
pub use super::content_previews::MOVES_WITH_MUSIC;
use super::content_previews::{look_preview, tile_response};
pub use super::content_widgets::WidgetPreset;
use super::library_menu::LibraryMenu;
use super::{content_drop, content_widgets};
use eframe::egui::{self, RichText};
use lumap_core::illusion::{IllusionConfig, IllusionShape};
use lumap_core::looks::LOOKS;
use lumap_core::pet::PetConfig;
use lumap_core::project::{
    Brush, GeneratorCategory, PaintInput, RoomEffect, RoomTuning, Source, SourceKind, TestPattern,
};
use lumap_sources::last_light_src::mark_last_light_source;
use lumap_sources::solid_soft::{SolidLightSettings, DEFAULT_SOFT_EDGE_PCT, DEFAULT_WARMTH_K};
use std::collections::HashMap;
use std::time::Duration;

/// Side of a tile's preview, in points.
pub const TILE: f32 = 96.0;
/// How often a visible look preview moves on.
pub(super) const PREVIEW_EVERY: f64 = 0.12;
const PREVIEWS_PER_FRAME: usize = 3;

/// The All view's button that shows the look categories after the first.
pub const MORE_LOOKS: &str = "Show every look";
/// The same button once they are shown: back to the first category only.
pub const FEWER_LOOKS: &str = "Show fewer looks";
/// The `+ Add` submenu holding the inputs most shows never need.
pub const ADVANCED: &str = "Advanced";
/// The header of Project Media's fold holding the Spout receiver row.
pub const SPOUT_FOLD: &str = "Video from another app (Spout)";

/// Light solid presets (`name`, `blurb`, `rgba`, `warmth_k`, `soft_edge_pct`) shown alongside `White`.
pub const SOLID_PRESETS: [(&str, &str, [f32; 4], f32, f32); 3] = [
    (
        "Warm amber",
        "Soft warm amber light with feathered border",
        [1.0, 0.78, 0.50, 1.0],
        2400.0,
        DEFAULT_SOFT_EDGE_PCT,
    ),
    (
        "Candlelight",
        "Deep 1800 K candlelight with wide soft edge",
        [1.0, 0.65, 0.34, 1.0],
        1800.0,
        20.0,
    ),
    (
        "Daylight",
        "Clean 6500 K neutral light with feathered border",
        [1.0, 1.0, 1.0, 1.0],
        6500.0,
        DEFAULT_SOFT_EDGE_PCT,
    ),
];

/// What a tile puts on a surface or onto the Tool stage.
#[derive(Debug, Clone, PartialEq)]
pub enum Tile {
    /// A built-in look (index into `LOOKS`).
    Look(usize),
    /// Content already in the show.
    Source(String),
    /// A built-in live widget.
    Widget(WidgetPreset),
    /// A Set up calibration test pattern.
    Pattern(TestPattern),
    /// Plain white light (3000 K, 15 % soft edge).
    White,
    /// A Light solid preset (`index` into `SOLID_PRESETS`).
    SolidLight(usize),
    /// Last Light whole-projector time-of-day scenery effect.
    LastLight,
    /// Borrow a Colour camera/phone spilled-paint flood source.
    BorrowColour,
    /// Hidden Strip Lights glow behind one mapped surface.
    HiddenStrip,
    /// Dome over Your Mug glass dome & particles around one mapped object.
    SnowDome,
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
    /// A live window or display shared onto a wall surface.
    Screen,
}

/// Which top-level section the library focuses on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    /// Everything, in sections.
    #[default]
    All,
    /// Built-in animated looks, grouped by category.
    Looks,
    /// Every live widget.
    Widgets,
    /// Room-aware effects, paint, and scanned room features.
    RoomEffects,
    /// Procedural Mote Pet and 3D illusions.
    Creatures3d,
    /// User project media and live inputs (Camera, Spout).
    Media,
    /// Soft-edged White, coloured solids, and Last Light.
    Light,
    /// Calibration test patterns opened pixel-for-pixel on the Tool stage.
    SetUp,
}

/// The library's own state: the filter and the moving previews.
#[derive(Default)]
pub struct LibraryState {
    /// Which tiles are shown.
    pub filter: Filter,
    /// Case-insensitive text filter across looks, widgets, effects, media, Light, and Set up.
    pub search: String,
    /// The All view shows every look category, not only the first.
    pub more_looks: bool,
    pub(super) previews: HashMap<usize, (f64, egui::TextureHandle)>,
    pub(super) patterns: HashMap<&'static str, egui::TextureHandle>,
    pub(super) widgets: HashMap<WidgetPreset, egui::TextureHandle>,
    pub(super) budget: usize,
    pub(super) paused: bool,
    pub(super) missing: bool,
    pressed: Option<Pressed>,
    prior_sources: HashMap<String, String>,
    pub(super) active_tool: Option<ActiveToolStage>,
}

#[derive(Debug, Clone, PartialEq)]
struct Pressed {
    tile: Tile,
    was: (Selection, Vec<String>),
    now: (Selection, Vec<String>),
    steps: (usize, usize),
}

impl Pressed {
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

/// The test patterns offered in Set up, with their names.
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

/// The content a tile makes for surface `sid`.
pub(super) fn tile_kind(editor: &Editor, tile: &Tile, sid: &str) -> Option<SourceKind> {
    let projector = || editor.project.surface(sid).map(|s| s.output.clone());
    Some(match tile {
        Tile::Widget(preset) => preset.source_kind(&editor.project, sid),
        Tile::Pattern(pattern) => SourceKind::TestPattern { pattern: *pattern },
        Tile::White => SourceKind::Solid { color: [1.0; 4] },
        Tile::SolidLight(i) => SourceKind::Solid {
            color: SOLID_PRESETS.get(*i).map_or([1.0; 4], |p| p.2),
        },
        Tile::LastLight => SourceKind::Solid {
            color: [1.0, 0.85, 0.65, 1.0],
        },
        Tile::BorrowColour => SourceKind::Solid {
            color: lumap_core::borrow_colour::read_borrow_colour_state(&editor.project)
                .primary_rgba()
                .unwrap_or([0.95, 0.88, 0.12, 1.0]),
        },
        Tile::Room(effect) => SourceKind::Room {
            projector: projector()?,
            effect: *effect,
            color: [1.0; 4],
            speed: 1.0,
            text: String::new(),
            tuning: RoomTuning::default(),
        },
        Tile::Paint(input) => SourceKind::Paint {
            projector: projector()?,
            input: *input,
            brush: Brush::Neon,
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
        Tile::Look(_) | Tile::Source(_) | Tile::Screen | Tile::HiddenStrip | Tile::SnowDome => {
            return None;
        }
    })
}

fn scope_label(what: &str, surfaces: &[String]) -> String {
    if surfaces.len() == 1 {
        format!("{what} on {}", surfaces[0])
    } else {
        format!("{what} on {} surfaces", surfaces.len())
    }
}

/// Puts `tile` onto every surface in `surfaces` inside a single undo step.
pub fn apply_tile_to_surfaces(editor: &mut Editor, tile: &Tile, surfaces: &[String]) {
    if surfaces.is_empty() || apply_existing_tile(editor, tile, surfaces) {
        return;
    }
    let pairs: Vec<(String, SourceKind)> = surfaces
        .iter()
        .filter_map(|sid| tile_kind(editor, tile, sid).map(|k| (sid.clone(), k)))
        .collect();
    if pairs.is_empty() {
        return;
    }
    let (mut added, mut last) = (false, String::new());
    if editor.edit_named(scope_label("Put content", surfaces), |p| {
        for (sid, kind) in pairs {
            let fixed = match tile {
                Tile::White => Some("light-white"),
                Tile::SolidLight(i) => SOLID_PRESETS.get(*i).map(|p| p.0),
                Tile::LastLight => Some("last-light"),
                Tile::BorrowColour => Some("borrow-colour"),
                _ => None,
            };
            let existing_id = p
                .sources
                .iter()
                .find(|s| s.kind == kind && fixed.is_none_or(|st| s.id == st))
                .map(|s| s.id.clone());
            let source_id = existing_id.unwrap_or_else(|| {
                let fresh = p.fresh_id(fixed.unwrap_or_else(|| kind.label()));
                p.sources.push(Source {
                    id: fresh.clone(),
                    kind,
                });
                added = true;
                fresh
            });
            apply_light_extra_for_tile(p, &source_id, tile);
            last.clone_from(&source_id);
            if let Some(s) = p.surface_mut(&sid) {
                s.source = source_id;
            }
        }
    }) {
        editor.yield_stage_for_content("content");
        if added {
            editor.reload_sources();
        } else {
            editor.sources.sync(&editor.project);
        }
        editor.status = scope_label(&last, surfaces);
    }
}

fn apply_existing_tile(editor: &mut Editor, tile: &Tile, surfaces: &[String]) -> bool {
    match tile {
        Tile::Look(i) => {
            if let Some(look) = LOOKS.get(*i).copied() {
                let label = scope_label(look.name, surfaces);
                if editor.edit_named(label.clone(), |p| {
                    for sid in surfaces {
                        look.apply(p, sid);
                    }
                }) {
                    editor.yield_stage_for_content(look.name);
                    editor.reload_sources();
                    editor.status = label;
                }
            }
            true
        }
        Tile::Source(id) => {
            let label = scope_label(id, surfaces);
            if editor.edit_named(label.clone(), |p| {
                for sid in surfaces {
                    if let Some(s) = p.surface_mut(sid) {
                        s.source.clone_from(id);
                    }
                }
            }) {
                editor.yield_stage_for_content(id);
                editor.status = label;
            }
            true
        }
        Tile::HiddenStrip => {
            let mut applied = false;
            for sid in surfaces {
                applied |= lumap_session::room::whole::apply_hidden_strip(editor, sid).is_some();
            }
            if applied {
                editor.yield_stage_for_content("Hidden Strip Lights");
            }
            true
        }
        Tile::SnowDome => {
            super::snow_dome_ui::apply_snow_dome_to_surfaces(editor, surfaces);
            true
        }
        _ => false,
    }
}

fn apply_light_extra_for_tile(p: &mut lumap_core::Project, source_id: &str, tile: &Tile) {
    let mut solid = |warmth_k, soft_edge_pct| {
        SolidLightSettings::write_to_project(
            p,
            source_id,
            SolidLightSettings {
                warmth_k,
                soft_edge_pct,
            },
        );
    };
    match tile {
        Tile::White => solid(DEFAULT_WARMTH_K, DEFAULT_SOFT_EDGE_PCT),
        Tile::SolidLight(i) => {
            if let Some(&(_, _, _, w, s)) = SOLID_PRESETS.get(*i) {
                solid(w, s);
            }
        }
        Tile::LastLight => mark_last_light_source(p, source_id),
        Tile::BorrowColour => {
            lumap_sources::borrow_colour_src::mark_borrow_colour_source(p, source_id);
            lumap_core::borrow_colour::write_borrow_colour_state(
                p,
                &lumap_core::borrow_colour::read_borrow_colour_state(p),
            );
        }
        _ => {}
    }
}

/// Warns, in the live colour, when the scan says surface `id` is out of focus or read badly.
pub fn warn(ui: &mut egui::Ui, editor: &Editor, id: &str) {
    if let Some((text, more)) = super::content_features::warning_for_cached(ui.ctx(), editor, id) {
        ui.label(RichText::new(text).color(crate::theme::LIVE).small())
            .on_hover_text(more);
    }
}

pub(super) fn add_tile(
    ui: &mut egui::Ui,
    editor: &Editor,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    t: Tile,
    name: &str,
    hint: &str,
    preview: impl FnOnce(&egui::Context) -> Option<(egui::TextureId, (u32, u32))>,
) -> (egui::Response, bool) {
    let (r, vis) = tile_response(ui, &t, name, hint, preview);
    menu.attach(ui, &r, editor, &t, name);
    if r.clicked() {
        *clicked = Some(t);
    }
    (r, vis)
}

#[allow(clippy::too_many_arguments)] // Mirrors add_tile plus one scope badge string
pub(super) fn add_tagged_tile(
    ui: &mut egui::Ui,
    editor: &Editor,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    t: Tile,
    name: &str,
    hint: &str,
    tag: &str,
    preview: impl FnOnce(&egui::Context) -> Option<(egui::TextureId, (u32, u32))>,
) -> egui::Response {
    let (r, _) = add_tile(ui, editor, menu, clicked, t, name, hint, preview);
    content_drop::draw_scope_tag(ui, &r, tag);
    r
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

/// Inner UI for the Design workspace's Library left rail.
pub fn library_contents(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &mut CanvasState,
    actions: &mut Actions,
) {
    ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
    render_library_header(ui, editor, state, canvas, actions);
    let now = ui.input(|i| i.time);
    state.library.budget = PREVIEWS_PER_FRAME;
    state.library.paused = editor.power.pause_previews || ui.style().animation_time == 0.0;
    state.library.missing = false;
    let query = state.library.search.trim().to_ascii_lowercase();
    if state
        .library
        .pressed
        .as_ref()
        .is_some_and(|p| !p.holds(editor))
    {
        state.library.pressed = None;
    }
    if render_active_bars(ui, editor, state, canvas) {
        return;
    }
    let target_ids = targets(editor, canvas);
    let (active_tile, on_surface) =
        super::library_menu::active_tile_for_targets(editor, &target_ids);
    let hidden_strip_on = super::library_menu::hidden_strip_active(editor, &target_ids);
    let snow_dome_on = super::library_menu::snow_dome_active(editor, &target_ids);
    let mut menu = LibraryMenu::new(
        super::map::current_projector(editor, canvas),
        active_tile,
        on_surface,
        hidden_strip_on,
        snow_dome_on,
    );
    let (clicked, animated_visible, _) =
        render_library_scroll(ui, editor, state, canvas, actions, &query, now, &mut menu);
    menu.apply(editor, canvas, actions);
    if let Some(t) = clicked {
        press_tile(editor, canvas, &mut state.library, t);
    }
    if state.library.missing {
        ui.ctx().request_repaint();
    } else if animated_visible && !state.library.paused {
        ui.ctx()
            .request_repaint_after(Duration::from_secs_f64(PREVIEW_EVERY));
    }
}

fn render_library_header(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &CanvasState,
    actions: &mut Actions,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Asset browser").weak().small());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            header_add_menu(ui, editor, &state.spout_sender, actions);
        });
    });
    let target_ids = targets(editor, canvas);
    let apply_to_text = match &editor.selection {
        Selection::Surface { id, .. } => {
            let n = editor.selected_surfaces().len();
            if n > 1 {
                format!("Apply to: {n} surfaces (or drag onto canvas)")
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
    let color = if target_ids.len() > 1 {
        crate::theme::WARNING
    } else {
        crate::theme::SIGNAL
    };
    let scope = crate::theme::notice(ui, &apply_to_text, color)
        .on_hover_text("Drag onto the canvas to target one surface.");
    crate::editor::ghost_overlay::Destination::Library.point(&scope);
    if editor.project.outputs.is_empty()
        && ui
            .small_button("Go to Rig")
            .on_hover_text("Add a projector in Rig first")
            .clicked()
    {
        actions.open_stage_view = true;
    }
    super::content_features::warnings_summary(ui, editor, &target_ids);
    super::content_features::best_text_hint(ui, editor);
    ui.add_space(4.0);
    ui.add(
        egui::TextEdit::singleline(&mut state.library.search)
            .desired_width(ui.available_width())
            .hint_text("Search effects, looks and media"),
    )
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search library"));
    if !state.library.search.is_empty() || state.library.filter != Filter::All {
        ui.horizontal_wrapped(|ui| {
            if !state.library.search.is_empty() && ui.small_button("Clear search").clicked() {
                state.library.search.clear();
            }
            if state.library.filter != Filter::All && ui.small_button("Reset filters").clicked() {
                state.library.filter = Filter::All;
            }
        });
    }
    ui.add_space(4.0);
    filters(ui, &mut state.library.filter);
    ui.add_space(6.0);
}

fn render_active_bars(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &CanvasState,
) -> bool {
    render_tool_stage_bar(ui, editor, &mut state.library.active_tool);
    if let Some(tile) = state.library.pressed.as_ref().map(|p| p.tile.clone()) {
        if ui
            .button("Take off the last library choice")
            .on_hover_text("Restore the picture and selection from before this choice")
            .clicked()
        {
            press_tile(editor, canvas, &mut state.library, tile);
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn render_library_scroll(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &mut CanvasState,
    actions: &mut Actions,
    query: &str,
    now: f64,
    menu: &mut LibraryMenu,
) -> (Option<Tile>, bool, bool) {
    let (mut clicked, mut anim, mut shown) = (None, false, false);
    egui::ScrollArea::vertical()
        .id_salt("lumap-library-tiles")
        .auto_shrink([false, true])
        .show(ui, |ui| {
            {
                let mut take = |(s, c): (bool, Option<Tile>)| {
                    shown |= s;
                    if c.is_some() {
                        clicked = c;
                    }
                };
                let filter = state.library.filter;
                if matches!(filter, Filter::All | Filter::Looks) {
                    let (s, c, a) = render_looks_section(ui, editor, state, query, now, menu);
                    anim |= a;
                    take((s, c));
                }
                if matches!(filter, Filter::All | Filter::Widgets) {
                    take(render_widgets_section(ui, editor, state, query, menu));
                }
                if matches!(filter, Filter::All | Filter::Creatures3d) {
                    take(render_creatures_section(ui, editor, query, menu));
                }
                if matches!(filter, Filter::All | Filter::RoomEffects) {
                    take(super::room::library_section(ui, editor, query, menu));
                    take((
                        super::content_features::section(ui, editor, canvas, state, query, actions),
                        None,
                    ));
                }
                if matches!(filter, Filter::All | Filter::Media) {
                    take(content_drop::render_media_section(
                        ui, editor, state, query, actions, menu,
                    ));
                }
                if matches!(filter, Filter::All | Filter::Light | Filter::SetUp) {
                    take(render_light_and_setup(
                        ui, editor, state, canvas, query, menu,
                    ));
                }
            }
            if !shown && !query.is_empty() {
                ui.add_space(12.0);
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
                });
            }
        });
    (clicked, anim, shown)
}

fn render_looks_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    query: &str,
    now: f64,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>, bool) {
    let cats: Vec<(GeneratorCategory, Vec<usize>)> = GeneratorCategory::ALL
        .into_iter()
        .filter_map(|cat| {
            let cl = cat.label();
            let list: Vec<usize> = (0..LOOKS.len())
                .filter(|&i| {
                    LOOKS[i].category() == cat
                        && (matches_query(query, LOOKS[i].name, LOOKS[i].blurb)
                            || cl.to_ascii_lowercase().contains(query))
                })
                .collect();
            (!list.is_empty()).then_some((cat, list))
        })
        .collect();
    if cats.is_empty() {
        return (false, None, false);
    }
    let total: usize = cats.iter().map(|(_, v)| v.len()).sum();
    crate::theme::section_header(ui, &format!("Looks ({total})"));
    let folded = state.library.filter == Filter::All && query.is_empty();
    let shown = if folded && !state.library.more_looks {
        1
    } else {
        cats.len()
    };
    let more = (folded && cats.len() > 1).then(|| {
        let rest = &cats[1..];
        (
            rest.iter().map(|(_, v)| v.len()).sum::<usize>(),
            rest.iter()
                .map(|(c, _)| c.label())
                .collect::<Vec<_>>()
                .join(", "),
        )
    });
    let (mut clicked, mut anim) = (None, false);
    for (category, cat_looks) in cats.into_iter().take(shown) {
        egui::CollapsingHeader::new(format!("{} ({})", category.label(), cat_looks.len()))
            .id_salt(("lumap-library-cat", category))
            .default_open(true)
            .show(ui, |ui| {
                grid(ui, |ui| {
                    for i in cat_looks {
                        let lib = &mut state.library;
                        let (_, vis) = add_tile(
                            ui,
                            editor,
                            menu,
                            &mut clicked,
                            Tile::Look(i),
                            LOOKS[i].name,
                            LOOKS[i].blurb,
                            |ctx| {
                                look_preview(ctx, lib, i, now).map(|h| {
                                    let [w, hp] = h.size();
                                    (h.id(), (w as u32, hp as u32))
                                })
                            },
                        );
                        anim |= vis;
                    }
                });
            });
    }
    if let Some((n, names)) = more {
        content_drop::more_looks_toggle(ui, &mut state.library.more_looks, n, &names);
    }
    (true, clicked, anim)
}

fn render_widgets_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let widgets: Vec<WidgetPreset> = WidgetPreset::ALL
        .into_iter()
        .filter(|p| matches_query(query, p.label(), &format!("widget {}", p.blurb())))
        .collect();
    if widgets.is_empty() {
        return (false, None);
    }
    let mut clicked = None;
    crate::theme::section_header(ui, &format!("Live widgets ({})", widgets.len()));
    grid(ui, |ui| {
        for preset in widgets {
            let lib = &mut state.library;
            add_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Widget(preset),
                preset.label(),
                preset.blurb(),
                |ctx| {
                    let h = content_widgets::preview_texture(ctx, &mut lib.widgets, preset);
                    let [w, hp] = h.size();
                    Some((h.id(), (w as u32, hp as u32)))
                },
            );
        }
    });
    (true, clicked)
}

fn render_creatures_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let show_pet = matches_query(query, "Mote Pet", "creature mascot pet interactive");
    let show_dome = matches_query(
        query,
        "Dome over Your Mug",
        "snow dome glass mug gold petals ash shake controller 3d",
    );
    let shapes: Vec<IllusionShape> = IllusionShape::ALL
        .into_iter()
        .filter(|s| matches_query(query, s.label(), "3d illusion perspective globe box sprite"))
        .collect();
    if !show_pet && !show_dome && shapes.is_empty() {
        return (false, None);
    }
    let mut clicked = None;
    crate::theme::section_header(
        ui,
        &format!(
            "Creatures & 3D ({})",
            usize::from(show_pet) + usize::from(show_dome) + shapes.len()
        ),
    );
    grid(ui, |ui| {
        if show_pet {
            add_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Pet,
                "Mote Pet",
                "Interactive room mascot with poses and moods",
                |_| None,
            );
        }
        if show_dome {
            add_tagged_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::SnowDome,
                "Dome over Your Mug",
                "Glass snow dome around a mapped object; shake controller to swirl (one surface)",
                content_drop::TAG_ONE_SURFACE,
                |_| None,
            );
        }
        for shape in shapes {
            add_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Illusion(shape),
                shape.label(),
                "Perspective-warped 3D illusion for an audience viewpoint",
                |_| None,
            );
        }
    });
    (true, clicked)
}

/// Puts tile `t` where the line at the top says, or takes it off again; Set up patterns open
/// pixel-for-pixel on the Tool stage without modifying the show.
pub(super) fn press_tile(
    editor: &mut Editor,
    canvas: &CanvasState,
    library: &mut LibraryState,
    t: Tile,
) {
    if let Tile::Pattern(pattern) = t {
        let preferred = super::map::current_projector(editor, canvas);
        let projector = super::room::target_projector(editor, preferred.as_deref());
        toggle_set_up_tool(editor, projector, &mut library.active_tool, pattern);
        return;
    }
    if let Some(last) = library.pressed.take() {
        if last.tile == t && last.holds(editor) {
            while editor.history.undo_len() > last.steps.0 && editor.undo() {}
            (editor.selection, editor.extra_selected) = last.was;
            editor.status = "Taken off: it is as it was before.".into();
            return;
        }
    }
    let target_ids = targets(editor, canvas);
    if t == Tile::SnowDome && super::snow_dome_ui::toggle_snow_dome_off(editor, canvas, &target_ids)
    {
        return;
    }
    if t == Tile::HiddenStrip {
        let mut strips = target_ids
            .iter()
            .filter(|sid| {
                lumap_session::room::whole::hidden_strip_for_surface(&editor.project, sid).is_some()
            })
            .cloned()
            .collect::<Vec<_>>();
        if !strips.is_empty() && strips.len() == target_ids.len() {
            for sid in strips.drain(..) {
                lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
            }
            return;
        }
        if target_ids.is_empty() {
            let preferred = super::map::current_projector(editor, canvas);
            let Some(sid) = super::room::target_projector(editor, preferred.as_deref())
                .and_then(|p| super::room::ensure_surface_for_tile(editor, &p))
            else {
                editor.problem("Add a projector in Rig first.");
                return;
            };
            if lumap_session::room::whole::hidden_strip_for_surface(&editor.project, &sid).is_some()
            {
                lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
                return;
            }
        }
    } else if !target_ids.is_empty()
        && super::library_menu::active_tile_for_targets(editor, &target_ids)
            .0
            .as_ref()
            == Some(&t)
        && super::library_menu::take_off_active_tile(editor, &target_ids, &library.prior_sources)
    {
        return;
    }
    for sid in &target_ids {
        if let Some(s) = editor.project.surface(sid) {
            library.prior_sources.insert(sid.clone(), s.source.clone());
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
    let preferred = super::map::current_projector(editor, canvas);
    let proj = super::room::target_projector(editor, preferred.as_deref());
    match t {
        Tile::Room(_) | Tile::Paint(_) => {
            let Some(p) = proj else {
                return editor.problem("Add a projector in Rig first.");
            };
            let res = match t {
                Tile::Room(e) => super::room::apply_room_effect(editor, &p, e),
                Tile::Paint(i) => super::room::apply_paint_effect(editor, &p, i),
                _ => Ok(String::new()),
            };
            if let Err(e) = res {
                editor.problem(e);
            }
        }
        Tile::LastLight => match proj {
            Some(p) => {
                if let Some(sid) = super::room::ensure_surface_for_tile(editor, &p) {
                    apply_tile_to_surfaces(editor, &Tile::LastLight, &[sid]);
                }
            }
            None => editor.problem("Add a projector in Rig first."),
        },
        Tile::Screen => {
            let mut surfaces = targets(editor, canvas);
            if surfaces.is_empty() {
                if let Some(sid) =
                    proj.and_then(|p| super::room::ensure_surface_for_tile(editor, &p))
                {
                    surfaces.push(sid);
                }
            }
            if surfaces.is_empty() {
                editor.problem("Add a projector in Rig first.");
            } else {
                editor.open_screen_picker(surfaces, None, None);
            }
        }
        other => {
            let mut surfaces = targets(editor, canvas);
            if surfaces.is_empty() {
                if let Some(sid) =
                    proj.and_then(|p| super::room::ensure_surface_for_tile(editor, &p))
                {
                    surfaces.push(sid);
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
