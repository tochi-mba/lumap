//! Content library filters, the `+ Add` menu, Light & Set up groups, media section,
//! canvas drag-and-drop, and tests.

use super::super::super::canvas::CanvasState;
use super::super::super::handles::{contains, handles, Mapping};
use super::super::super::{Editor, Selection};
use super::super::{describe, Actions, PanelState};
use super::content::{
    apply_tile, apply_tile_to_surfaces, matches_query, Filter, Tile, ADVANCED, FINE_GRID_HOVER,
    FINE_GRID_LABEL, PATTERNS, SPOUT_FOLD,
};
pub(super) use super::content_features::{draw_scope_tag, filters, more_looks_toggle};
use super::content_previews::pattern_preview;
use super::library_menu::LibraryMenu;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::{SourceKind, TestPattern, OWN_SOURCE};
use lumap_session::state::tool_stage::ToolKind;
use std::sync::Arc;

mod empty;
pub(in crate::editor) use empty::{apply_tile_on_new_surface, FULL_FRAME};

/// Tag shown on tiles targeting one surface.
pub const TAG_ONE_SURFACE: &str = "one surface";
/// Tag shown on tiles targeting the whole projector.
pub const TAG_WHOLE_PROJECTOR: &str = "whole projector";
/// Canonical shelf name for a person's own things in the Library (audit C27).
pub const OWNED_SHELF: &str = "In this show";

/// Where content made by `+ Add` goes.
pub(super) fn place_added(editor: &mut Editor, id: &str) {
    let selected = if matches!(editor.selection, Selection::Surface { .. }) {
        editor.selected_surfaces()
    } else {
        Vec::new()
    };
    editor.status = match selected.as_slice() {
        [] => format!("Added {id}: drag it onto a surface"),
        [one] => {
            apply_tile_to_surfaces(editor, &Tile::Source(id.to_string()), &selected);
            format!("Added {id} on {one}")
        }
        many => {
            let n = many.len();
            apply_tile_to_surfaces(editor, &Tile::Source(id.to_string()), &selected);
            format!("Added {id} on {n} surfaces")
        }
    };
}

/// Unified `+ Add` menu in the Library header.
pub(super) fn header_add_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    spout_sender: &str,
    actions: &mut Actions,
) {
    use lumap_core::illusion::{IllusionConfig, IllusionShape};
    use lumap_core::pet::PetConfig;
    use lumap_core::project::{ClockFace, Source};
    let before = editor.project.sources.len();
    let surface_selected = matches!(editor.selection, Selection::Surface { .. });
    let add = ui.menu_button("+ Add", |ui| {
        let goes = super::super::file_sheet::goes_where(editor);
        if ui.button("Add media…").on_hover_text(goes).clicked() {
            actions.add_media = true;
            ui.close();
        }
        ui.separator();
        if ui.button("Clock").clicked() {
            let cid = editor.fresh_id("clock");
            editor.edit(|p| {
                p.sources.push(Source {
                    id: cid.clone(),
                    kind: SourceKind::Clock {
                        face: ClockFace::Analog,
                        seconds: true,
                        hours24: true,
                        color: [1.0; 4],
                        glow: 0.0,
                        wide: false,
                    },
                });
            });
            editor.open_new_sources();
            if !surface_selected {
                editor.selection = Selection::Source(cid);
            }
            ui.close();
        }
        ui.menu_button("Generator", |ui| {
            super::super::looks::generator_menu(ui, editor);
        });
        if ui.button("Mote Pet").clicked() {
            editor.add_source(SourceKind::Pet(PetConfig::default()));
            ui.close();
        }
        if ui.button("3D Illusion").clicked() {
            let viewpoint = editor
                .project
                .viewpoints
                .first()
                .map(|v| v.id.clone())
                .unwrap_or_default();
            editor.add_source(SourceKind::Illusion(IllusionConfig {
                shape: IllusionShape::Globe,
                viewpoint,
                ..IllusionConfig::default()
            }));
            ui.close();
        }
        ui.separator();
        ui.menu_button(ADVANCED, |ui| {
            if ui.button("Add frame folder…").clicked() {
                actions.add_folder = true;
                ui.close();
            }
            if ui
                .button("Spout receiver")
                .on_hover_text("Video another app on this PC shares through Spout")
                .clicked()
            {
                editor.add_source(SourceKind::Spout {
                    sender: spout_sender.trim().to_string(),
                });
                ui.close();
            }
        });
    });
    crate::editor::ghost_overlay::Destination::Selected.point(&add.response);
    if editor.project.sources.len() > before {
        if let Some(id) = editor.project.sources.last().map(|s| s.id.clone()) {
            place_added(editor, &id);
        }
    }
}

