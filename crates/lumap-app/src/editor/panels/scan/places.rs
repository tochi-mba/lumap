//! "Review surface positions": after a room is scanned again, what the new scan would do to
//! every surface, by name, before anything is changed. A match lumap is not sure of is asked
//! with both pictures; what cannot be matched stays where it is and says why.

use super::texture;
use crate::editor::scan::ScanSession;
use crate::editor::Editor;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::geom::Vec2;
use lumap_session::scan::rematch::{RematchPlan, SurfaceAction};
use lumap_session::scan::session::viewpoints_left;
use lumap_session::scan::ScanData;

/// The answer that the thing found is the one the surface is on.
pub(crate) const YES: &str = "Yes, move it";
/// The answer that it is another one.
pub(crate) const NO: &str = "No, leave it where it is";
/// Turns off, with the scan, the surfaces whose thing was not found.
pub(crate) const TURN_OFF: &str = "Turn off what was not found";
/// Takes the scan in and moves the surfaces.
pub(crate) const USE: &str = "Use new places";
/// Takes the scan in and leaves every surface where it is.
pub(crate) const KEEP_PLACES: &str = "Keep the old places";
/// Puts the new scan away.
pub(crate) const KEEP_SCAN: &str = "Keep the old scan";

/// Said while a show runs, when a new scan cannot go in.
pub(crate) const SHOW_ON: &str =
    "A show is running, so the new scan waits here. Choose when the show is over.";
/// Said while the comparison runs.
pub(crate) const COMPARING: &str =
    "Comparing the new scan with the one before, to see where each surface goes.";
/// Takes an answer back.
pub(crate) const CHANGE: &str = "Change answer";
/// Said while the show the scan is for is not the one that is open.
pub(crate) const ELSEWHERE: &str =
    "This scan waits for the show it was made in. Open that show again to go on with it. If you \
     saved the show under a new name, press Keep the old scan and scan again.";
/// What the two kinds of outline mean, while something is asked.
pub(crate) const DASHED: &str =
    "Dashed: where a surface goes if you say yes. Until then it is where the solid line is.";
/// Said while a question is open.
const ANSWER_FIRST: &str = "Answer each question above first.";
/// What to do with the surfaces that stay.
const BY_HAND: &str = "Outlined in amber: they no longer lie on their thing if the projector \
     moved. Afterwards, drag each one to where it belongs in Design.";

/// What was pressed for one projector.
enum Pressed {
    Answer { surface: String, yes: bool },
    AskAgain(String),
    TurnOff(bool),
}

/// The scan's photo with the outline of the thing asked about on it.
fn match_photo(
    ui: &mut egui::Ui,
    (label, about): (&str, &str),
    scan: &ScanData,
    quad: Option<[Vec2; 4]>,
) {
    let key = ui.scope_id().with((label, &scan.folder, &scan.projector));
    let cached = ui.data(|d| d.get_temp::<egui::TextureHandle>(key));
    let image = cached.unwrap_or_else(|| {
        let handle = texture(
            ui.ctx(),
            label,
            &scan.camera_photo(),
            egui::TextureOptions::LINEAR,
        );
        ui.data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
    });
    ui.vertical(|ui| {
        ui.label(label);
        let size = image.size_vec2();
        let photo = egui::Image::new((image.id(), size * (170.0 / size.x.max(size.y))));
        let outlined = if quad.is_some() { ", outlined" } else { "" };
        let rect = ui
            .add(photo.alt_text(format!("{label}: what {about} is on{outlined}")))
            .rect;
        if let Some(points) = quad {
            let outline =
                points.map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32) * rect.size() / size);
            ui.painter().add(egui::Shape::closed_line(
                outline.to_vec(),
                Stroke::new(2.0, egui::Color32::YELLOW),
            ));
        }
    });
}

/// The wall as the projector sees it in the new scan, with every surface where it would be:
/// the signal colour for those that end up right, amber for those to look at or answer for.
fn wall(ui: &mut egui::Ui, plan: &RematchPlan, editor: &Editor, new: &ScanData) {
    let key = ui.scope_id().with(("wall", &new.folder));
    let cached = ui.data(|d| d.get_temp::<egui::TextureHandle>(key));
    let image = cached.unwrap_or_else(|| {
        let handle = texture(
            ui.ctx(),
            "wall-after",
            &new.photo,
            egui::TextureOptions::LINEAR,
        );
        ui.data_mut(|d| d.insert_temp(key, handle.clone()));
        handle
    });
    let size = image.size_vec2();
    let scale = (ui.available_width().min(420.0) / size.x).min(200.0 / size.y);
    let shown = ui.add(
        egui::Image::new((image.id(), size * scale))
            .alt_text(format!("Where the surfaces of {} would be", plan.projector)),
    );
    let rect = shown.rect;
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    for action in &plan.actions {
        let Some(at) = plan.lands(action, &editor.project) else {
            continue;
        };
        let colour = match action {
            SurfaceAction::Stay { why, .. } if !why.settled() => crate::theme::WARNING,
            SurfaceAction::Ask { .. } => crate::theme::WARNING,
            SurfaceAction::Move(_) | SurfaceAction::Stay { .. } => crate::theme::SIGNAL,
        };
        let outline = at.map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32) * rect.size());
        painter.add(egui::Shape::closed_line(
            outline.to_vec(),
            Stroke::new(2.0, colour),
        ));
        if let Some(to) = plan.proposed(action, &editor.project) {
            let mut line = to
                .map(|p| rect.min + egui::vec2(p.x as f32, p.y as f32) * rect.size())
                .to_vec();
            line.push(line[0]);
            let stroke = Stroke::new(2.0, crate::theme::SIGNAL);
            painter.extend(egui::Shape::dashed_line(&line, stroke, 5.0, 4.0));
        }
    }
}

