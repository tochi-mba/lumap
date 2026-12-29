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
        Tile::Source(_) | Tile::Camera | Tile::Screen => Kind::Media,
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

fn tile_hint(editor: &Editor, item: Item, needs: &str) -> String {
    let base = match item {
        Item::BorrowColour => borrow_colour_ui::tile_hint(editor),
        _ => item.line().to_string(),
    };
    if needs.is_empty() {
        base
    } else {
        format!("{base} ({needs})")
    }
}

fn needs_camera_hint(item: Item) -> bool {
    item.needs().contains(&Need::Camera)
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
    let has_camera = editor
        .project
        .camera
        .camera_for(CameraRole::Main)
        .is_some();
    let mut clicked = None;
    let mut show_borrow_card = false;

    grid(ui, |ui| {
        for (item, tile) in items {
            let needs = needs_text(item);
            let hint = tile_hint(editor, item, &needs);
            let name = item.name();
            let disabled = matches!(item, Item::Paint(PaintInput::Controller)) && !gyro_ok;

            let _resp = if matches!(item, Item::BorrowColour) {
                show_borrow_card = true;
                add_tagged_tile(
                    ui,
                    editor,
                    menu,
                    &mut clicked,
                    tile,
                    name,
                    &hint,
                    content_drop::TAG_ONE_SURFACE,
                    |ctx| Some((borrow_colour_ui::tile_picture(ctx).id(), (96, 54))),
                )
            } else if disabled {
                ui.add_enabled_ui(false, |ui| {
                    add_tile(ui, editor, menu, &mut clicked, tile, name, &hint, |_| None).0
                })
                .inner
                .on_disabled_hover_text(room::NO_GYRO_REASON)
            } else {
                let tag = if needs_camera_hint(item) && !has_camera {
                    "Needs a camera"
                } else {
                    ""
                };
                if tag.is_empty() {
                    add_tile(ui, editor, menu, &mut clicked, tile, name, &hint, |_| None).0
                } else {
                    add_tagged_tile(
                        ui,
                        editor,
                        menu,
                        &mut clicked,
                        tile,
                        name,
                        &hint,
                        tag,
                        |_| None,
                    )
                }
            };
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