/// Project Media's Spout row, folded away.
pub(super) fn spout_fold(ui: &mut egui::Ui, editor: &mut Editor, sender: &mut String) {
    egui::CollapsingHeader::new(SPOUT_FOLD)
        .id_salt("lumap-library-spout")
        .default_open(false)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let label = ui.label("New Spout sender");
                let w = (ui.available_width() - 12.0).clamp(90.0, 160.0);
                ui.add(egui::TextEdit::singleline(sender).desired_width(w))
                    .labelled_by(label.id)
                    .on_hover_text(
                        "The name another app (Resolume, TouchDesigner…) shares its video as",
                    );
                if ui.button("Add Spout receiver").clicked() {
                    let id = editor.add_source(SourceKind::Spout {
                        sender: sender.trim().to_string(),
                    });
                    if editor.project.source(&id).is_some() {
                        place_added(editor, &id);
                    }
                }
            });
            ui.label(
                RichText::new(
                    "This puts the picture on one surface. To draw on the whole room from \
                     TouchDesigner or a game engine, start with the kit in Interactive, Game \
                     Mode, For game developers.",
                )
                .weak()
                .small(),
            );
        });
}

pub(super) fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(6.0);
}

/// Renders the **Light** group (the lights, Last Light, Borrow a Colour, Hidden Strip Lights) and **Set up** group
/// (Grid, Colour bars, Checker, Grey ramp on the Tool stage).
pub(super) fn render_light_and_setup(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &CanvasState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let filter = state.library.filter;
    let mut shown = false;
    let mut clicked = None;

    if matches!(filter, Filter::All | Filter::Light) {
        let (s, c) = render_light_group(ui, editor, state, canvas, query, menu);
        shown |= s;
        if c.is_some() {
            clicked = c;
        }
    }
    if matches!(filter, Filter::All | Filter::SetUp) {
        let (s, c) = render_setup_group(ui, editor, state, canvas, query, menu);
        shown |= s;
        if c.is_some() {
            clicked = c;
        }
    }
    (shown, clicked)
}

fn render_light_group(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    canvas: &CanvasState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let lights = super::lights_ui::matching(query);
    let window = (state.library.filter == Filter::Light)
        .then(|| super::lights_ui::window_light(query))
        .flatten();
    let show_last_light = matches_query(
        query,
        "Last Light",
        "scenery sunset sunrise wake bedtime night glow ledges whole projector",
    );
    let show_borrow = matches_query(
        query,
        "Borrow a Colour",
        "light camera lemon colour spill flood ring boost keeps seam",
    );
    let show_strip = matches_query(
        query,
        "Hidden Strip Lights",
        "light strip shelf picture glow behind outline gap reach scenery",
    );
    let count = lights.len()
        + usize::from(window.is_some())
        + usize::from(show_last_light)
        + usize::from(show_borrow)
        + usize::from(show_strip);
    if count == 0 {
        return (false, None);
    }
    let show = [show_last_light, show_borrow, show_strip];
    let mut clicked = None;
    crate::theme::section_header(ui, &format!("Light ({count})"));
    grid(ui, |ui| {
        super::lights_ui::tiles(ui, editor, &mut state.library, menu, &mut clicked, &lights);
        if let Some(i) = window {
            window_light_tile(ui, editor, &mut state.library, menu, &mut clicked, i);
        }
        render_light_tiles(ui, editor, menu, &mut clicked, show);
    });
    let targets = super::content::targets(editor, canvas);
    super::lights_ui::library_card(ui, editor, &targets);
    if matches!(state.library.filter, Filter::All | Filter::Light) {
        super::roomview::hidden_strip_controls(ui, editor);
        super::last_light_ui::last_light_controls(ui, editor);
        super::borrow_colour_ui::borrow_colour_controls(ui, editor, state);
    }
    (true, clicked)
}

