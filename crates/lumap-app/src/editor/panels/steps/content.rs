//! Step 3, Content: the library. Tiles for built-in looks, media, live inputs, Light (White,
//! warm/soft solids, Last Light), and Set up calibration tools (pixel-for-pixel Tool stage).

use super::super::super::canvas::CanvasState;
use super::super::super::{Editor, Selection};
use super::super::{Actions, PanelState};
pub use super::content_drop::canvas_drop;
pub(super) use super::content_drop::grid;
use super::content_drop::{filters, header_add_menu, render_light_and_setup};
use super::content_previews::tile_response;
#[cfg(test)]
pub use super::content_previews::MOVES_WITH_MUSIC;
#[cfg(test)]
pub use super::content_widgets::WidgetGroup;
pub use super::content_widgets::WidgetPreset;
use super::library_menu::LibraryMenu;
use super::{content_drop, content_widgets};
#[path = "remix_ui.rs"]
pub(crate) mod remix_ui;
#[path = "wall_apps_ui.rs"]
pub(crate) mod wall_apps_ui;
use eframe::egui::{self, RichText};
use lumap_core::illusion::{IllusionConfig, IllusionShape};
use lumap_core::lamps::LightShape;
use lumap_core::looks::LOOKS;
use lumap_core::pet::PetConfig;
use lumap_core::project::{Brush, PaintInput, RoomEffect, Source, SourceKind, TestPattern};
use lumap_session::state::tool_stage::ToolKind;
use lumap_sources::borrow_colour_src::{is_borrow_colour_source, mark_borrow_colour_source};
use lumap_sources::cards::Card;
use lumap_sources::last_light_src::mark_last_light_source;
const DEFAULT_SOFT_EDGE_PCT: f32 = 15.0;
const DEFAULT_WARMTH_K: f32 = 3000.0;
use std::collections::HashMap;
use std::time::Duration;

/// Side of a tile's preview, in points.
pub const TILE: f32 = 96.0;
/// How often a visible look preview moves on.
pub(super) const PREVIEW_EVERY: f64 = 0.12;
const PREVIEWS_PER_FRAME: usize = 3;

/// The All view's button that shows every look by category instead of the best twelve.
pub const MORE_LOOKS: &str = "Show every look";
/// The same button once they are shown: back to the best twelve.
pub const FEWER_LOOKS: &str = "Show fewer looks";
/// The `+ Add` submenu holding the inputs most shows never need.
pub const ADVANCED: &str = "Advanced";
/// The header of Project Media's fold holding the Spout receiver row.
pub const SPOUT_FOLD: &str = "Video from another app (Spout)";
/// Ignore a second click on the same tile within 0.4 s so a double-click leaves it on without
/// interfering with deliberate follow-up clicks.
pub const DOUBLE_CLICK_GUARD: f64 = 0.4;
/// Hover copy and status cue shown on a tile that is currently on the target surface.
pub const ON_HINT: &str = "On - click to take off";
const ACTIVE_TILE_KEY: &str = "lumap-library-active-tile";