/// Shows what the new scan does to the surfaces, and takes the person's answer.
pub(crate) fn review_places(ctx: &egui::Context, session: &mut ScanSession, editor: &Editor) {
    egui::Window::new("Review surface positions")
        .collapsible(false)
        .resizable(true)
        .default_width(460.0)
        .max_width((ctx.content_rect().width() - 40.0).max(240.0))
        .show(ctx, |ui| {
            if session.waits_for_its_show(editor) {
                ui.label(ELSEWHERE);
                keep_scan(
                    ui,
                    session,
                    editor,
                    "Puts the new scan away. Escape does the same.",
                );
                return;
            }
            if session.comparing() {
                comparing(ui, session, editor);
                return;
            }
            ui.label("Nothing has changed yet. This is what the new scan would do.");
            let mut pressed = None;
            egui::ScrollArea::vertical()
                .max_height((ctx.content_rect().height() - 220.0).clamp(120.0, 460.0))
                .show(ui, |ui| {
                    for plan in session.proposals() {
                        ui.push_id(&plan.projector, |ui| {
                            let new = session.proposed_scan(&plan.projector);
                            if let Some(did) = projector(ui, plan, editor, new) {
                                pressed = Some((plan.projector.clone(), did));
                            }
                        });
                    }
                });
            match pressed {
                Some((on, Pressed::Answer { surface, yes })) => {
                    session.answer_match(&on, &surface, yes);
                }
                Some((on, Pressed::AskAgain(surface))) => session.ask_again(&on, &surface),
                Some((on, Pressed::TurnOff(off))) => session.turn_off_not_found(&on, off),
                None => {}
            }
            let moved = session.proposals().iter().any(|p| p.picture_moved);
            if let Some(left) = viewpoints_left(&editor.project).filter(|_| moved) {
                ui.label(left);
            }
            let answered = session.proposals().iter().all(|p| p.ask_count == 0);
            if editor.show_mode {
                ui.label(RichText::new(SHOW_ON).color(crate::theme::WARNING));
            } else if !answered {
                ui.label(RichText::new(ANSWER_FIRST).weak());
            }
            let why = if editor.show_mode {
                SHOW_ON
            } else {
                ANSWER_FIRST
            };
            ui.horizontal_wrapped(|ui| {
                let used = ui.add_enabled_ui(answered && !editor.show_mode, |ui| {
                    crate::theme::primary_button(ui, USE)
                        .on_hover_text("Undo puts the surfaces and the old scan back in one step.")
                        .on_disabled_hover_text(why)
                        .clicked()
                });
                if used.inner {
                    session.choose_places(true);
                }
                if ui
                    .add_enabled(!editor.show_mode, egui::Button::new(KEEP_PLACES))
                    .on_hover_text("Uses the new scan and moves no surface.")
                    .on_disabled_hover_text(SHOW_ON)
                    .clicked()
                {
                    session.choose_places(false);
                }
                keep_scan(
                    ui,
                    session,
                    editor,
                    "Puts the new scan away. The show stays as it was. Escape does the same.",
                );
            });
        });
}

/// While the comparison runs: what it is for, and the way out.
fn comparing(ui: &mut egui::Ui, session: &mut ScanSession, editor: &Editor) {
    ui.horizontal(|ui| {
        ui.spinner();
        ui.add(egui::Label::new(COMPARING).wrap());
    });
    ui.label(RichText::new("Nothing has changed yet, and you choose before anything does.").weak());
    keep_scan(
        ui,
        session,
        editor,
        "Stops and puts the new scan away. Escape does the same.",
    );
}

/// *Keep the old scan*: puts the new one away, which waits until a show is over.
fn keep_scan(ui: &mut egui::Ui, session: &mut ScanSession, editor: &Editor, does: &str) {
    if ui
        .add_enabled(!editor.show_mode, egui::Button::new(KEEP_SCAN))
        .on_hover_text(does)
        .on_disabled_hover_text(SHOW_ON)
        .clicked()
    {
        session.reject();
    }
}

