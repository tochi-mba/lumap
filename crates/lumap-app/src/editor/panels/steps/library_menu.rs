//! The Content Library's right-click menu. Every tile (a look, a live widget, a room effect or
//! paint, the pet or a 3D illusion, the camera, content already in the show) can be
//! put on the selected surfaces, on every surface of the projector, across the whole room (room
//! effects and paint), into the ambient scene, or opened in its settings; content from a file
//! can also be copied, relinked, found on disk or taken out of the show. A Set up card is not
//! content: its menu puts it up over the show, on a projector or on one surface.
//!
//! The menu only says what was picked; [`LibraryMenu::apply`] does it once the tiles are drawn,
//! through the same functions a click or a drop uses.

use super::super::super::canvas::CanvasState;
use super::super::super::room::whole::{hidden_strip_for_surface, is_hidden_strip_source};
use super::super::super::state::ambient::{Content, Put};
use super::super::super::{Editor, Selection};
use super::super::missing::{self, Step, Want};
use super::super::Actions;
use super::content::{apply_tile_to_surfaces, tile_kind, Tile};
use eframe::egui::{self, RichText};
use lumap_core::looks::LOOKS;
use lumap_core::project::{Project, Source, SourceKind};
use lumap_core::words::count;
use lumap_session::state::tool_stage::ToolKind;
use lumap_sources::borrow_colour_src::is_borrow_colour_source;
use lumap_sources::cards::Card;
use lumap_sources::last_light_src::is_last_light_source;
use std::path::PathBuf;

/// Puts the tile on the selected surfaces.
pub const APPLY_SELECTED: &str = "Apply to selected surfaces";
/// Puts the tile on every surface of the projector the library points at.
pub const APPLY_PROJECTOR: &str = "Apply to all on this projector";
/// A room effect or paint over every projector's whole picture.
pub const APPLY_ROOM: &str = "Apply across the whole room";
/// Puts a Set up card over a projector's whole picture.
pub const CARD_WHOLE: &str = "Put it on the whole projector";
/// Puts a Set up card on the selected surface, in its shape.
pub const CARD_SURFACE: &str = "Put it on the selected surface only";
/// Makes an ambient piece of the tile.
pub const ADD_AMBIENT: &str = "Add to Ambient scene";
/// Opens the settings of the content the tile makes.
pub const INSPECT: &str = "Inspect settings...";
/// A copy of file content with its own settings.
pub const MAKE_UNIQUE: &str = "Make unique";
/// Points file content at its file again.
pub const RELINK: &str = "Relink file...";
/// Shows the file's folder in the file manager.
pub const OPEN_FOLDER: &str = "Open containing folder";
/// Takes content out of the show.
pub const REMOVE: &str = "Remove from show";

/// Why the selected-surfaces item is greyed out.
const NO_SELECTION: &str = "Select a surface on the canvas or in the Surfaces list first.";
/// Why the projector and whole-room items are greyed out.
const NO_PROJECTOR: &str = "Add a projector first.";

/// What a tile's menu asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// [`APPLY_SELECTED`].
    Selected,
    /// [`APPLY_PROJECTOR`].
    Projector,
    /// [`APPLY_ROOM`].
    Room,
    /// [`ADD_AMBIENT`].
    Ambient,
    /// Opens the "Change this" step-1 remix panel for this tile.
    ChangeThis,
    /// [`INSPECT`].
    Inspect,
    /// [`MAKE_UNIQUE`].
    Unique,
    /// [`RELINK`].
    Relink,
    /// [`OPEN_FOLDER`].
    Folder,
    /// [`REMOVE`].
    Remove,
}

/// The library's menus for one frame: the projector it points at, and what was picked.
#[derive(Debug, Default)]
pub struct LibraryMenu {
    projector: Option<String>,
    picked: Option<(Tile, Pick)>,
    /// The tile whose next press takes it off again.
    on: Option<Tile>,
    /// Surface name when a single surface is targeted (`"on <surface> now"`).
    on_surface: Option<String>,
    /// True when Hidden Strip Lights is attached to the active target selection.
    hidden_strip_on: bool,
    /// True when Dome over Your Mug is attached to the active target selection.
    snow_dome_on: bool,
}

