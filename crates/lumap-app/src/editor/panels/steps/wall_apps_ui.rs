//! The Library's **Wall apps** shelf (`wall-apps-a-third-kind`), driven from
//! [`lumap_core::library::of`]`(Kind::WallApp)`.
//!
//! Wall apps are things a person uses with their hands, a controller or a phone with no goal
//! to reach: the three ways to paint on the wall and *Borrow a Colour*.

#[path = "endless_canvas_ui.rs"]
pub mod endless_canvas_ui;

use super::super::{borrow_colour_ui, content_drop, library_menu, room};
use super::{add_tagged_tile, add_tile, grid, matches_query, Filter, PanelState, Tile};

#[path = "own_app.rs"]
pub mod own_app;
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::library::{self, Item, Kind, Need};
use lumap_core::project::{CameraRole, PaintInput};

/// Empty-search line shown when the **Wall apps** filter has no matching tiles.
pub const NO_APP_MATCH: &str = "No app by that name.";
/// Status line shown when ending a Paint wall app keeps its drawing in the show.
pub const DRAWING_KEPT: &str = "Your drawing is kept in this show.";
/// Status line shown when ending Borrow a Colour keeps its borrowed colours in the show.
pub const COLOURS_KEPT: &str = "Taken off: your borrowed colours are kept in this show.";
/// Hover and missing-requirement fix shown when a wall app needs a camera.
pub const NEEDS_CAMERA_FIX: &str = "Needs a camera. Set one up in Rig.";

/// Maps every Library [`Tile`] variant to its one canonical [`Kind`].
///
/// Exhaustive on purpose so adding a new `Tile` variant requires classifying it here.
#[cfg(test)]
#[must_use]
pub fn kind_of_tile(tile: &Tile) -> Kind {
    match tile {
        Tile::Look(_) => Kind::Look,
        Tile::Widget(_) => Kind::Widget,
        Tile::Room(_) => Kind::RoomEffect,
        Tile::Paint(_) | Tile::BorrowColour => Kind::WallApp,
        Tile::Pet | Tile::SnowDome | Tile::Illusion(_) => Kind::Creature,
        Tile::Source(_) | Tile::Camera | Tile::Screen | Tile::BringToLife(_) => Kind::Media,
        Tile::White
        | Tile::SolidLight(_)
        | Tile::Light(_)
        | Tile::LastLight
        | Tile::HiddenStrip => Kind::Light,
        Tile::Card(_) | Tile::Pattern(_) | Tile::FineGridFromScan => Kind::SetUp,
    }
}

/// Converts a Wall app [`Item`] from the shared shelf list into its Library [`Tile`].
fn item_to_tile(item: Item) -> Option<Tile> {
    match item {
        Item::Paint(input) => Some(Tile::Paint(input)),
        Item::BorrowColour => Some(Tile::BorrowColour),
        _ => None,
    }
}

/// Builds plain-English needs tags (`"Needs a camera"`, `"Works with a phone"`) for an item.
pub(super) fn needs_text(item: Item) -> String {
    let required = item.needs();
    if !required.is_empty() {
        let things: Vec<&str> = required.iter().map(|n| n.thing()).collect();
        return format!("Needs {}", things.join(" and "));
    }
    let helpful = item.better_with();
    if !helpful.is_empty() {
        let things: Vec<&str> = helpful.iter().map(|n| n.thing()).collect();
        return format!("Works with {}", things.join(" and "));
    }
    String::new()
}

/// Builds the tag and plain-English fix shown on a wall app tile before the user clicks.
fn tile_needs_tag_and_fix(item: Item, has_camera: bool, gyro_ok: bool) -> (&'static str, String) {
    if matches!(item, Item::Paint(PaintInput::Controller)) && !gyro_ok {
        return ("Needs a motion controller", room::NO_GYRO_REASON.into());
    }
    if needs_camera_hint(item) && !has_camera {
        return ("Needs a camera", NEEDS_CAMERA_FIX.into());
    }
    if matches!(item, Item::BorrowColour) {
        let tag = if has_camera {
            content_drop::TAG_ONE_SURFACE
        } else {
            "Works with a phone"
        };
        return (tag, String::new());
    }
    ("", String::new())
}

fn tile_hint(editor: &Editor, item: Item, needs: &str, fix: &str) -> String {
    let base = match item {
        Item::BorrowColour => borrow_colour_ui::tile_hint(editor),
        _ => item.line().to_string(),
    };
    if !fix.is_empty() {
        format!("{base} {fix}")
    } else if needs.is_empty() {
        base
    } else {
        format!("{base} ({needs})")
    }
}

fn needs_camera_hint(item: Item) -> bool {
    item.needs().contains(&Need::Camera)
}

/// Builds the AccessKit description so screen readers announce kind, needs, and active state.
fn accessible_description(_item: Item, needs: &str, is_on: bool) -> String {
    let mut parts = vec![Kind::WallApp.one().to_string()];
    if !needs.is_empty() {
        parts.push(needs.to_ascii_lowercase());
    }
    if is_on {
        parts.push("on now".into());
    }
    parts.join(", ")
}

