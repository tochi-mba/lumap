//! What is on the screen while files are dragged over lumap, and the question about several.

use super::super::file_drop::Ask;
use super::super::handles::Mapping;
use super::super::{Editor, Selection};
use super::steps::content_drop::surface_outline;
use eframe::egui::{self, Color32, Pos2, RichText, Stroke};
use lumap_core::project::turns::TURN_SECONDS;
use lumap_core::words::count;
use lumap_session::state::dropped::{Place, Several};
use std::path::Path;

/// The button that lets several files take turns in one place.
pub const ONE_AFTER_ANOTHER: &str = "One after another";
/// The menu entry that puts what was copied in another program into the show.
pub const PASTE: &str = "Paste a picture or files";
/// The button that gives each file a surface.
pub const ONE_ON_EACH: &str = "One on each surface";
/// The button that adds none of them, and what Escape does.
pub const CANCEL_FILES: &str = "Add none of them";

/// Lights up `warp`, drawn in `map`: the surface files would go on.
pub fn light_up(painter: &egui::Painter, map: &Mapping, warp: &lumap_core::warp::WarpKind) {
    let outline = surface_outline(map, warp);
    for (width, colour) in [
        (6.0, Color32::from_black_alpha(190)),
        (3.0, crate::theme::SIGNAL),
    ] {
        painter.add(egui::Shape::closed_line(
            outline.clone(),
            Stroke::new(width, colour),
        ));
    }
}

/// The overlay while files are over the editor: `says` beside the pointer at `pos`, or in the
/// middle while nobody knows where the pointer is. `light` draws the place under it.
pub fn overlay(
    ctx: &egui::Context,
    says: &str,
    pos: Option<Pos2>,
    light: impl FnOnce(&egui::Painter),
) {
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("drop-overlay"),
    ));
    let screen = ctx.content_rect();
    painter.rect_filled(screen, 0.0, Color32::from_black_alpha(90));
    light(&painter);
    let size = if pos.is_some() { 15.0 } else { 24.0 };
    let galley = painter.layout(
        says.to_owned(),
        egui::FontId::new(size, crate::theme::strong_family()),
        crate::theme::TEXT,
        (screen.width() - 48.0).clamp(80.0, 520.0),
    );
    // Above the pointer: the system draws the dragged file under it.
    let at = pos.map_or(screen.center() - galley.size() / 2.0, |p| {
        Pos2::new(p.x - galley.size().x / 2.0, p.y - galley.size().y - 28.0)
    });
    let room = screen.shrink(12.0);
    let at = at.min(room.max - galley.size()).max(room.min);
    let words = egui::Rect::from_min_size(at, galley.size());
    painter.rect_filled(words.expand2(egui::vec2(10.0, 6.0)), 6.0, crate::theme::INK);
    painter.galley(at, galley, crate::theme::TEXT);
}