/// The surfaces of `projector`, in project order.
fn on_projector(editor: &Editor, projector: Option<&str>) -> Vec<String> {
    projector.map_or_else(Vec::new, |out| {
        editor
            .project
            .surfaces_for_output(out)
            .iter()
            .map(|s| s.id.clone())
            .collect()
    })
}

/// The surface a new ambient piece sits on: the selected one, else the projector's first.
fn ambient_surface(editor: &Editor, projector: Option<&str>) -> Option<String> {
    editor
        .selected_surfaces()
        .into_iter()
        .next()
        .or_else(|| on_projector(editor, projector).into_iter().next())
}

/// The content in the show whose settings the tile's [`INSPECT`] opens: the content itself, a
/// look's generator once it is in the show, or the same kind of content already made.
#[must_use]
pub fn settings_source(editor: &Editor, tile: &Tile, projector: Option<&str>) -> Option<String> {
    let id = match tile {
        Tile::Source(id) => id.clone(),
        Tile::Look(i) => LOOKS.get(*i)?.source_id(),
        Tile::HiddenStrip => {
            let sid = ambient_surface(editor, projector)?;
            return hidden_strip_for_surface(&editor.project, &sid).map(|(id, _)| id);
        }
        Tile::SnowDome => {
            let sid = ambient_surface(editor, projector)?;
            return lumap_session::room::snow_dome::snow_dome_for_surface(&editor.project, &sid)
                .map(|(id, _)| id);
        }
        Tile::BorrowColour => {
            let mut all = editor.project.sources.iter().map(|s| s.id.clone());
            return all.find(|id| is_borrow_colour_source(&editor.project, id));
        }
        Tile::Light(shape) => {
            let sid = ambient_surface(editor, projector)?;
            return super::lights_ui::settings_of(&editor.project, *shape, &sid);
        }
        other => {
            let sid = ambient_surface(editor, projector)?;
            let kind = tile_kind(editor, other, &sid)?;
            return editor
                .project
                .sources
                .iter()
                .find(|s| s.kind == kind)
                .map(|s| s.id.clone());
        }
    };
    editor.project.source(&id).map(|s| s.id.clone())
}

/// Maps `source_id` on `surface_id` back to the library tile it corresponds to.
pub(super) fn source_to_tile(project: &Project, surface_id: &str, source_id: &str) -> Option<Tile> {
    if is_hidden_strip_source(project, source_id) {
        return Some(Tile::HiddenStrip);
    }
    if lumap_core::snow_dome::is_snow_dome_source(project, source_id) {
        return Some(Tile::SnowDome);
    }
    if is_last_light_source(project, source_id) {
        return Some(Tile::LastLight);
    }
    if is_borrow_colour_source(project, source_id) {
        return Some(Tile::BorrowColour);
    }
    if source_id == "light-white" {
        return Some(Tile::White);
    }
    if let Some(shape) = super::lights_ui::shape_on(project, source_id) {
        return Some(Tile::Light(shape));
    }
    if let Some(i) = LOOKS.iter().position(|l| l.source_id() == source_id) {
        return Some(Tile::Look(i));
    }
    let src = project.source(source_id)?;
    match &src.kind {
        // Each surface has a source of its own for this look.
        kind if lumap_session::room_ear::listens(kind) => LOOKS
            .iter()
            .position(|l| l.kind == lumap_core::project::GeneratorKind::SingToTheDoor)
            .map(Tile::Look),
        SourceKind::Pet(_) => Some(Tile::Pet),
        SourceKind::Illusion(c) => Some(Tile::Illusion(c.shape)),
        SourceKind::Camera { .. } => Some(Tile::Camera),
        SourceKind::Room { effect, .. } => Some(Tile::Room(*effect)),
        SourceKind::Paint { input, .. } => Some(Tile::Paint(*input)),
        SourceKind::Widget(_) => super::content::WidgetPreset::ALL
            .into_iter()
            .find(|preset| preset.source_kind(project, surface_id) == src.kind)
            .map(Tile::Widget),
        _ => Some(Tile::Source(source_id.to_string())),
    }
}

