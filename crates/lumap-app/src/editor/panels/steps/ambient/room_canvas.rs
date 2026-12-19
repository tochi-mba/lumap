//! The room canvas: one projector's picture of the room, its surfaces outlined and the ambient
//! pieces on them. A click picks the piece under it (never the show's surface beneath); a
//! picked piece in a zone is dragged to move it; a widget, look or sound dragged from the chips
//! above is dropped where it should go. Clicking a chip drops it in the middle instead.

use crate::editor::state::ambient_studio::Dropped;
use crate::editor::Editor;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke};
use lumap_core::ambient::zones::Zone;
use lumap_core::geom::Vec2;
use lumap_core::project::{ClockFace, DeviceStatus, NowPlaying, SourceKind};
use lumap_core::warp::WarpKind;
use lumap_sources::soundscape::Soundscape;

/// Something on the chip row, carried while it is dragged.
#[derive(Debug, Clone)]
struct Chip {
    text: &'static str,
    dropped: Dropped,
}

/// The chips: widgets, looks and sounds.
fn chips() -> Vec<Chip> {
    let clock = |face| SourceKind::Clock {
        face,
        seconds: true,
        hours24: true,
        color: [1.0; 4],
        glow: 0.0,
        wide: face == ClockFace::Digital,
    };
    let mut all = vec![
        Chip {
            text: "Digits clock",
            dropped: Dropped::Widget(clock(ClockFace::Digital), 2.4),
        },
        Chip {
            text: "Hands clock",
            dropped: Dropped::Widget(clock(ClockFace::Analog), 1.0),
        },
        Chip {
            text: "Now playing bar",
            dropped: Dropped::Widget(SourceKind::NowPlaying(NowPlaying::default()), 3.2),
        },
        Chip {
            text: "Devices bar",
            dropped: Dropped::Widget(SourceKind::DeviceStatus(DeviceStatus::default()), 3.5),
        },
    ];
    for look in [
        "Candlelight",
        "Starfield",
        "Rain on glass",
        "Northern lights",
    ] {
        all.push(Chip {
            text: look,
            dropped: Dropped::Look(look.to_string()),
        });
    }
    for scape in Soundscape::ALL {
        all.push(Chip {
            text: scape.label(),
            dropped: Dropped::Sound(scape),
        });
    }
    all
}

/// The accessible name of a chip.
fn chip_name(text: &str) -> String {
    format!("Drop {text} on the room")
}

/// Where a zoned piece's drag started: its id, its zone then, and the surface point grabbed.
#[derive(Debug, Clone, Copy)]
struct Grab {
    zone: Zone,
    from: Vec2,
}

/// Where the Ambient workspace notes the frame it was drawn in, so the main canvas knows a
/// click there is for a piece.
fn ambient_open_id() -> egui::Id {
    egui::Id::unique("lumap-ambient-workspace-drawn")
}

/// On the main canvas while the Ambient workspace is open: a click on an ambient piece picks
/// the piece instead of the show's surface under it. `at` is the clicked point on `output`
/// (0 to 1). Returns whether the click was taken.
pub fn canvas_pick(
    ui: &egui::Ui,
    editor: &mut Editor,
    response: &egui::Response,
    at: impl Fn(Pos2) -> Vec2,
    output: &str,
) -> bool {
    let frame = ui.ctx().cumulative_frame_nr();
    let open = ui.data(|d| d.get_temp::<u64>(ambient_open_id())) == Some(frame);
    if !open || !response.clicked() {
        return false;
    }
    let Some(pos) = response.interact_pointer_pos() else {
        return false;
    };
    editor.ambient_pick(output, at(pos)).is_some()
}