/// One projector's surfaces: what moves, what is asked, what stays and why, what is new.
fn projector(
    ui: &mut egui::Ui,
    plan: &RematchPlan,
    editor: &Editor,
    new: Option<&ScanData>,
) -> Option<Pressed> {
    ui.heading(&plan.projector);
    ui.label(plan.summary());
    if let Some(new) = new {
        wall(ui, plan, editor, new);
        if plan.ask_count > 0 {
            ui.label(RichText::new(DASHED).weak());
        }
    }
    let moving = names(plan, SurfaceAction::moves);
    if !moving.is_empty() {
        ui.label(format!("To move: {}.", told(editor, &moving)));
    }
    let mut pressed = questions(ui, plan, editor, new);
    pressed = pressed.or(answers(ui, plan));
    standing(ui, plan, editor);
    for action in &plan.actions {
        if let SurfaceAction::Stay { surface_id, why } = action {
            let text = RichText::new(format!("{surface_id} stays where it is: {}.", why.say()));
            // Some are where they belong; the others want looking at.
            if why.settled() {
                ui.label(text.weak());
            } else {
                ui.label(text.color(crate::theme::WARNING));
            }
        }
    }
    let by_hand =
        |a: &SurfaceAction| matches!(a, SurfaceAction::Stay { why, .. } if !why.settled());
    if plan.actions.iter().any(by_hand) {
        ui.label(RichText::new(BY_HAND).weak());
    }
    if plan.some_not_found() {
        let mut off = plan.turn_off;
        if ui
            .checkbox(&mut off, TURN_OFF)
            .on_hover_text("They keep their place and content, and are not shown.")
            .changed()
        {
            pressed = Some(Pressed::TurnOff(off));
        }
    }
    if !plan.new_faces.is_empty() {
        let found: Vec<&str> = plan.new_faces.iter().map(|f| f.name.as_str()).collect();
        ui.label(format!(
            "New in this scan: {}. Nothing is added by itself: they are in the scan's results.",
            found.join(", ")
        ));
    }
    pressed
}

/// What is not sure yet, one question for each thing, with both photos of it.
fn questions(
    ui: &mut egui::Ui,
    plan: &RematchPlan,
    editor: &Editor,
    new: Option<&ScanData>,
) -> Option<Pressed> {
    let mut pressed = None;
    let mut asked: Vec<&str> = Vec::new();
    for action in &plan.actions {
        let SurfaceAction::Ask {
            to,
            question,
            old_cam_quad,
            new_cam_quad,
        } = action
        else {
            continue;
        };
        // One question for everything on one thing.
        if asked.contains(&to.old_face_id.as_str()) {
            continue;
        }
        asked.push(&to.old_face_id);
        let on_it = names(
            plan,
            |a| matches!(a, SurfaceAction::Ask { to: other, .. } if other.old_face_id == to.old_face_id),
        );
        ui.label(format!("{}: {question}", told(editor, &on_it)));
        let on_it = on_it.join(", ");
        ui.horizontal(|ui| {
            if let Some(old) = editor.scans.get(&plan.projector) {
                match_photo(ui, ("Before", &on_it), &old, *old_cam_quad);
            }
            if let Some(new) = new {
                match_photo(ui, ("Now", &on_it), new, *new_cam_quad);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (label, yes) in [(YES, true), (NO, false)] {
                if ui.button(label).clicked() {
                    pressed = Some(Pressed::Answer {
                        surface: to.surface_id.clone(),
                        yes,
                    });
                }
            }
        });
    }
    pressed
}

/// What was answered, each with a way to change it.
fn answers(ui: &mut egui::Ui, plan: &RematchPlan) -> Option<Pressed> {
    let mut pressed = None;
    for answered in plan.answered_questions() {
        ui.horizontal_wrapped(|ui| {
            let said = if answered.yes { "yes" } else { "no" };
            let on_it = answered.surfaces.join(", ");
            ui.label(format!("{on_it}: {} You said {said}.", answered.question));
            let change = ui.button(CHANGE).on_hover_text("Asks this again.");
            if change.clicked() {
                let one = answered.surfaces.first();
                pressed = one.map(|id| Pressed::AskAgain((*id).to_string()));
            }
        });
    }
    pressed
}

/// The surfaces that are right as they are, because nothing moved under them.
fn standing(ui: &mut egui::Ui, plan: &RematchPlan, editor: &Editor) {
    let still = names(
        plan,
        |a| matches!(a, SurfaceAction::Move(to) if to.stands_still()),
    );
    if !still.is_empty() {
        let text = format!(
            "Right where they are, since the picture still falls there as before: {}.",
            told(editor, &still)
        );
        ui.label(RichText::new(text).weak());
    }
}

/// The surfaces' names, each with what may surprise about one that moves: that it is locked, or
/// hidden.
fn told(editor: &Editor, ids: &[&str]) -> String {
    let named = ids.iter().map(|id| {
        let s = editor.project.surface(id);
        match s.map(|s| (s.locked, s.visible)) {
            Some((true, true)) => format!("{id} (locked)"),
            Some((false, false)) => format!("{id} (hidden)"),
            Some((true, false)) => format!("{id} (locked, hidden)"),
            _ => (*id).to_string(),
        }
    });
    named.collect::<Vec<_>>().join(", ")
}

/// The surfaces of `plan` whose action is `want`ed, by name.
fn names(plan: &RematchPlan, want: impl Fn(&SurfaceAction) -> bool) -> Vec<&str> {
    plan.actions
        .iter()
        .filter(|a| want(a))
        .map(SurfaceAction::surface_id)
        .collect()
}