/// Determines which library tile is currently active on `targets` from the live show state,
/// together with the surface name when a single surface is selected.
pub(super) fn active_tile_for_targets(
    editor: &Editor,
    targets: &[String],
) -> (Option<Tile>, Option<String>) {
    if let Selection::Surface { id, .. } = &editor.selection {
        if editor.extra_selected.is_empty() {
            if let Some(surf) = editor.project.surface(id) {
                return (
                    source_to_tile(&editor.project, id, &surf.source),
                    Some(id.clone()),
                );
            }
            return (None, Some(id.clone()));
        }
    }
    let first_id = targets.first().map(String::as_str);
    let first_tile = first_id.and_then(|sid| {
        editor
            .project
            .surface(sid)
            .and_then(|s| source_to_tile(&editor.project, sid, &s.source))
    });
    if let Some(ref ft) = first_tile {
        if targets.iter().all(|sid| {
            editor
                .project
                .surface(sid)
                .and_then(|s| source_to_tile(&editor.project, sid, &s.source))
                .as_ref()
                == Some(ft)
        }) {
            return (first_tile, None);
        }
    }
    (None, None)
}

/// True when the current selection or target surfaces all carry Hidden Strip Lights.
pub(super) fn hidden_strip_active(editor: &Editor, targets: &[String]) -> bool {
    if let Selection::Surface { id, .. } = &editor.selection {
        if editor.extra_selected.is_empty() {
            return hidden_strip_for_surface(&editor.project, id).is_some();
        }
    }
    !targets.is_empty()
        && targets
            .iter()
            .all(|sid| hidden_strip_for_surface(&editor.project, sid).is_some())
}

/// True when the current selection or target surfaces all carry Dome over Your Mug.
pub(super) fn snow_dome_active(editor: &Editor, targets: &[String]) -> bool {
    if let Selection::Surface { id, .. } = &editor.selection {
        if editor.extra_selected.is_empty() {
            return lumap_session::room::snow_dome::snow_dome_for_surface(&editor.project, id)
                .is_some();
        }
    }
    !targets.is_empty()
        && targets.iter().all(|sid| {
            lumap_session::room::snow_dome::snow_dome_for_surface(&editor.project, sid).is_some()
        })
}

/// Restores `target_ids` back to `prior_sources` (or a black `"off"` solid if no prior source
/// is known) in one undo step when pressing an already-active library tile again.
pub(super) fn take_off_active_tile(
    editor: &mut Editor,
    target_ids: &[String],
    prior_sources: &std::collections::HashMap<String, (String, lumap_core::project::Fit)>,
) -> bool {
    if target_ids.is_empty() {
        return false;
    }
    let ids = target_ids.to_vec();
    let prior = prior_sources.clone();
    let done = editor.edit_named("Take off content", |p| {
        let mut off_id: Option<String> = None;
        for sid in &ids {
            let prev = prior.get(sid).filter(|(id, _)| p.source(id).is_some());
            let before = prev.cloned().unwrap_or_else(|| {
                let off = off_id.get_or_insert_with(|| lumap_core::behind_door::black_source(p));
                (off.clone(), lumap_core::project::Fit::default())
            });
            if let Some(surf) = p.surface_mut(sid) {
                (surf.source, surf.fit) = before;
            }
        }
    });
    if done {
        editor.reload_sources();
        editor.status = "Taken off: it is as it was before.".into();
    }
    done
}

/// The folder that holds file content `id`'s file, resolved against the show's folder; `None`
/// for a path not on this computer (a network share is never opened in the file manager).
#[must_use]
pub fn containing_folder(editor: &Editor, id: &str) -> Option<PathBuf> {
    let path = editor.project.source(id)?.kind.path()?;
    if path.trim().is_empty() || !lumap_sources::local_path::is_local(path) {
        return None;
    }
    let full = lumap_sources::resolve(path, &editor.base_dir());
    full.parent().map(std::path::Path::to_path_buf)
}

