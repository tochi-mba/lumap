//! Content library filters, the `+ Add` menu, Light & Set up groups, media section,
//! canvas drag-and-drop, and tests.

use super::super::super::canvas::CanvasState;
use super::super::super::handles::{contains, handles, Mapping};
use super::super::super::{Editor, Selection};
use super::super::{describe, Actions, PanelState};
use super::content::{
    apply_tile, apply_tile_to_surfaces, matches_query, Filter, Tile, ADVANCED, FEWER_LOOKS,
    MORE_LOOKS, PATTERNS, SOLID_PRESETS, SPOUT_FOLD,
};
use super::content_previews::pattern_preview;
use super::library_menu::LibraryMenu;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::project::{SourceKind, TestPattern, OWN_SOURCE};
use lumap_sources::last_light_src::{is_last_light_source, LastLightParams};
use lumap_sources::solid_soft::{
    SolidLightSettings, MAX_SOFT_EDGE_PCT, MAX_WARMTH_K, MIN_SOFT_EDGE_PCT, MIN_WARMTH_K,
};
use std::sync::Arc;

/// Tag shown on tiles targeting one surface.
pub const TAG_ONE_SURFACE: &str = "one surface";
/// Tag shown on tiles targeting the whole projector.
pub const TAG_WHOLE_PROJECTOR: &str = "whole projector";

pub(super) fn filters(ui: &mut egui::Ui, filter: &mut Filter) {
    ui.horizontal_wrapped(|ui| {
        for (which, text) in [
            (Filter::All, "All"),
            (Filter::Looks, "Looks"),
            (Filter::Widgets, "Widgets"),
            (Filter::RoomEffects, "Room FX"),
            (Filter::Creatures3d, "Creatures & 3D"),
            (Filter::Media, "Project Media"),
            (Filter::Light, "Light"),
            (Filter::SetUp, "Set up"),
        ] {
            if crate::theme::choice(ui, *filter == which, text).clicked() {
                *filter = which;
            }
        }
    });
}

/// The All view's fold: `n` more looks in the categories `names`, shown or hidden.
pub(super) fn more_looks_toggle(ui: &mut egui::Ui, more: &mut bool, n: usize, names: &str) {
    let (label, hint) = if *more {
        (
            FEWER_LOOKS,
            "Only the first category, as the library opens".to_string(),
        )
    } else {
        (MORE_LOOKS, format!("{n} more looks: {names}"))
    };
    if ui.button(label).on_hover_text(hint).clicked() {
        *more = !*more;
    }
    ui.add_space(6.0);
}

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
        if ui.button("Add media…").clicked() {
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
        });
}

pub(super) fn grid(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
        add(ui);
    });
    ui.add_space(6.0);
}

/// Renders the small `"one surface"` or `"whole projector"` scope tag on a library tile.
pub(super) fn draw_scope_tag(ui: &egui::Ui, r: &egui::Response, tag: &str) {
    if !ui.is_rect_visible(r.rect) {
        return;
    }
    let painter = ui.painter_at(r.rect);
    let font = egui::FontId::proportional(9.5);
    let galley = painter.layout_no_wrap(tag.to_string(), font, crate::theme::MUTED);
    let pad = egui::vec2(5.0, 2.0);
    let pill =
        egui::Rect::from_min_size(r.rect.min + egui::vec2(6.0, 6.0), galley.size() + pad * 2.0);
    painter.rect_filled(
        pill,
        egui::CornerRadius::same(4),
        egui::Color32::from_black_alpha(195),
    );
    painter.galley(pill.min + pad, galley, crate::theme::MUTED);
}

/// Renders the **Light** group (White, soft-edged warm solids, Last Light) and **Set up** group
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
        let (s, c) = render_light_group(ui, editor, state, query, menu);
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
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let show_white = matches_query(query, "White", "light solid soft edge warmth white");
    let presets: Vec<_> = SOLID_PRESETS
        .iter()
        .enumerate()
        .filter(|(_, (name, blurb, ..))| {
            matches_query(query, name, &format!("light solid {blurb}"))
        })
        .collect();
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
    let count = usize::from(show_white)
        + presets.len()
        + usize::from(show_last_light)
        + usize::from(show_borrow);
    if count == 0 {
        return (false, None);
    }
    let mut clicked = None;
    crate::theme::section_header(ui, &format!("Light ({count})"));
    grid(ui, |ui| {
        if show_white {
            super::content::add_tagged_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::White,
                "White",
                "Soft-edged warm white light (one surface)",
                TAG_ONE_SURFACE,
                |_| None,
            );
        }
        for (i, (name, blurb, ..)) in presets {
            super::content::add_tagged_tile(
                ui,
                editor,
                menu,
                &mut clicked,
                Tile::SolidLight(i),
                name,
                &format!("{blurb} ({TAG_ONE_SURFACE})"),
                TAG_ONE_SURFACE,
                |_| None,
            );
        }
        if show_last_light {
            super::content::add_tagged_tile(
                ui, editor, menu, &mut clicked, Tile::LastLight, "Last Light",
                "Sunset climbs your scanned ledges and runs backwards to wake you (whole projector)",
                TAG_WHOLE_PROJECTOR, |_| None,
            );
        }
        if show_borrow {
            super::content::add_tagged_tile(
                ui, editor, menu, &mut clicked, Tile::BorrowColour, "Borrow a Colour",
                "Hold a colourful object in the waiting ring or Phone Remote to flood the room (one surface)",
                TAG_ONE_SURFACE, |_| None,
            );
        }
    });
    if state.library.filter == Filter::Light {
        solid_light_controls(ui, editor);
        last_light_controls(ui, editor);
        super::borrow_colour_ui::borrow_colour_controls(ui, editor);
    }
    (true, clicked)
}