/// The canvas, its chip row and its projector menu.
pub(super) fn show(ui: &mut egui::Ui, editor: &mut Editor) {
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(ambient_open_id(), frame));
    let outputs: Vec<(String, u32, u32)> = editor
        .project
        .outputs
        .iter()
        .filter(|o| editor.project.surfaces.iter().any(|s| s.output == o.id))
        .map(|o| (o.id.clone(), o.width.max(1), o.height.max(1)))
        .collect();
    if outputs.is_empty() {
        crate::theme::empty_state(
            ui,
            "No surface to put pieces on",
            "Map a surface first, or pick an atmosphere: it makes one.",
        );
        return;
    }
    let which = egui::Id::unique("lumap-room-canvas-output");
    let picked_output = editor
        .ambient_picked()
        .and_then(|p| editor.project.surface(&p.surface))
        .map(|s| s.output.clone());
    let mut output = ui
        .data(|d| d.get_temp::<String>(which))
        .filter(|o| outputs.iter().any(|(id, ..)| id == o))
        .or(picked_output)
        .unwrap_or_else(|| outputs[0].0.clone());
    if outputs.len() > 1 {
        ui.horizontal(|ui| {
            let label = ui.label(RichText::new("Projector").weak().small());
            egui::ComboBox::from_id_salt("lumap-room-canvas-projector")
                .selected_text(&output)
                .show_ui(ui, |ui| {
                    for (id, ..) in &outputs {
                        ui.selectable_value(&mut output, id.clone(), id);
                    }
                })
                .response
                .labelled_by(label.id);
        });
    }
    ui.data_mut(|d| d.insert_temp(which, output.clone()));
    let (w, h) = outputs
        .iter()
        .find(|(id, ..)| *id == output)
        .map_or((16, 9), |(_, w, h)| (*w, *h));
    chip_row(ui, editor, &output);
    canvas(ui, editor, &output, w as f32 / h as f32);
}

/// The chips to drag onto the canvas; a click drops one in the middle of the picture.
fn chip_row(ui: &mut egui::Ui, editor: &mut Editor, output: &str) {
    let mut clicked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for chip in chips() {
            let name = chip_name(chip.text);
            // One widget that senses both: `dnd_drag_source` lays a drag-only area over its
            // button, and egui gives a press on a drag-only widget on top to the drag, so a
            // click on the chip never clicked.
            let r = ui
                .add(
                    egui::Button::new(RichText::new(chip.text).small())
                        .sense(Sense::click_and_drag()),
                )
                .on_hover_text("Drag it onto the room below, or click to drop it in the middle.");
            r.dnd_set_drag_payload(chip.clone());
            if r.dragged() {
                // The chip's name follows the pointer while it is carried.
                if let Some(at) = ui.ctx().pointer_interact_pos() {
                    ui.ctx()
                        .layer_painter(egui::LayerId::new(
                            egui::Order::Tooltip,
                            egui::Id::unique(("lumap-room-chip-carried", chip.text)),
                        ))
                        .text(
                            at + egui::vec2(10.0, 4.0),
                            egui::Align2::LEFT_TOP,
                            chip.text,
                            egui::FontId::proportional(11.0),
                            crate::theme::SIGNAL,
                        );
                }
            }
            r.widget_info(move || {
                egui::WidgetInfo::labeled(egui::Role::Button, true, name.clone())
            });
            if r.clicked() {
                clicked = Some(chip.dropped.clone());
            }
        }
    });
    if let Some(dropped) = clicked {
        // In the middle of the picked piece's surface, or of the picture.
        let at = editor
            .ambient_picked()
            .and_then(|p| editor.project.surface(&p.surface))
            .filter(|s| s.output == output)
            .map_or(Vec2::new(0.5, 0.5), |s| {
                s.warp.uv_to_output(Vec2::new(0.5, 0.5))
            });
        drop_here(editor, output, at, dropped);
    }
}

fn drop_here(editor: &mut Editor, output: &str, at: Vec2, dropped: Dropped) {
    if let Err(why) = editor.ambient_drop(output, at, dropped) {
        editor.status = why;
    }
}

/// Screen point to the output's 0 to 1.
fn to_norm(rect: Rect, p: Pos2) -> Vec2 {
    Vec2::new(
        f64::from((p.x - rect.min.x) / rect.width().max(1.0)),
        f64::from((p.y - rect.min.y) / rect.height().max(1.0)),
    )
}

/// The output's 0 to 1 to a screen point.
fn to_screen(rect: Rect, v: Vec2) -> Pos2 {
    Pos2::new(
        rect.min.x + v.x as f32 * rect.width(),
        rect.min.y + v.y as f32 * rect.height(),
    )
}

/// The edge of a warp, as screen points.
fn outline(rect: Rect, warp: &WarpKind) -> Vec<Pos2> {
    const ALONG: usize = 6;
    let mut pts = Vec::with_capacity(ALONG * 4);
    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)];
    for pair in corners.windows(2) {
        let ((u0, v0), (u1, v1)) = (pair[0], pair[1]);
        for k in 0..ALONG {
            let t = k as f64 / ALONG as f64;
            let uv = Vec2::new(u0 + (u1 - u0) * t, v0 + (v1 - v0) * t);
            pts.push(to_screen(rect, warp.uv_to_output(uv)));
        }
    }
    pts
}