/// A menu item that may be greyed out, with the reason shown on hover.
fn entry(ui: &mut egui::Ui, on: bool, text: &str, hint: &str, why: &str) -> bool {
    ui.add_enabled(on, egui::Button::new(text))
        .on_hover_text(hint)
        .on_disabled_hover_text(why)
        .clicked()
}

impl LibraryMenu {
    /// The menus for this frame, pointed at the projector the library's clicks go to. `on` is
    /// the tile whose next press takes it off again.
    #[must_use]
    pub fn new(
        projector: Option<String>,
        on: Option<Tile>,
        on_surface: Option<String>,
        hidden_strip_on: bool,
        snow_dome_on: bool,
    ) -> Self {
        Self {
            projector,
            picked: None,
            on,
            on_surface,
            hidden_strip_on,
            snow_dome_on,
        }
    }

    /// Where tile `tile` is on now, as its badge says it, or `None` when it is not.
    fn where_on(&self, editor: &Editor, tile: &Tile) -> Option<String> {
        if let Tile::Card(card) = tile {
            let up = editor
                .tool_up()
                .filter(|up| up.kind == ToolKind::Card(*card))?;
            let place = up.surface.as_ref().unwrap_or(&up.projector);
            return Some(format!("on {place} now"));
        }
        let on = self.on.as_ref() == Some(tile)
            || (matches!(tile, Tile::HiddenStrip) && self.hidden_strip_on)
            || (matches!(tile, Tile::SnowDome) && self.snow_dome_on);
        on.then(|| match &self.on_surface {
            Some(surface) => format!("on {surface} now"),
            None => "on now".to_string(),
        })
    }