/// *Window light* among the lights: the look itself, so it is one thing wherever it is pressed.
fn window_light_tile(
    ui: &mut egui::Ui,
    editor: &Editor,
    library: &mut super::content::LibraryState,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    i: usize,
) {
    let look = &lumap_core::looks::LOOKS[i];
    let now = ui.input(|input| input.time);
    super::content::add_tagged_tile(
        ui,
        editor,
        menu,
        clicked,
        Tile::Look(i),
        look.name,
        look.blurb,
        TAG_ONE_SURFACE,
        |ctx| {
            super::content_previews::look_preview(ctx, library, i, now).map(|h| {
                let [w, tall] = h.size();
                (h.id(), (w as u32, tall as u32))
            })
        },
    );
}

fn render_light_tiles(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    [show_last_light, show_borrow, show_strip]: [bool; 3],
) {
    if show_last_light {
        super::content::add_tagged_tile(
            ui,
            editor,
            menu,
            clicked,
            Tile::LastLight,
            "Last Light",
            "A sunset to fall asleep by: it goes down at bedtime and rests last on your shelves (whole projector)",
            TAG_WHOLE_PROJECTOR,
            |ctx| Some((super::last_light_ui::tile_picture(ctx).id(), (96, 54))),
        );
    }
    if show_borrow {
        super::content::add_tagged_tile(
            ui,
            editor,
            menu,
            clicked,
            Tile::BorrowColour,
            "Borrow a Colour",
            &super::borrow_colour_ui::tile_hint(editor),
            TAG_ONE_SURFACE,
            |ctx| Some((super::borrow_colour_ui::tile_picture(ctx).id(), (96, 54))),
        );
    }
    if show_strip {
        super::content::add_tagged_tile(
            ui,
            editor,
            menu,
            clicked,
            Tile::HiddenStrip,
            "Hidden Strip Lights",
            "Soft glow spills out from behind a mapped shelf or picture (one surface)",
            TAG_ONE_SURFACE,
            |_| None,
        );
    }
}

fn render_setup_group(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    canvas: &CanvasState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let pats: Vec<(&str, TestPattern)> = PATTERNS
        .into_iter()
        .filter(|(name, _)| matches_query(query, name, "set up tool pattern calibration"))
        .collect();
    let show_fine = !editor.show_mode
        && matches_query(
            query,
            FINE_GRID_LABEL,
            "set up tool pattern calibration scan grid wall",
        );
    if pats.is_empty() && !show_fine {
        return (false, None);
    }
    let mut clicked = None;
    let total = pats.len() + usize::from(show_fine);
    crate::theme::section_header(ui, &format!("Set up ({total})"));
    grid(ui, |ui| {
        for (name, p) in pats {
            let lib = &mut state.library;
            let active = editor
                .tool_up()
                .is_some_and(|up| up.kind == ToolKind::Pattern(p));
            let r = super::content::add_tagged_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::Pattern(p),
                name,
                "Opens pixel-for-pixel on the Tool stage over the show (whole projector)",
                TAG_WHOLE_PROJECTOR,
                |ctx| Some((pattern_preview(ctx, lib, name, p).id(), (96, 54))),
            );
            if active {
                ui.painter().rect_stroke(
                    r.rect,
                    8.0,
                    Stroke::new(2.0, crate::theme::SIGNAL),
                    egui::StrokeKind::Inside,
                );
            }
        }
        if show_fine {
            let preferred = super::map::current_projector(editor, canvas);
            let target = super::room::target_projector(editor, preferred.as_deref());
            let held = match target.as_deref().and_then(|id| editor.scans.get(id)) {
                None => Some("Scan this projector first to draw a grid from its map."),
                Some(scan) if scan.wall.is_none() => {
                    Some("This scan has no flat wall map yet. Scan the wall again.")
                }
                Some(_) => None,
            };
            let active = editor
                .tool_up()
                .is_some_and(|up| up.kind == ToolKind::FineGridFromScan);
            let r = ui
                .add_enabled_ui(held.is_none(), |ui| {
                    super::content::add_tagged_tile(
                        ui,
                        editor,
                        menu,
                        &mut clicked,
                        Tile::FineGridFromScan,
                        FINE_GRID_LABEL,
                        FINE_GRID_HOVER,
                        TAG_WHOLE_PROJECTOR,
                        |_| None,
                    )
                })
                .inner;
            if let Some(why) = held {
                r.on_disabled_hover_text(why);
            } else if active {
                ui.painter().rect_stroke(
                    r.rect,
                    8.0,
                    Stroke::new(2.0, crate::theme::SIGNAL),
                    egui::StrokeKind::Inside,
                );
            }
        }
    });
    (true, clicked)
}