fn short(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// Asks what several files should do. The answer puts them into the show.
pub fn ask(ctx: &egui::Context, editor: &mut Editor, asked: &mut Option<Ask>) {
    let Some(Ask {
        files,
        place,
        films,
    }) = asked.as_ref()
    else {
        return;
    };
    let screen = ctx.content_rect();
    let max_w = (screen.width() - 48.0).clamp(280.0, 460.0);
    let each = editor.one_on_each(place);
    let mut answer = None;
    let mut leave = false;
    let modal = egui::Modal::new(egui::Id::unique("lumap-several-files"))
        .frame(crate::theme::modal_frame())
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            ui.heading(format!("Add {}", count(files.len(), "file")));
            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height((screen.height() - 220.0).max(80.0))
                .show(ui, |ui| {
                    let first = crate::theme::primary_button(ui, ONE_AFTER_ANOTHER);
                    if ui.memory(|m| m.focused().is_none()) {
                        first.request_focus();
                    }
                    if first.clicked() {
                        answer = Some(Several::OneAfterAnother);
                    }
                    ui.label(format!(
                        "They take turns {}, {TURN_SECONDS:.0} seconds each, and change softly.",
                        editor.would_go(place)
                    ));
                    ui.add_space(10.0);
                    let enough = each.len() > 1;
                    let button = ui
                        .add_enabled(enough, egui::Button::new(ONE_ON_EACH))
                        .on_disabled_hover_text(too_few(&each));
                    if button.clicked() {
                        answer = Some(Several::OneOnEach);
                    }
                    if enough {
                        for (file, surface) in files.iter().zip(&each) {
                            ui.add(
                                egui::Label::new(format!("{} on {surface}", short(file)))
                                    .truncate(),
                            );
                        }
                        let rest = files.len().saturating_sub(each.len());
                        if rest > 0 {
                            ui.label(format!("{} into the Library", count(rest, "other file")));
                        }
                    } else {
                        ui.label(too_few(&each));
                    }
                    if !films.is_empty() {
                        ui.add_space(10.0);
                    }
                    for says in films {
                        ui.label(says);
                    }
                });
            ui.add_space(8.0);
            ui.label(
                RichText::new("What a surface shows now stays in the Library. Undo puts it back.")
                    .weak()
                    .small(),
            );
            ui.add_space(6.0);
            leave = ui.button(CANCEL_FILES).clicked();
        });
    leave |= answer.is_none() && modal.should_close();
    if let Some(how) = answer {
        if let Some(Ask { files, place, .. }) = asked.take() {
            editor.put_files(&files, &place, how);
        }
    } else if leave {
        *asked = None;
    }
}

/// The button that puts a film's sound into the show's music.
pub const ADD_SOUND: &str = "Add the film's sound to the show's music";
/// The button that puts the card about films away, as a screen reader hears it.
pub const DISMISS_FILM: &str = "Dismiss what lumap says about the new film";

/// A press on the card about films.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilmPress {
    /// Their sound joins the music.
    AddSound,
    /// The card goes.
    Close,
}

/// The card that `says` what films lose, a sentence each, and offers their `sound` for the
/// music. It stands above the messages in the corner when there are any (`over_toasts`).
pub fn film_card(
    ctx: &egui::Context,
    says: &[&str],
    sound: bool,
    over_toasts: bool,
) -> Option<FilmPress> {
    const NAMED: usize = 3;
    let screen = ctx.content_rect();
    let toasts = ctx.memory(|m| m.area_rect(egui::Id::unique("lumap-toasts")));
    let up = toasts
        .filter(|_| over_toasts)
        .map_or(40.0, |r| screen.bottom() - r.top() + 6.0);
    let mut press = None;
    egui::Area::new(egui::Id::unique("lumap-film-card"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -up))
        .show(ctx, |ui| {
            ui.set_max_width((screen.width() - 32.0).clamp(220.0, 400.0));
            crate::theme::toast_frame(false).show(ui, |ui| {
                for line in says.iter().take(NAMED) {
                    ui.add(egui::Label::new(*line).wrap());
                }
                let more = says.len().saturating_sub(NAMED);
                if more > 0 {
                    ui.label(format!("And {}.", count(more, "more film")));
                }
                ui.horizontal_wrapped(|ui| {
                    if sound
                        && crate::theme::primary_button(ui, ADD_SOUND)
                            .on_hover_text(
                                "Puts it at the end of the show's music, in Perform. It plays \
                                 when the music plays, not each time the film shows.",
                            )
                            .clicked()
                    {
                        press = Some(FilmPress::AddSound);
                    }
                    if crate::theme::named(ui.button("Dismiss"), DISMISS_FILM).clicked() {
                        press = Some(FilmPress::Close);
                    }
                });
            });
        });
    press
}

/// Why the files cannot each have a surface.
fn too_few(each: &[String]) -> &'static str {
    if each.is_empty() {
        "There is no surface on this projector yet."
    } else {
        "This projector shows only one surface."
    }
}

/// The hover text of a button that adds files: which surface they go on.
pub fn goes_where(editor: &Editor) -> String {
    let where_to = editor.would_go(&Place::Selected);
    let why = match &editor.selection {
        Selection::Surface { .. } => ", which is selected",
        Selection::Output(_) => "",
        Selection::None | Selection::Source(_) => ". Select a surface first to put it there",
    };
    format!("Photos and films from this computer. They go {where_to}{why}.")
}