    /// Gives tile `r`, called `name`, its menu: by a right-click, and from a "..." on the tile
    /// while the pointer or the keyboard is on it, or while the tile is on.
    pub fn attach(
        &mut self,
        ui: &egui::Ui,
        r: &egui::Response,
        editor: &Editor,
        tile: &Tile,
        name: &str,
    ) {
        let status = self.where_on(editor, tile);
        let on = status.is_some();
        crate::theme::says_on(r, on);
        if on {
            let status = match &self.on_surface {
                Some(surface) => format!("on {surface} now"),
                None => "on now".to_string(),
            };
            Self::draw_on_badge(ui, r, &status);
        }
        r.context_menu(|ui| {
            if let Some(pick) = self.items(ui, editor, tile) {
                self.picked = Some((tile.clone(), pick));
                ui.close();
            }
        });
        let id = r.id.with("more");
        let near = on
            || ui.rect_contains_pointer(r.rect)
            || r.has_focus()
            || ui.memory(|m| m.has_focus(id))
            || egui::Popup::is_id_open(ui.ctx(), id.with("popup"));
        if !near {
            return;
        }
        let at = egui::Rect::from_min_size(
            r.rect.right_top() + egui::vec2(-27.0, 3.0),
            egui::Vec2::splat(crate::theme::TARGET),
        );
        let dots = ui.interact(at, id, egui::Sense::click());
        dots.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("More for {name}"))
        });
        let line = if dots.hovered() || dots.has_focus() {
            crate::theme::SIGNAL
        } else {
            crate::theme::LINE
        };
        ui.painter().rect(
            at,
            4.0,
            crate::theme::RAISED,
            egui::Stroke::new(1.0, line),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            at.center(),
            egui::Align2::CENTER_CENTER,
            "...",
            egui::FontId::proportional(13.0),
            crate::theme::TEXT,
        );
        let picked = egui::Popup::menu(&dots).show(|ui| {
            let pick = self.items(ui, editor, tile);
            if pick.is_some() {
                ui.close();
            }
            pick
        });
        if let Some(pick) = picked.and_then(|p| p.inner) {
            self.picked = Some((tile.clone(), pick));
        }
    }

    fn draw_on_badge(ui: &egui::Ui, r: &egui::Response, status: &str) {
        let painter = r.ctx.layer_painter(r.layer_id);
        painter.rect_stroke(
            r.rect,
            8.0,
            egui::Stroke::new(2.0, crate::theme::SIGNAL),
            egui::StrokeKind::Inside,
        );
        if ui.is_rect_visible(r.rect) {
            let font = egui::FontId::proportional(9.5);
            let galley = painter.layout_no_wrap(status.to_string(), font, crate::theme::INK);
            let pad = egui::vec2(5.0, 2.0);
            let img_bottom = r.rect.min.y + r.rect.width() * 9.0 / 16.0 - 4.0;
            let pill_h = galley.size().y + pad.y * 2.0;
            let pill = egui::Rect::from_min_size(
                egui::pos2(
                    r.rect.min.x + 6.0,
                    (img_bottom - pill_h - 2.0).max(r.rect.min.y + 4.0),
                ),
                egui::vec2(
                    (galley.size().x + pad.x * 2.0).min(r.rect.width() - 12.0),
                    pill_h,
                ),
            );
            painter.rect_filled(pill, egui::CornerRadius::same(4), crate::theme::SIGNAL);
            painter
                .with_clip_rect(pill)
                .galley(pill.min + pad, galley, crate::theme::INK);
        }
        r.ctx
            .accesskit_node_builder(r.id, |node| node.set_description(status));
        r.clone().on_hover_text(format!(
            "On now ({status}). Press again for what was there before."
        ));
    }

    fn items(&self, ui: &mut egui::Ui, editor: &Editor, tile: &Tile) -> Option<Pick> {
        let projector = self.projector.as_deref();
        if matches!(tile, Tile::Card(_)) {
            return Self::card_items(ui, editor, projector);
        }
        let mut pick = None;
        let selected = editor.selected_surfaces().len();
        if entry(
            ui,
            selected > 0,
            APPLY_SELECTED,
            &format!(
                "Put it on the {surfaces}",
                surfaces = count(selected, "selected surface")
            ),
            NO_SELECTION,
        ) {
            pick = Some(Pick::Selected);
        }
        if entry(
            ui,
            projector.is_some(),
            APPLY_PROJECTOR,
            &format!(
                "Put it on every surface of {}",
                projector.unwrap_or("the projector")
            ),
            NO_PROJECTOR,
        ) {
            pick = Some(Pick::Projector);
        }
        let room = matches!(tile, Tile::Room(_) | Tile::Paint(_));
        if room
            && entry(
                ui,
                !editor.project.outputs.is_empty(),
                APPLY_ROOM,
                "Over every projector's whole picture, settling on the scanned room",
                NO_PROJECTOR,
            )
        {
            pick = Some(Pick::Room);
        }
        if editor.project.outputs.is_empty() {
            let wants = vec![Want::Tile(tile.clone())];
            if missing::row(ui, editor, Step::AddProjector, "put this one on it", wants) {
                ui.close();
            }
        }
        if !room
            && !matches!(
                tile,
                Tile::HiddenStrip | Tile::SnowDome | Tile::Screen | Tile::FineGridFromScan
            )
            && entry(
                ui,
                ambient_surface(editor, projector).is_some(),
                ADD_AMBIENT,
                "A new piece of the ambient scene, on the selected surface or the projector's first",
                "Map a surface first: an ambient piece sits on one.",
            )
        {
            pick = Some(Pick::Ambient);
        }
        ui.separator();
        if super::content::remix_ui::tile_to_remix(editor, tile).is_some()
            && entry(
                ui,
                true,
                super::content::remix_ui::CHANGE_THIS,
                "Change colour, speed, how much and what it reacts to, and keep it as yours",
                "",
            )
        {
            pick = Some(Pick::ChangeThis);
        }
        if entry(
            ui,
            settings_source(editor, tile, projector).is_some(),
            INSPECT,
            "Its settings, in the panel on the right",
            "Put it on a surface first: its settings belong to the content it makes.",
        ) {
            pick = Some(Pick::Inspect);
        }
        if let Tile::Source(id) = tile {
            pick = Self::source_items(ui, editor, id).or(pick);
        }
        pick
    }

    /// The items of a Set up card: where it goes. It has no settings and is in no show.
    fn card_items(ui: &mut egui::Ui, editor: &Editor, projector: Option<&str>) -> Option<Pick> {
        let mut pick = None;
        let blocked = super::patterns::why_not(editor);
        if entry(
            ui,
            blocked.is_none(),
            CARD_WHOLE,
            &format!(
                "Over the whole picture of {}. Nothing in your show changes.",
                projector.unwrap_or("the projector")
            ),
            blocked.unwrap_or_default(),
        ) {
            pick = Some(Pick::Projector);
        }
        if entry(
            ui,
            blocked.is_none() && !editor.selected_surfaces().is_empty(),
            CARD_SURFACE,
            "In the surface's own shape, with black round it. Nothing in your show changes.",
            blocked.unwrap_or(NO_SELECTION),
        ) {
            pick = Some(Pick::Selected);
        }
        pick
    }

    /// The items only content already in the show has.
    fn source_items(ui: &mut egui::Ui, editor: &Editor, id: &str) -> Option<Pick> {
        let mut pick = None;
        if editor
            .project
            .source(id)
            .is_some_and(|s| s.kind.path().is_some())
        {
            ui.separator();
            if ui
                .button(MAKE_UNIQUE)
                .on_hover_text(
                    "A copy with its own settings; the selected surfaces showing it take the copy",
                )
                .clicked()
            {
                pick = Some(Pick::Unique);
            }
            if ui
                .button(RELINK)
                .on_hover_text("Point it at its file again, if the file moved")
                .clicked()
            {
                pick = Some(Pick::Relink);
            }
            if entry(
                ui,
                containing_folder(editor, id).is_some(),
                OPEN_FOLDER,
                "Show the file in the file manager",
                "It has no file yet.",
            ) {
                pick = Some(Pick::Folder);
            }
        }
        ui.separator();
        let used = editor.project.source_in_use(id);
        if ui
            .add_enabled(
                !used,
                egui::Button::new(RichText::new(REMOVE).color(crate::theme::LIVE)),
            )
            .on_hover_text(
                "Take it out of the show; the file stays where it is. Undo brings it back.",
            )
            .on_disabled_hover_text("A surface or a room view still shows it")
            .clicked()
        {
            pick = Some(Pick::Remove);
        }
        pick
    }

    /// Takes a pending `"Change this"` pick so the Library opens the remix panel without
    /// changing [`Self::apply`]'s signature.
    pub fn take_change_this(&mut self) -> Option<Tile> {
        if matches!(self.picked, Some((_, Pick::ChangeThis))) {
            return self.picked.take().map(|(tile, _)| tile);
        }
        None
    }

    /// Does what a menu asked for this frame.
    pub fn apply(self, editor: &mut Editor, canvas: &CanvasState, actions: &mut Actions) {
        let Some((tile, pick)) = self.picked else {
            return;
        };
        let projector = self.projector.as_deref();
        if let Tile::Card(card) = tile {
            put_card(editor, card, pick, projector);
            return;
        }
        match pick {
            Pick::ChangeThis => {}
            Pick::Selected => {
                let surfaces = editor.selected_surfaces();
                apply_tile_to_surfaces(editor, &tile, &surfaces);
            }
            Pick::Projector => {
                let mut surfaces = on_projector(editor, projector);
                if surfaces.is_empty() {
                    if let Some(sid) =
                        projector.and_then(|p| super::room::ensure_surface_for_tile(editor, p))
                    {
                        surfaces.push(sid);
                    }
                }
                apply_tile_to_surfaces(editor, &tile, &surfaces);
            }
            Pick::Room => whole_room(editor, canvas, &tile),
            Pick::Ambient => add_to_ambient(editor, &tile, projector),
            Pick::Inspect => {
                if let Some(id) = settings_source(editor, &tile, projector) {
                    editor.selection = Selection::Source(id);
                    editor.extra_selected.clear();
                }
            }
            Pick::Unique => {
                if let Tile::Source(id) = &tile {
                    make_unique(editor, id);
                }
            }
            Pick::Relink => {
                if let Tile::Source(id) = tile {
                    actions.relink_source = Some(id);
                }
            }
            Pick::Folder => {
                if let Tile::Source(id) = &tile {
                    actions.open_folder = containing_folder(editor, id);
                }
            }
            Pick::Remove => {
                if let Tile::Source(id) = &tile {
                    remove(editor, id);
                }
            }
        }
    }
}