/// What the tile of something that works says when it is pointed at.
fn media_hint(desc: &str, live: bool) -> String {
    if live {
        format!("{desc} · Live input. Right-click for its settings.")
    } else {
        format!("{desc} · Right-click for its settings, or to remove it.")
    }
}

fn owned_media_tiles(editor: &Editor, state: &PanelState, query: &str) -> Vec<(String, bool, String)> {
    editor.project.sources.iter().filter(|s| {
        !s.id.starts_with(OWN_SOURCE)
            && !s.id.starts_with("look-")
            && (state.show_made || !lumap_core::autoshow::is_made(&s.id))
            && !matches!(s.kind, SourceKind::TestPattern { .. } | SourceKind::Solid { .. })
    }).filter_map(|s| {
        let desc = describe(&s.kind);
        matches_query(query, &s.id, &desc).then(|| {
            let live = matches!(s.kind, SourceKind::Spout { .. } | SourceKind::Camera { .. } | SourceKind::Screen(_));
            (s.id.clone(), live, desc)
        })
    }).collect()
}

/// Renders Project Media and Live input sections.
pub(super) fn render_media_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    query: &str,
    actions: &mut Actions,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let mut shown_any = false;
    let mut clicked = None;
    let media = owned_media_tiles(editor, state, query);
    let show_cam = matches_query(query, "Camera", "live input webcam video");
    let show_screen = matches_query(
        query,
        super::screens_picker::SCREEN_TILE_NAME,
        super::screens_picker::SCREEN_TILE_KEYWORDS,
    );
    if !media.is_empty() || show_cam || show_screen || query.is_empty() {
        shown_any = true;
        crate::theme::section_header(ui, OWNED_SHELF);
        if media.is_empty() {
            ui.label(
                RichText::new("Nothing of yours here yet. Drag a photo or a film from a folder onto a surface, or press Add media.")
                    .weak()
                    .small(),
            );
        }
        grid(ui, |ui| {
            for (id, live, desc) in &media {
                let frame = visible_media_frame(editor, id);
                let trouble = editor.trouble_with(id);
                let thumbs = &mut state.thumbs;
                let hint = if let Some(trouble) = &trouble {
                    format!("{desc} · {}", trouble.said())
                } else {
                    media_hint(desc, *live)
                };
                super::content::add_tile(
                    ui,
                    editor,
                    menu,
                    &mut clicked,
                    Tile::Source(id.clone()),
                    id,
                    &hint,
                    |ctx| frame.map(|f| thumbs.get(ctx, id, &f)),
                );
            }
        });
    }
    missing_media(ui, editor, &media, actions);
    if query.is_empty() || show_cam || show_screen {
        ui.horizontal(|ui| {
            let goes = super::super::file_sheet::goes_where(editor);
            if ui.button("Add media…").on_hover_text(goes).clicked() {
                actions.add_media = true;
            }
            if ui.button("Add frame folder…").clicked() {
                actions.add_folder = true;
            }
        });
        crate::theme::section_header(ui, "Live input");
        if show_cam || show_screen {
            grid(ui, |ui| {
                super::screens_picker::live_input_tiles(
                    ui,
                    editor,
                    menu,
                    &mut clicked,
                    show_cam,
                    show_screen,
                );
            });
        }
        spout_fold(ui, editor, &mut state.spout_sender);
    }
    if super::bundled_library::section(ui, editor, query) {
        shown_any = true;
    }
    (shown_any, clicked)
}