fn render_setup_group(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    _canvas: &CanvasState,
    query: &str,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>) {
    let pats: Vec<(&str, TestPattern)> = PATTERNS
        .into_iter()
        .filter(|(name, _)| matches_query(query, name, "set up tool pattern calibration"))
        .collect();
    if pats.is_empty() {
        return (false, None);
    }
    let mut clicked = None;
    crate::theme::section_header(ui, &format!("Set up ({})", pats.len()));
    grid(ui, |ui| {
        for (name, p) in pats {
            let lib = &mut state.library;
            let active = lib.active_tool.as_ref().is_some_and(|t| t.pattern == p)
                && editor.scan_pattern.is_some();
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
    });
    (true, clicked)
}

fn solid_light_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let sid = match &editor.selection {
        Selection::Surface { id, .. } => editor
            .project
            .surface(id)
            .map(|s| s.source.clone())
            .filter(|src_id| {
                !is_last_light_source(&editor.project, src_id)
                    && editor
                        .project
                        .source(src_id)
                        .is_some_and(|s| matches!(s.kind, SourceKind::Solid { .. }))
            }),
        _ => None,
    };
    let Some(source_id) = sid else {
        return;
    };
    let current =
        SolidLightSettings::read_from_project(&editor.project, &source_id).unwrap_or_default();
    let mut warmth = current.warmth_k;
    let mut soft = current.soft_edge_pct;
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(
            RichText::new(format!("Light settings ({source_id})"))
                .small()
                .strong(),
        );
        let wr = ui
            .add(egui::Slider::new(&mut warmth, MIN_WARMTH_K..=MAX_WARMTH_K).text("Warmth (K)"))
            .on_hover_text("1800 K candle amber to 6500 K neutral daylight");
        let sr = ui
            .add(
                egui::Slider::new(&mut soft, MIN_SOFT_EDGE_PCT..=MAX_SOFT_EDGE_PCT)
                    .text("Soft edge (%)"),
            )
            .on_hover_text("Feathers smoothly to #000000 before reaching the edge");
        if wr.changed() || sr.changed() {
            let next = SolidLightSettings {
                warmth_k: warmth,
                soft_edge_pct: soft,
            };
            editor.edit_named("Adjust Light solid", |p| {
                SolidLightSettings::write_to_project(p, &source_id, next);
            });
            editor.sources.sync(&editor.project);
        }
        crate::editor::panels::finish_drag(editor, &wr);
        crate::editor::panels::finish_drag(editor, &sr);
    });
    ui.add_space(4.0);
}

fn last_light_controls(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut params = LastLightParams::from_project(&editor.project);
    let mut changed = false;
    let mut done_drag = false;
    crate::theme::card_frame().show(ui, |ui| {
        ui.label(RichText::new("Last Light settings").small().strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Bedtime");
            for (is_real, text) in [(false, "Clock"), (true, "Real sunset")] {
                if crate::theme::choice(ui, params.real_sunset == is_real, text).clicked() {
                    params.real_sunset = is_real;
                    changed = true;
                }
            }
        });
        if !params.real_sunset {
            changed |= edit_hhmm(
                ui,
                "Bed ",
                &mut params.bedtime_hour,
                &mut params.bedtime_minute,
            );
        }
        let mut takes = params.takes_minutes as i32;
        let tr = ui
            .add(egui::Slider::new(&mut takes, 5..=90).text("Takes (min)"))
            .on_hover_text(
                "How many minutes sunset takes to climb from the floor onto upper ledges.",
            );
        if tr.changed() {
            params.takes_minutes = takes.clamp(5, 90) as u32;
            changed = true;
        }
        done_drag |= tr.drag_stopped() || tr.lost_focus();
        let mut wake_on = params.wake_me.is_some();
        if crate::theme::toggle(ui, &mut wake_on, "Wake me").changed() {
            params.wake_me = wake_on.then_some((7, 0));
            changed = true;
        }
        if let Some((mut wh, mut wm)) = params.wake_me {
            if edit_hhmm(ui, "Wake ", &mut wh, &mut wm) {
                params.wake_me = Some((wh, wm));
                changed = true;
            }
        }
        let gr = ui
            .add(egui::Slider::new(&mut params.night_glow_pct, 0.0..=15.0).text("Night glow (%)"))
            .on_hover_text("Low warm amber glow (up to 15%) near the floor overnight.");
        if gr.changed() {
            changed = true;
        }
        done_drag |= gr.drag_stopped() || gr.lost_focus();
    });
    if changed {
        editor.edit_named("Edit Last Light settings", |p| params.write_to_project(p));
        editor.sources.sync(&editor.project);
    }
    if done_drag {
        editor.commit();
    }
    ui.add_space(4.0);
}