/// Light solid presets (`light`, `rgba`, `warmth_k`, `soft_edge_pct`) beside `White`.
/// Names and lines come from [`lumap_core::library::Item::SolidLight`].
pub const SOLID_PRESETS: [(lumap_core::library::SolidLight, [f32; 4], f32, f32); 3] = [
    (
        lumap_core::library::SolidLight::WarmAmber,
        [1.0, 0.78, 0.50, 1.0],
        2400.0,
        DEFAULT_SOFT_EDGE_PCT,
    ),
    (
        lumap_core::library::SolidLight::CandleGlow,
        [1.0, 0.65, 0.34, 1.0],
        1800.0,
        20.0,
    ),
    (
        lumap_core::library::SolidLight::Daylight,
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
    /// A Set up card over the show.
    Card(Card),
    /// Soft-edged warm white light.
    White,
    /// A coloured solid light preset.
    SolidLight(usize),
    /// A fine grid drawn through the scan's own map of a flat wall (Tool stage).
    FineGridFromScan,
    /// A light: a lamp, a candle, a wash.
    Light(LightShape),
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
    /// A *Bring it to life* treatment on a user picture.
    BringToLife(lumap_core::project::MediaTreatment),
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
    /// Room-aware effects that play by themselves on scanned room features.
    RoomEffects,
    /// Wall apps used with hands, a controller or a phone.
    WallApps,
    /// Procedural Mote Pet and 3D illusions.
    Creatures3d,
    /// User project media and live inputs (Camera, Spout).
    Media,
    /// Soft-edged White, coloured solids, and Last Light.
    Light,
    /// The Set up cards, shown over the show.
    SetUp,
}

/// The library's own state: the filter and the moving previews.
#[derive(Default)]
pub struct LibraryState {
    /// Which tiles are shown.
    pub filter: Filter,
    /// Case-insensitive text filter across looks, widgets, effects, media, Light, and Set up.
    pub search: String,
    /// The All view shows every look by category, not only the best twelve.
    pub more_looks: bool,
    pub(super) previews: HashMap<usize, (f64, egui::TextureHandle)>,
    pub(super) cards: HashMap<Card, egui::TextureHandle>,
    pub(super) lights: HashMap<LightShape, super::lights_ui::Preview>,
    pub(super) widgets: HashMap<WidgetPreset, egui::TextureHandle>,
    pub(super) budget: usize,
    pub(super) paused: bool,
    pub(super) missing: bool,
    pressed: Option<Pressed>,
    last_click: Option<(Tile, f64)>,
    /// The tile pressed while the show had no projector: offered again once it has one.
    asked: Option<Tile>,
    prior_sources: HashMap<String, (String, lumap_core::project::Fit)>,
    pub(crate) remix: remix_ui::RemixState,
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

/// Label for the scan-derived fine grid test card.
pub const FINE_GRID_LABEL: &str = "Fine grid from the scan";
/// Hover copy for the scan-derived fine grid test card.
pub const FINE_GRID_HOVER: &str =
    "Lines should look straight on a flat wall. Waves or steps mean: scan again.";

/// Puts a tile on one surface as a single undo step.
pub fn apply_tile(editor: &mut Editor, tile: &Tile, surface: &str) {
    apply_tile_to_surfaces(editor, tile, &[surface.to_string()]);
}

/// The content a tile makes for surface `sid`.
pub(super) fn tile_kind(editor: &Editor, tile: &Tile, sid: &str) -> Option<SourceKind> {
    let projector = || editor.project.surface(sid).map(|s| s.output.clone());
    Some(match tile {
        Tile::Widget(preset) => preset.source_kind(&editor.project, sid),
        Tile::White => SourceKind::Solid { color: [1.0; 4] },
        Tile::SolidLight(i) => SourceKind::Solid {
            color: SOLID_PRESETS.get(*i).map_or([1.0; 4], |p| p.1),
        },
        Tile::LastLight => SourceKind::Solid {
            color: [1.0, 0.85, 0.65, 1.0],
        },
        Tile::BorrowColour => SourceKind::Solid {
            color: lumap_core::borrow_colour::read_borrow_colour_state(&editor.project)
                .primary_rgba()
                // Dark until something is borrowed: the ring is seen best on a dark wall.
                .unwrap_or([0.0, 0.0, 0.0, 1.0]),
        },
        Tile::Room(effect) => super::room::effect_kind(&projector()?, *effect),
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
        Tile::Look(_)
        | Tile::Source(_)
        | Tile::Screen
        | Tile::BringToLife(_)
        | Tile::HiddenStrip
        | Tile::SnowDome
        | Tile::FineGridFromScan
        | Tile::Card(_)
        | Tile::Pattern(_)
        | Tile::Light(_) => return None,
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
    if *tile == Tile::BorrowColour {
        return super::borrow_colour_ui::put_on(editor, surfaces);
    }
    apply_to_all(editor, tile, surfaces);
}

/// [`apply_tile_to_surfaces`] for a tile that goes on each of them.
pub(super) fn apply_to_all(editor: &mut Editor, tile: &Tile, surfaces: &[String]) {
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
        let mut fresh_shared: Option<String> = None;
        for (sid, kind) in pairs {
            let fixed = match tile {
                Tile::White => Some("light-white"),
                Tile::SolidLight(i) => SOLID_PRESETS
                    .get(*i)
                    .map(|p| lumap_core::library::Item::SolidLight(p.0).name()),
                Tile::LastLight => Some("last-light"),
                Tile::BorrowColour => Some("borrow-colour"),
                _ => None,
            };
            // Each widget tile gets its own Source; creatures (pets and 3D illusions) never reuse
            // an existing Source, while multiple surfaces selected in one click share the new one.
            let is_widget = matches!(tile, Tile::Widget(_));
            let is_creature = matches!(tile, Tile::Pet | Tile::Illusion(_));
            let existing_id = if is_widget {
                None
            } else if is_creature {
                fresh_shared.clone()
            } else {
                p.sources
                    .iter()
                    .find(|s| match tile {
                        Tile::BorrowColour => is_borrow_colour_source(p, &s.id),
                        _ => s.kind == kind && fixed.is_none_or(|st| s.id == st),
                    })
                    .map(|s| s.id.clone())
            };
            let source_id = existing_id.unwrap_or_else(|| {
                let prefix = match tile {
                    Tile::Widget(preset) => {
                        format!("{}-on-{sid}", preset.label().replace(' ', "-"))
                    }
                    _ => fixed.unwrap_or_else(|| kind.label()).to_string(),
                };
                let fresh = p.fresh_id(&prefix);
                p.sources.push(Source {
                    id: fresh.clone(),
                    kind,
                });
                added = true;
                if is_creature {
                    fresh_shared = Some(fresh.clone());
                }
                fresh
            });
            apply_light_extra_for_tile(p, &source_id, tile);
            last.clone_from(&source_id);
            p.put_on(&sid, &source_id);
        }
    }) {
        editor.yield_stage_for_content("content");
        if added {
            editor.reload_sources();
        } else {
            editor.sync_live_sources();
        }
        editor.status = scope_label(&last, surfaces);
    }
}

fn apply_existing_tile(editor: &mut Editor, tile: &Tile, surfaces: &[String]) -> bool {
    match tile {
        Tile::Light(shape) => {
            let label = scope_label(shape.label(), surfaces);
            super::lights_ui::put(editor, *shape, surfaces, label);
            true
        }
        Tile::Look(i) => {
            if let Some(look) = LOOKS.get(*i).copied() {
                let label = scope_label(look.name, surfaces);
                super::super::looks::put_on(editor, &look, surfaces, label);
            }
            true
        }
        Tile::Source(id) => {
            let label = scope_label(id, surfaces);
            if editor.edit_named(label.clone(), |p| {
                for sid in surfaces {
                    p.put_on(sid, id);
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
        lumap_core::lamps::LightSettings {
            warmth_k,
            soft_edge_pct,
            ..lumap_core::lamps::LightSettings::flat()
        }
        .write(p, source_id);
    };
    match tile {
        Tile::White => solid(DEFAULT_WARMTH_K, DEFAULT_SOFT_EDGE_PCT),
        Tile::SolidLight(i) => {
            if let Some(&(_, _, w, s)) = SOLID_PRESETS.get(*i) {
                solid(w, s);
            }
        }
        Tile::LastLight => mark_last_light_source(p, source_id),
        Tile::BorrowColour => {
            mark_borrow_colour_source(p, source_id);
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
    let active = ui
        .data(|d| d.get_temp::<Option<Tile>>(egui::Id::unique(ACTIVE_TILE_KEY)))
        .flatten()
        .as_ref()
        == Some(&t);
    let (r, vis) = tile_response(ui, &t, name, hint, preview);
    let r = if active {
        let painter = ui.painter_at(r.rect);
        let badge =
            egui::Rect::from_min_size(r.rect.min + egui::vec2(7.0, 7.0), egui::vec2(26.0, 16.0));
        painter.rect_filled(badge, 4.0, crate::theme::SIGNAL);
        painter.text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            "On",
            egui::FontId::proportional(10.0),
            crate::theme::INK,
        );
        r.on_hover_text(ON_HINT)
    } else {
        r
    };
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
pub(crate) fn targets(editor: &Editor, canvas: &CanvasState) -> Vec<String> {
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
    ui.data_mut(|d| {
        d.insert_temp(egui::Id::unique(ACTIVE_TILE_KEY), active_tile.clone());
    });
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
    remix_ui::apply_menu_pick(editor, &mut state.library.remix, &mut menu);
    menu.apply(editor, canvas, actions);
    if let Some(Tile::BringToLife(t)) = clicked {
        super::bring_to_life_ui::handle_tile_click(
            editor,
            super::map::current_projector(editor, canvas).as_deref(),
            t,
            ui.ctx(),
        );
    } else if let Some(t) = clicked {
        press_tile_at(editor, canvas, &mut state.library, t, now);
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
    content_drop::render_no_projector_prompt(ui, editor, state, actions);
    super::content_features::warnings_summary(ui, editor, &target_ids);
    super::content_features::best_text_hint(ui, editor);
    ui.add_space(4.0);
    let search = ui.add(
        egui::TextEdit::singleline(&mut state.library.search)
            .desired_width(ui.available_width())
            .hint_text("Search effects, looks and media"),
    );
    search.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Search library"));
    search.on_hover_text(super::content_looks::SEARCH_HINT);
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
            remix_ui::panel(ui, editor, &mut state.library.remix);
            shown |= remix_ui::mine_section(ui, editor, &mut state.library.remix, query);
            {
                let mut take = |(s, c): (bool, Option<Tile>)| {
                    shown |= s;
                    if c.is_some() {
                        clicked = c;
                    }
                };
                let filter = state.library.filter;
                if matches!(filter, Filter::All | Filter::Looks) {
                    let (s, c, a) =
                        super::content_looks::section(ui, editor, state, query, now, menu);
                    anim |= a;
                    take((s, c));
                }
                if matches!(filter, Filter::All | Filter::Widgets) {
                    take(content_widgets::render_section(
                        ui, editor, state, query, menu,
                    ));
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
                if matches!(filter, Filter::All | Filter::WallApps) {
                    take(wall_apps_ui::render_section(ui, editor, state, query, menu));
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
                super::content_looks::no_matches(ui, &mut state.library.search);
            }
        });
    (clicked, anim, shown)
}

fn render_creatures_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    use lumap_core::library::{Item, Kind};
    let show_pet = matches_query(query, Item::Pet.name(), "creature mascot pet interactive");
    let show_dome = matches_query(
        query,
        Item::SnowDome.name(),
        "snow dome glass mug gold petals ash shake controller 3d",
    );
    let shapes: Vec<IllusionShape> = IllusionShape::ALL
        .into_iter()
        .filter(|s| {
            matches_query(
                query,
                Item::Illusion(*s).name(),
                "3d illusion perspective globe box sprite",
            )
        })
        .collect();
    if !show_pet && !show_dome && shapes.is_empty() {
        return (false, None);
    }
    let mut clicked = None;
    let total = usize::from(show_pet) + usize::from(show_dome) + shapes.len();
    crate::theme::section_header(ui, &format!("{} ({total})", Kind::Creature.label()));
    grid(ui, |ui| {
        if show_pet {
            add_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Pet,
                Item::Pet.name(),
                Item::Pet.line(),
                |_| None,
            );
        }
        if show_dome {
            let line = format!("{} (one surface)", Item::SnowDome.line());
            add_tagged_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::SnowDome,
                Item::SnowDome.name(),
                &line,
                content_drop::TAG_ONE_SURFACE,
                |_| None,
            );
        }
        for shape in shapes {
            let item = Item::Illusion(shape);
            add_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Illusion(shape),
                item.name(),
                item.line(),
                |_| None,
            );
        }
    });
    (true, clicked)
}

/// What a tile pressed in a show without a projector says: the button is above the tiles.
pub const NO_PROJECTOR: &str = "Add a projector first: the button is at the top of the Library.";

/// Puts tile `t` where the line at the top says, ignoring a second click within
/// [`DOUBLE_CLICK_GUARD`] seconds so a double-click leaves the tile on.
pub(in crate::editor) fn press_tile_at(
    editor: &mut Editor,
    canvas: &CanvasState,
    library: &mut LibraryState,
    t: Tile,
    now: f64,
) {
    if library
        .last_click
        .as_ref()
        .is_some_and(|(prev, at)| *prev == t && now >= *at && now - *at < DOUBLE_CLICK_GUARD)
    {
        return;
    }
    let tool_before = editor.tool_up().map(|up| up.kind);
    press_tile(editor, canvas, library, t.clone());
    // When turning a tile or Tool-stage pattern on, remember when it was clicked so a quick
    // second click is ignored.
    let turned_on_tile = library.pressed.as_ref().is_some_and(|p| p.tile == t);
    let tool_kind = match t {
        Tile::Pattern(p) => Some(ToolKind::Pattern(p)),
        Tile::Card(card) => Some(ToolKind::Card(card)),
        Tile::FineGridFromScan => Some(ToolKind::FineGridFromScan),
        _ => None,
    };
    let turned_on_pattern = tool_kind
        .is_some_and(|k| tool_before != Some(k) && editor.tool_up().is_some_and(|up| up.kind == k));
    if turned_on_tile || turned_on_pattern {
        library.last_click = Some((t, now));
    } else {
        library.last_click = None;
    }
}

/// Puts tile `t` where the line at the top says, or takes it off again; Set up patterns open
/// pixel-for-pixel on the Tool stage without modifying the show.
pub(in crate::editor) fn press_tile(
    editor: &mut Editor,
    canvas: &CanvasState,
    library: &mut LibraryState,
    t: Tile,
) {
    if editor.project.outputs.is_empty() {
        library.asked = Some(t);
        editor.problem(NO_PROJECTOR);
        return;
    }
    let tool_kind = match &t {
        Tile::Pattern(pattern) => Some(ToolKind::Pattern(*pattern)),
        Tile::Card(card) => Some(ToolKind::Card(*card)),
        Tile::FineGridFromScan => Some(ToolKind::FineGridFromScan),
        _ => None,
    };
    if let Some(kind) = tool_kind {
        let preferred = super::map::current_projector(editor, canvas);
        let projector = super::room::target_projector(editor, preferred.as_deref());
        match projector {
            Some(projector) => {
                editor.toggle_tool_stage(&projector, kind);
            }
            None => editor.problem("Add a projector in Rig first."),
        }
        return;
    }
    if let Some(last) = library.pressed.take() {
        if last.tile == t && last.holds(editor) {
            if matches!(t, Tile::Paint(_) | Tile::BorrowColour) {
                let ids = targets(editor, canvas);
                if wall_apps_ui::stop_active_wall_app(editor, &ids, library) {
                    return;
                }
            }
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
        if toggle_off_hidden_strip(editor, canvas, &target_ids) {
            return;
        }
    } else if !target_ids.is_empty()
        && super::library_menu::active_tile_for_targets(editor, &target_ids)
            .0
            .as_ref()
            == Some(&t)
        && ((matches!(t, Tile::Paint(_) | Tile::BorrowColour)
            && wall_apps_ui::stop_active_wall_app(editor, &target_ids, library))
            || super::library_menu::take_off_active_tile(
                editor,
                &target_ids,
                &library.prior_sources,
            ))
    {
        return;
    }
    for sid in &target_ids {
        if let Some(s) = editor.project.surface(sid) {
            library
                .prior_sources
                .insert(sid.clone(), (s.source.clone(), s.fit));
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

fn toggle_off_hidden_strip(
    editor: &mut Editor,
    canvas: &CanvasState,
    target_ids: &[String],
) -> bool {
    let mut strips: Vec<String> = target_ids
        .iter()
        .filter(|sid| {
            lumap_session::room::whole::hidden_strip_for_surface(&editor.project, sid).is_some()
        })
        .cloned()
        .collect();
    if !strips.is_empty() && strips.len() == target_ids.len() {
        for sid in strips.drain(..) {
            lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
        }
        return true;
    }
    if target_ids.is_empty() {
        let preferred = super::map::current_projector(editor, canvas);
        let Some(sid) = super::room::target_projector(editor, preferred.as_deref())
            .and_then(|p| super::room::ensure_surface_for_tile(editor, &p))
        else {
            editor.problem("Add a projector in Rig first.");
            return true;
        };
        if lumap_session::room::whole::hidden_strip_for_surface(&editor.project, &sid).is_some() {
            lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
            return true;
        }
    }
    false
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
            } else if other == Tile::Screen {
                editor.open_screen_picker(surfaces, None, None);
            } else {
                apply_tile_to_surfaces(editor, &other, &surfaces);
            }
        }
    }
}