/// A Set up card over the show, where its menu said.
fn put_card(editor: &mut Editor, card: Card, pick: Pick, projector: Option<&str>) {
    let kind = ToolKind::Card(card);
    if pick == Pick::Selected {
        if let Some(surface) = editor.selected_surfaces().into_iter().next() {
            editor.enter_tool_on_surface(&surface, kind);
        }
        return;
    }
    match super::room::target_projector(editor, projector) {
        Some(projector) => {
            editor.enter_tool_stage(&projector, kind);
        }
        None => editor.problem(NO_PROJECTOR),
    }
}

/// A room effect or paint over every projector's whole picture, as a click on its tile does.
fn whole_room(editor: &mut Editor, canvas: &CanvasState, tile: &Tile) {
    let preferred = super::map::current_projector(editor, canvas);
    let Some(proj) = super::room::target_projector(editor, preferred.as_deref()) else {
        editor.problem(NO_PROJECTOR);
        return;
    };
    let done = match tile {
        Tile::Room(effect) => super::room::apply_room_effect(editor, &proj, *effect),
        Tile::Paint(input) => super::room::apply_paint_effect(editor, &proj, *input),
        _ => return,
    };
    if let Err(e) = done {
        editor.problem(e);
    }
}

/// A new ambient piece showing what the tile shows.
fn add_to_ambient(editor: &mut Editor, tile: &Tile, projector: Option<&str>) {
    let Some(surface) = ambient_surface(editor, projector) else {
        return;
    };
    let content = match tile {
        Tile::Look(i) => match LOOKS.get(*i) {
            Some(look) => Content::Look(look.name.to_string()),
            None => return,
        },
        Tile::Source(id) => Content::Source(id.clone()),
        Tile::Light(shape) => Content::Light(*shape),
        other => match tile_kind(editor, other, &surface) {
            Some(kind) => Content::Kind(kind),
            None => return,
        },
    };
    let put = Put {
        id: String::new(),
        surface,
        content,
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    };
    if let Err(why) = editor.ambient_put(put) {
        editor.problem(why);
    }
}