/// Stops an active wall app on `targets` (or the last pressed wall app) while keeping drawings
/// and borrowed colours saved in the show. Returns `true` when a wall app was ended.
pub(in crate::editor) fn stop_active_wall_app(
    editor: &mut Editor,
    targets: &[String],
    library: &mut super::LibraryState,
) -> bool {
    let (active, _) = library_menu::active_tile_for_targets(editor, targets);
    let tile = match active {
        Some(t @ (Tile::Paint(_) | Tile::BorrowColour)) => t,
        _ => return false,
    };
    if targets.is_empty() {
        return false;
    }
    if matches!(tile, Tile::BorrowColour) {
        editor.stop_ring(None);
    }
    if !library_menu::take_off_active_tile(editor, targets, &library.prior_sources) {
        return false;
    }
    if library
        .pressed
        .as_ref()
        .is_some_and(|p| p.tile == tile && matches!(p.tile, Tile::Paint(_) | Tile::BorrowColour))
    {
        library.pressed = None;
    }
    editor.status = match tile {
        Tile::Paint(_) => DRAWING_KEPT.into(),
        _ => COLOURS_KEPT.into(),
    };
    true
}

/// Renders one Wall app tile with its needs tag, fix copy, and AccessKit description.
#[allow(clippy::too_many_arguments)]
fn render_app_tile(
    ui: &mut egui::Ui,
    editor: &Editor,
    menu: &mut library_menu::LibraryMenu,
    clicked: &mut Option<Tile>,
    item: Item,
    tile: Tile,
    has_camera: bool,
    gyro_ok: bool,
) -> bool {
    let needs = needs_text(item);
    let (tag, fix) = tile_needs_tag_and_fix(item, has_camera, gyro_ok);
    let hint = tile_hint(editor, item, &needs, &fix);
    let name = item.name();
    let disabled = matches!(item, Item::Paint(PaintInput::Controller)) && !gyro_ok;
    let is_on = ui
        .data(|d| d.get_temp::<Option<Tile>>(egui::Id::unique(super::ACTIVE_TILE_KEY)))
        .flatten()
        .as_ref()
        == Some(&tile);

    let resp = if matches!(item, Item::BorrowColour) {
        add_tagged_tile(ui, editor, menu, clicked, tile, name, &hint, tag, |ctx| {
            Some((borrow_colour_ui::tile_picture(ctx).id(), (96, 54)))
        })
    } else if disabled {
        ui.add_enabled_ui(false, |ui| {
            add_tile(ui, editor, menu, clicked, tile, name, &hint, |_| None).0
        })
        .inner
        .on_disabled_hover_text(room::NO_GYRO_REASON)
    } else if tag.is_empty() {
        add_tile(ui, editor, menu, clicked, tile, name, &hint, |_| None).0
    } else {
        add_tagged_tile(ui, editor, menu, clicked, tile, name, &hint, tag, |_| None)
    };
    let desc = accessible_description(item, &needs, is_on);
    resp.ctx
        .accesskit_node_builder(resp.id, |node| node.set_description(desc));
    matches!(item, Item::BorrowColour)
}

/// Renders the **Wall apps** section reading from `lumap_core::library::of(Kind::WallApp)`.
pub(super) fn render_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    query: &str,
    menu: &mut library_menu::LibraryMenu,
) -> (bool, Option<Tile>) {
    let items: Vec<(Item, Tile)> = library::of(Kind::WallApp)
        .filter_map(|item| item_to_tile(item).map(|tile| (item, tile)))
        .filter(|(item, _)| {
            let needs = needs_text(*item);
            let search_words = match item {
                Item::BorrowColour => format!(
                    "{} {needs} light camera lemon colour spill flood ring boost keeps seam",
                    item.line()
                ),
                _ => format!("{} {needs} paint", item.line()),
            };
            matches_query(query, item.name(), &search_words)
        })
        .collect();

    if items.is_empty() {
        let showed_endless = endless_canvas_ui::section(ui, editor, query);
        if showed_endless {
            return (true, None);
        }
        if state.library.filter == Filter::WallApps && !query.is_empty() {
            ui.label(RichText::new(NO_APP_MATCH).weak().small());
            return (true, None);
        }
        return (false, None);
    }

    crate::theme::section_header(ui, &format!("{} ({})", Kind::WallApp.label(), items.len()));
    ui.label(RichText::new(Kind::WallApp.line()).weak().small());

    let gyro_ok = editor.has_gyro_pad();
    let has_camera = editor.project.camera.camera_for(CameraRole::Main).is_some();
    let mut clicked = None;
    let mut show_borrow_card = false;

    grid(ui, |ui| {
        for (item, tile) in items {
            show_borrow_card |= render_app_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                item,
                tile,
                has_camera,
                gyro_ok,
            );
        }
    });

    if show_borrow_card && matches!(state.library.filter, Filter::All | Filter::WallApps) {
        borrow_colour_ui::borrow_colour_controls(ui, editor, state);
    }
    if matches!(state.library.filter, Filter::All | Filter::WallApps) {
        endless_canvas_ui::section(ui, editor, query);
        own_app::section(ui, editor, state);
    }
    (true, clicked)
}