fn visible_media_frame(editor: &Editor, id: &str) -> Option<Arc<lumap_sources::Frame>> {
    let covered_screen = matches!(
        editor.project.source(id).map(|s| &s.kind),
        Some(SourceKind::Screen(_))
    ) && editor.cover_screens.is_covered(id);
    if covered_screen {
        None
    } else {
        // Pictures that take turns are seen as whichever is up.
        let up = editor.project.turn_at(id, editor.sources.time());
        crate::editor::trouble_marks::preview(editor, up.now)
    }
}

/// A row for each piece of content that cannot be shown, or whose file is gone: which, why, and
/// the way to point it at the file again.
fn missing_media(
    ui: &mut egui::Ui,
    editor: &Editor,
    media: &[(String, bool, String)],
    actions: &mut Actions,
) {
    let base = editor.base_dir();
    let now = ui.input(|input| input.time);
    for (id, live, _) in media {
        let trouble = editor.trouble_with(id);
        if trouble.is_none() && (*live || editor.sources.frame(id).is_some()) {
            continue;
        }
        let file = editor.project.source(id).and_then(|s| s.kind.path());
        // A path that is not on this computer is refused, not missing.
        let path = file
            .filter(|p| lumap_sources::local_path::is_local(p))
            .map(|p| lumap_sources::resolve(p, &base));
        let missing = path.as_ref().is_some_and(|path| {
            let key = ui.make_persistent_id(("media-file", path));
            match ui.data(|d| d.get_temp::<(f64, bool)>(key)) {
                Some((at, m)) if now - at < 2.0 => m,
                _ => {
                    let m = matches!(path.try_exists(), Ok(false));
                    ui.data_mut(|d| d.insert_temp(key, (now, m)));
                    m
                }
            }
        });
        let said = match &trouble {
            _ if missing => format!("{id}: file missing"),
            Some(trouble) => format!("{id}: {}", trouble.why),
            None => continue,
        };
        let more: Vec<String> = [
            path.map(|p| p.display().to_string()),
            trouble.map(|t| t.meanwhile()),
        ]
        .into_iter()
        .flatten()
        .collect();
        ui.push_id(id, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(said).color(crate::theme::WARNING))
                    .on_hover_text(more.join("\n"));
                if file.is_some() {
                    let relink = ui.small_button("Relink file...");
                    // The menu of a tile has the same words: this one says whose it is.
                    relink.widget_info(|| {
                        let name = format!("Relink file of {id}");
                        egui::WidgetInfo::labeled(egui::Role::Button, true, name)
                    });
                    if relink.clicked() {
                        actions.relink_source = Some(id.clone());
                    }
                }
            });
        });
    }
}

/// Outline the targets in the editor layer only.
fn show_targets(ctx: &egui::Context, editor: &Editor, canvas: &CanvasState) {
    use crate::editor::ghost_overlay::Destination;
    let Some(preview) = Destination::take(ctx) else {
        return;
    };
    if editor.show_mode
        || canvas.is_stage()
        || canvas.is_room()
        || egui::DragAndDrop::has_payload_of_type::<Tile>(ctx)
    {
        return;
    }
    let (Some(rect), Some(output)) = (
        canvas.last_rect,
        super::map::current_projector(editor, canvas),
    ) else {
        return;
    };
    if matches!(preview, Destination::Selected)
        && !matches!(editor.selection, Selection::Surface { .. })
    {
        return;
    }
    let painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::unique("library-targets"),
        ))
        .with_clip_rect(rect.intersect(ctx.content_rect()));
    let map = Mapping { rect };
    let targets = super::content::targets(editor, canvas);
    if targets.is_empty() || matches!(preview, Destination::New | Destination::Whole) {
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(2.0, crate::theme::SIGNAL),
            egui::StrokeKind::Inside,
        );
        let what = if matches!(preview, Destination::Whole) {
            "whole projector"
        } else {
            "makes a new surface over the whole picture"
        };
        Destination::caption(&painter, rect.center(), &format!("{output} · {what}"));
        return;
    }
    for id in targets {
        if let Some(s) = editor.project.surface(&id).filter(|s| s.output == output) {
            let mut bounds = egui::Rect::NOTHING;
            for (_, point) in handles(&s.warp, None) {
                bounds.extend_with(map.to_screen(point));
            }
            if bounds.is_positive() {
                Destination::caption(&painter, bounds.center(), &format!("{id} · goes here"));
            }
            crate::editor::handles_draw::draw_wireframe(
                &painter,
                &map,
                &s.warp,
                &[],
                None,
                crate::theme::SIGNAL,
            );
        }
    }
}