/// A copy of content `id` with its own settings, shown in its place on the selected surfaces
/// that showed it: one undo step.
pub fn make_unique(editor: &mut Editor, id: &str) -> Option<String> {
    let kind = editor.project.source(id)?.kind.clone();
    let fresh = editor.fresh_id(id);
    let selected = editor.selected_surfaces();
    let copy = fresh.clone();
    let mut moved = 0;
    editor.edit_named(format!("Make {id} unique"), |p| {
        p.sources.push(Source {
            id: copy.clone(),
            kind,
        });
        for sid in &selected {
            if let Some(s) = p.surface_mut(sid).filter(|s| s.source == id) {
                s.source.clone_from(&copy);
                moved += 1;
            }
        }
    });
    editor.reload_sources();
    editor.status = if moved == 0 {
        format!("{fresh}: a copy of {id} with its own settings")
    } else {
        format!(
            "{fresh}: a copy of {id}, now on {surfaces}",
            surfaces = count(moved, "surface")
        )
    };
    Some(fresh)
}

/// Takes content `id` out of the show (refused while a surface or a room view shows it).
fn remove(editor: &mut Editor, id: &str) {
    if editor.project.source_in_use(id) {
        editor.problem(format!("{id} is still used by a surface or a room view"));
        return;
    }
    let gone = id.to_string();
    editor.edit_named(format!("Remove {id} from the show"), |p| {
        p.sources.retain(|s| s.id != gone);
    });
    editor.reload_sources();
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, SourceKind};

    fn editor() -> Editor {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "poster".into(),
            kind: SourceKind::Image {
                path: "pictures/poster.png".into(),
            },
        });
        Editor::new(p, None)
    }

    #[test]
    fn settings_are_found_for_content_looks_in_the_show_and_kinds_already_made() {
        let mut e = editor();
        let left = Some("left");
        assert_eq!(
            settings_source(&e, &Tile::Source("poster".into()), left).as_deref(),
            Some("poster")
        );
        assert_eq!(
            settings_source(&e, &Tile::Source("gone".into()), left),
            None
        );
        let campfire = LOOKS.iter().position(|l| l.name == "Campfire").unwrap_or(0);
        assert_eq!(settings_source(&e, &Tile::Look(campfire), left), None);
        super::super::content::apply_tile(&mut e, &Tile::Look(campfire), "wall-left");
        assert_eq!(
            settings_source(&e, &Tile::Look(campfire), left),
            Some(LOOKS[campfire].source_id())
        );
        assert_eq!(settings_source(&e, &Tile::Look(usize::MAX), left), None);
        assert_eq!(settings_source(&e, &Tile::Card(Card::Sharp), left), None);
        assert_eq!(settings_source(&e, &Tile::White, None), None, "no surface");
    }

    #[test]
    fn a_cards_menu_puts_it_up_and_leaves_the_show_alone() {
        let mut e = editor();
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let show = e.project.clone();
        for (pick, surface) in [(Pick::Selected, Some("logo")), (Pick::Projector, None)] {
            put_card(&mut e, Card::Sharp, pick, Some("left"));
            let up = e.tool_up().cloned();
            assert_eq!(
                up.as_ref().map(|u| u.kind),
                Some(ToolKind::Card(Card::Sharp))
            );
            assert_eq!(up.and_then(|u| u.surface).as_deref(), surface);
            assert_eq!(e.project, show);
        }
    }

    #[test]
    fn a_files_folder_is_found_beside_the_show_and_content_without_a_file_has_none() {
        let e = editor();
        let folder = containing_folder(&e, "poster").unwrap_or_default();
        assert!(folder.ends_with("pictures"), "{}", folder.display());
        assert_eq!(containing_folder(&e, "grid"), None);
        assert_eq!(containing_folder(&e, "gone"), None);
    }

    #[test]
    fn a_files_folder_on_a_network_share_is_never_offered() {
        let mut e = editor();
        for share in [
            "\\\\203.0.113.9\\x\\a.png",
            "\\??\\UNC\\203.0.113.9\\x\\a.png",
            "//203.0.113.9/x/a.png",
        ] {
            let src = e.project.sources.iter_mut().find(|s| s.id == "poster");
            let Some(src) = src else {
                panic!("the demo has a poster");
            };
            src.kind = SourceKind::Image { path: share.into() };
            assert_eq!(containing_folder(&e, "poster"), None, "{share}");
        }
    }

    #[test]
    fn making_content_unique_copies_it_onto_the_selected_surfaces_in_one_step() {
        let mut e = editor();
        super::super::content::apply_tile(&mut e, &Tile::Source("poster".into()), "logo");
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let undo = e.history.undo_len();
        let copy = make_unique(&mut e, "poster").unwrap_or_default();
        assert_ne!(copy, "poster");
        assert_eq!(e.history.undo_len(), undo + 1);
        assert_eq!(
            e.project.surface("logo").map(|s| s.source.as_str()),
            Some(copy.as_str())
        );
        assert_eq!(
            e.project.source(&copy).map(|s| s.kind.clone()),
            e.project.source("poster").map(|s| s.kind.clone())
        );
        assert_eq!(make_unique(&mut e, "gone"), None);
    }

    #[test]
    fn content_is_removed_only_when_nothing_shows_it() {
        let mut e = editor();
        remove(&mut e, "grid");
        assert!(
            e.project.source("grid").is_some(),
            "the demo's wall shows it"
        );
        remove(&mut e, "poster");
        assert!(e.project.source("poster").is_none());
        e.undo();
        assert!(e.project.source("poster").is_some());
    }
}