fn canvas(ui: &mut egui::Ui, editor: &mut Editor, output: &str, aspect: f32) {
    let width = ui.available_width().max(60.0);
    let height = (width / aspect.max(0.1)).clamp(70.0, 240.0);
    let width = (height * aspect).min(width);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, height), Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Room canvas"));
    let response = crate::editor::panels::with_term_description(response, "Pieces on your wall");
    paint(ui, editor, output, rect);

    let at = |p: Pos2| to_norm(rect, p);
    if let (Some(chip), Some(pos)) = (
        response.dnd_release_payload::<Chip>(),
        ui.ctx().pointer_interact_pos(),
    ) {
        drop_here(editor, output, at(pos), chip.dropped.clone());
        return;
    }
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            editor.ambient_pick(output, at(pos));
        }
    }
    // A right-click picks the piece under it too, and opens that piece's menu.
    if response.secondary_clicked() {
        if let Some(pos) = response.interact_pointer_pos().or(response.hover_pos()) {
            editor.ambient_pick(output, at(pos));
        }
    }
    if let Some(id) = editor.ambient_selected.clone() {
        super::piece_menu::attach(&response, editor, &id);
    }
    drag_zone(ui, editor, output, &response, rect);
}

/// Moves the picked piece's zone with the pointer, as one undo step for the whole drag.
fn drag_zone(
    ui: &egui::Ui,
    editor: &mut Editor,
    output: &str,
    response: &egui::Response,
    rect: Rect,
) {
    let key = egui::Id::unique("lumap-room-canvas-grab");
    let surface_uv = |editor: &Editor, id: &str, pos: Pos2| {
        let piece = editor.project.ambient.piece(id)?;
        let s = editor.project.surface(&piece.surface)?;
        s.warp.output_to_uv(to_norm(rect, pos))
    };
    if response.drag_started() {
        let pos = response.interact_pointer_pos();
        let grabbed = pos.and_then(|p| {
            let picked = editor.ambient_pick(output, to_norm(rect, p))?;
            let zone = editor.project.ambient.piece(&picked)?.zone?;
            Some(Grab {
                zone,
                from: surface_uv(editor, &picked, p)?,
            })
        });
        ui.data_mut(|d| match grabbed {
            Some(g) => {
                d.insert_temp(key, g);
            }
            None => d.remove::<Grab>(key),
        });
    }
    let Some(grab) = ui.data(|d| d.get_temp::<Grab>(key)) else {
        return;
    };
    let Some(id) = editor.ambient_selected.clone() else {
        return;
    };
    if response.dragged() {
        if let Some(now) = response
            .interact_pointer_pos()
            .and_then(|p| surface_uv(editor, &id, p))
        {
            let z = grab.zone;
            let moved = Zone::new(
                z.x + now.x - grab.from.x,
                z.y + now.y - grab.from.y,
                z.w,
                z.h,
            );
            editor.ambient_set_zone(&id, Some(moved), false);
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Grab>(key));
        editor.commit();
        editor.keep_room_ambient();
    }
}

fn paint(ui: &egui::Ui, editor: &Editor, output: &str, rect: Rect) {
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, crate::theme::INK);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );
    let p = &editor.project;
    for s in p.surfaces.iter().filter(|s| s.output == output) {
        painter.add(egui::Shape::closed_line(
            outline(rect, &s.warp),
            Stroke::new(1.0, crate::theme::MUTED),
        ));
    }
    let picked = editor.ambient_selected.as_deref();
    for piece in &p.ambient.pieces {
        let Some(s) = p.surface(&piece.surface).filter(|s| s.output == output) else {
            continue;
        };
        let warp = piece
            .zone
            .map_or_else(|| s.warp.clone(), |z| z.warp(&s.warp));
        let chosen = picked == Some(piece.id.as_str());
        let (fill, edge) = if chosen {
            (
                crate::theme::SIGNAL.gamma_multiply(0.35),
                crate::theme::SIGNAL,
            )
        } else if piece.visible {
            (Color32::from_white_alpha(18), crate::theme::TEXT)
        } else {
            (Color32::TRANSPARENT, crate::theme::LINE)
        };
        let pts = outline(rect, &warp);
        painter.add(egui::Shape::convex_polygon(
            pts,
            fill,
            Stroke::new(1.0, edge),
        ));
        painter.text(
            to_screen(rect, warp.uv_to_output(Vec2::new(0.5, 0.5))),
            egui::Align2::CENTER_CENTER,
            &piece.id,
            egui::FontId::proportional(10.0),
            if chosen {
                crate::theme::TEXT
            } else {
                crate::theme::MUTED
            },
        );
    }
}