fn edit_hhmm(ui: &mut egui::Ui, prefix: &str, hour: &mut u8, minute: &mut u8) -> bool {
    let (mut h, mut m) = (i32::from(*hour), i32::from(*minute));
    let mut changed = false;
    ui.horizontal(|ui| {
        let lbl = ui.label(prefix.trim());
        let hr = ui
            .add(egui::DragValue::new(&mut h).range(0..=23))
            .labelled_by(lbl.id)
            .on_hover_text("Hour (0 to 23)");
        if hr.changed() {
            *hour = h.clamp(0, 23) as u8;
            changed = true;
        }
        let mr = ui
            .add(egui::DragValue::new(&mut m).range(0..=59).prefix(":"))
            .labelled_by(lbl.id)
            .on_hover_text("Minute (0 to 59)");
        if mr.changed() {
            *minute = m.clamp(0, 59) as u8;
            changed = true;
        }
    });
    changed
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
    let media: Vec<(String, bool, String)> = editor
        .project
        .sources
        .iter()
        .filter(|s| {
            !s.id.starts_with(OWN_SOURCE)
                && !s.id.starts_with("look-")
                && (state.show_made || !lumap_core::autoshow::is_made(&s.id))
                && !matches!(
                    s.kind,
                    SourceKind::TestPattern { .. } | SourceKind::Solid { .. }
                )
        })
        .filter_map(|s| {
            let desc = describe(&s.kind);
            matches_query(query, &s.id, &desc).then(|| {
                (
                    s.id.clone(),
                    matches!(
                        s.kind,
                        SourceKind::Spout { .. }
                            | SourceKind::Camera { .. }
                            | SourceKind::Screen(_)
                    ),
                    desc,
                )
            })
        })
        .collect();
    let show_cam = matches_query(query, "Camera", "live input webcam video");
    let show_screen = matches_query(
        query,
        super::screens_picker::SCREEN_TILE_NAME,
        super::screens_picker::SCREEN_TILE_KEYWORDS,
    );
    if !media.is_empty() || show_cam || show_screen || query.is_empty() {
        shown_any = true;
        crate::theme::section_header(ui, "In this show");
        if media.is_empty() {
            ui.label(
                RichText::new("No user media yet. Use + Add or drop video/images onto the window.")
                    .weak()
                    .small(),
            );
        }
        grid(ui, |ui| {
            for (id, live, desc) in &media {
                let frame = visible_media_frame(editor, id);
                let thumbs = &mut state.thumbs;
                let hint = if *live {
                    format!("{desc} · Live input. Right-click for its settings.")
                } else {
                    format!("{desc} · Right-click for its settings, or to remove it.")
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
    if matches!(state.library.filter, Filter::Media) {
        missing_media(ui, editor, &media, actions);
    }
    if query.is_empty() || show_cam || show_screen {
        ui.horizontal(|ui| {
            if ui.button("Add media…").clicked() {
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
        editor.sources.frame(id).cloned()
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
        let missing = match ui.data(|d| d.get_temp::<(f64, bool)>(key)) {
            Some((at, m)) if now - at < 2.0 => m,
            _ => {
                let m = matches!(path.try_exists(), Ok(false));
                ui.data_mut(|d| d.insert_temp(key, (now, m)));
                m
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
            "new surface"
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

fn surface_outline(map: &Mapping, warp: &lumap_core::warp::WarpKind) -> Vec<egui::Pos2> {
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
            .find(|s| s.visible && contains(&s.warp, p))
            .map(|s| (s.id.clone(), s.warp.clone()))
        else {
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
    use lumap_core::looks::LOOKS;
    use lumap_core::project::{demo_project, TestPattern};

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
    fn light_white_tile_sets_default_3000k_warmth_and_15pct_soft_edge() {
        let mut e = Editor::new(demo_project(), None);
        apply_tile(&mut e, &Tile::White, "logo");
        let Some(logo) = e.project.surface("logo") else {
            panic!("missing logo surface");
        };
        let src_id = logo.source.clone();
        let Some(settings) = SolidLightSettings::read_from_project(&e.project, &src_id) else {
            panic!("missing SolidLightSettings for white light");
        };
        assert!((settings.warmth_k - 3000.0).abs() < 1e-4);
        assert!((settings.soft_edge_pct - 15.0).abs() < 1e-4);
    }
}