/// The outline of a surface of the shape `warp`, on the screen.
pub(in crate::editor) fn surface_outline(
    map: &Mapping,
    warp: &lumap_core::warp::WarpKind,
) -> Vec<egui::Pos2> {
    match warp {
        lumap_core::warp::WarpKind::Quad(_) => handles(warp, None)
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
    }
}

/// While a tile is dragged over the canvas, lights up the surface under the pointer; on release, puts it on.
pub fn canvas_drop(ctx: &egui::Context, editor: &mut Editor, canvas: &CanvasState) {
    show_targets(ctx, editor, canvas);
    if canvas.is_stage() || !egui::DragAndDrop::has_payload_of_type::<Tile>(ctx) {
        return;
    }
    let (Some(rect), Some(pos)) = (canvas.last_rect, ctx.pointer_latest_pos()) else {
        return;
    };
    if matches!(
        egui::DragAndDrop::payload::<Tile>(ctx).as_deref(),
        Some(Tile::Room(_) | Tile::Paint(_))
    ) {
        drop_whole_room_effect(ctx, editor, canvas, rect, pos);
        return;
    }
    let sid = if canvas.is_room() {
        let c = lumap_core::geom::Vec2::new(
            f64::from((pos.x - rect.min.x) / rect.width().max(1.0)),
            f64::from((pos.y - rect.min.y) / rect.height().max(1.0)),
        );
        let Some(sid) =
            crate::editor::room_canvas::surface_at_in_view(editor, &canvas.seen_from, c)
        else {
            if rect.contains(pos) {
                if let Some(out) = super::map::current_projector(editor, canvas) {
                    empty::drop_on_empty_room(ctx, editor, &out, pos);
                }
            }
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
        let Some((sid, warp)) = editor
            .project
            .surfaces_for_output(&out)
            .iter()
            .rev()
            .find(|s| {
                s.visible
                    && !lumap_session::room::whole::is_hidden_strip_source(
                        &editor.project,
                        &s.source,
                    )
                    && !lumap_core::snow_dome::is_snow_dome_source(&editor.project, &s.source)
                    && contains(&s.warp, p)
            })
            .map(|s| (s.id.clone(), s.warp.clone()))
        else {
            if rect.contains(pos) {
                empty::drop_on_empty_canvas(ctx, editor, &out, rect, p);
            }
            return;
        };
        let outline = surface_outline(&map, &warp);
        let painter = ctx
            .layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("lumap-drop-target"),
            ))
            .with_clip_rect(rect);
        painter.add(egui::Shape::closed_line(
            outline.clone(),
            Stroke::new(6.0, egui::Color32::from_black_alpha(190)),
        ));
        painter.add(egui::Shape::closed_line(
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

fn drop_whole_room_effect(
    ctx: &egui::Context,
    editor: &mut Editor,
    canvas: &CanvasState,
    rect: egui::Rect,
    pos: egui::Pos2,
) {
    if !rect.contains(pos) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("lumap-drop-target"),
    ));
    painter.rect_stroke(
        rect.shrink(2.0),
        0.0,
        Stroke::new(3.0, crate::theme::SIGNAL),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.left_top() + egui::vec2(12.0, 28.0),
        egui::Align2::LEFT_TOP,
        "WHOLE ROOM · drop to apply",
        egui::FontId::proportional(12.0),
        crate::theme::SIGNAL,
    );
    if ctx.input(|i| i.pointer.any_released()) {
        if let Some(tile) = egui::DragAndDrop::take_payload::<Tile>(ctx) {
            let preferred = super::map::current_projector(editor, canvas);
            if let Some(proj) = super::room::target_projector(editor, preferred.as_deref()) {
                let res = match *tile {
                    Tile::Room(e) => Some(super::room::apply_room_effect(editor, &proj, e)),
                    Tile::Paint(i) => Some(super::room::apply_paint_effect(editor, &proj, i)),
                    _ => None,
                };
                if let Some(Err(e)) = res {
                    editor.problem(e);
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::editor::panels::steps::content::{press_tile, targets, LibraryState};
    use lumap_core::lamps::LightShape;
    use lumap_core::looks::LOOKS;
    use lumap_core::project::{demo_project, TestPattern};

    #[test]
    fn tiles_put_looks_media_patterns_and_a_light_on_a_surface() {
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
        apply_tile(&mut e, &Tile::Light(LightShape::Lamplight), "logo");
        assert_eq!(e.project.sources.len(), before + 2, "a light of its own");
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
    fn setup_tool_tile_shows_over_running_show_and_second_click_restores_unchanged() {
        let mut e = Editor::new(demo_project(), None);
        let canvas = CanvasState::default();
        let mut lib = LibraryState::default();
        let before_project = e.project.clone();
        let before_undo = e.history.undo_len();

        press_tile(&mut e, &canvas, &mut lib, Tile::Pattern(TestPattern::Grid));
        assert!(e.scan_pattern.is_some());
        assert_eq!(e.project, before_project);
        assert_eq!(e.history.undo_len(), before_undo);

        press_tile(&mut e, &canvas, &mut lib, Tile::Pattern(TestPattern::Grid));
        assert!(e.scan_pattern.is_none());
        assert_eq!(e.project, before_project);
        assert_eq!(e.history.undo_len(), before_undo);
    }

    #[test]
    fn active_tile_is_marked_on_surface_now_and_hidden_strip_preserves_target_content() {
        let mut e = Editor::new(demo_project(), None);
        let canvas = CanvasState::default();
        let mut lib = LibraryState::default();
        e.selection = Selection::Surface {
            id: "logo".into(),
            mask: None,
        };
        let Some(orig_logo) = e.project.surface("logo").map(|s| s.source.clone()) else {
            panic!("missing logo surface");
        };
        // Press a light -> active on logo, second press restores orig_logo even after another edit.
        press_tile(
            &mut e,
            &canvas,
            &mut lib,
            Tile::Light(LightShape::Lamplight),
        );
        let (active, surf) = crate::editor::panels::steps::library_menu::active_tile_for_targets(
            &e,
            &["logo".into()],
        );
        assert_eq!(active, Some(Tile::Light(LightShape::Lamplight)));
        assert_eq!(surf.as_deref(), Some("logo"));
        e.edit(|p| p.master = 0.5);
        press_tile(
            &mut e,
            &canvas,
            &mut lib,
            Tile::Light(LightShape::Lamplight),
        );
        assert_eq!(
            e.project.surface("logo").map(|s| s.source.as_str()),
            Some(orig_logo.as_str())
        );
        assert!((e.project.master - 0.5).abs() < 1e-6);

        // Press HiddenStrip -> attaches strip without overwriting logo's source; press again removes.
        press_tile(&mut e, &canvas, &mut lib, Tile::HiddenStrip);
        assert_eq!(
            e.project.surface("logo").map(|s| s.source.as_str()),
            Some(orig_logo.as_str())
        );
        assert!(lumap_session::room::whole::hidden_strip_for_surface(&e.project, "logo").is_some());
        press_tile(&mut e, &canvas, &mut lib, Tile::HiddenStrip);
        assert!(lumap_session::room::whole::hidden_strip_for_surface(&e.project, "logo").is_none());
    }
}
