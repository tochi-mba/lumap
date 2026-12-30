//! The pages of first light, the guided first run: one question a page, one bright button that
//! is plainly the next thing, **Not now** and **Back** always in the same place. Which page is
//! up and what a press leads to is `lumap_session::first_light`'s; what the app then does is
//! `editor/first_light.rs`'s.

pub mod card;
pub mod fit;
mod pick;
mod room;
pub mod words;

use super::super::canvas::CanvasState;
use super::super::wall_sim::{WallSimState, WallSimView};
use super::super::MonitorInfo;
use super::dialogs::help_topics;
use super::steps::setup::display_label;
use crate::editor::Editor;
use crate::settings::{WallSimModeSetting, WallSimSettings};
use crate::theme::{self, INK, LINE, MUTED, SIGNAL, TEXT};
use eframe::egui::{self, Align, Layout, Rect, RichText, Ui};
use lumap_session::first_light::{Eye, FirstLight, Page, Press};
use room::{Room, Scene};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;
use words::{Words, BACK, EVERY, HELP, NOT_NOW};

/// The guide's page for it.
pub const GUIDE: &str = "get-started/first-light.md";
/// The height of the rows at the top and the bottom.
const ROW: f32 = 56.0;
/// The space left and right of everything.
const SIDE: f32 = 24.0;
/// A page lower than this has smaller words, and no picture when there is no room for one.
const LOW: f32 = 440.0;
/// The least height a picture is worth drawing at.
const LEAST_PICTURE: f32 = 90.0;

/// What a page asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// Something of the run itself.
    Press(Press),
    /// Look whether there is a camera now.
    FindCameras,
}

/// What the pages know of the computer.
pub struct View<'a> {
    /// Every display.
    pub monitors: &'a [MonitorInfo],
    /// The display this window is on.
    pub here: Option<&'a str>,
    /// How many cameras there are; 0 while the page does not need one.
    pub cameras: usize,
    /// Cameras are being looked for.
    pub searching: bool,
    /// How the practice wall is drawn.
    pub wall: &'a WallSimSettings,
    /// What the window is drawn in.
    pub format: wgpu::TextureFormat,
    /// Now.
    pub now: Instant,
}

impl View<'_> {
    /// The display called `name`.
    pub fn monitor(&self, name: &str) -> Option<&MonitorInfo> {
        self.monitors.iter().find(|m| m.name == name)
    }
}

/// A run of first light, from its first page to the show it ends with.
pub struct Run {
    /// Which page is up, and what every answer leads to.
    pub machine: FirstLight,
    /// The surfaces it made for things, which it may take away again.
    pub made: Vec<String>,
    /// The show that was open before, to go back to.
    pub came_from: Option<PathBuf>,
    /// The start page was up before.
    pub from_home: bool,
    /// The show that is open is the one it makes.
    pub ours: bool,
    /// A show that was closed in the middle is open again, and its scan is still being read.
    pub coming_back: bool,
    /// Something that went wrong beside the way.
    pub said: Option<String>,
    sim: WallSimState,
    pictures: HashMap<&'static str, egui::TextureHandle>,
    /// The page and the button that had the keyboard last.
    keyboard_on: Option<(Page, String, egui::Id)>,
}

impl Run {
    /// A run that stands where `machine` does.
    pub fn new(machine: FirstLight, came_from: Option<PathBuf>, from_home: bool) -> Self {
        Self {
            machine,
            made: Vec::new(),
            came_from,
            from_home,
            ours: false,
            coming_back: false,
            said: None,
            sim: WallSimState::default(),
            pictures: HashMap::new(),
            keyboard_on: None,
        }
    }

    /// The page's button gets the keyboard again with the next frame.
    pub fn give_back_the_keyboard(&mut self) {
        self.keyboard_on = None;
    }

    /// Gives the keyboard to the page's button when the page, or the button, is a new one: Enter
    /// then does the next thing, and a screen reader hears it.
    fn focus(&mut self, r: &egui::Response, name: &str) {
        let now = (self.machine.page(), name.to_string(), r.id);
        if self.keyboard_on.as_ref() != Some(&now) {
            r.request_focus();
            self.keyboard_on = Some(now);
        }
    }
}

/// Draws the page that is up. Gives back what was pressed on it.
pub fn page(
    ui: &mut Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    run: &mut Run,
    view: &View<'_>,
) -> Vec<Asked> {
    let mut asked = Vec::new();
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(INK))
        .show(ui, |ui| {
            let all = ui.max_rect();
            let (top, rest) = all.split_top_bottom_at_y(all.top() + ROW);
            let (middle, bottom) = rest.split_top_bottom_at_y(rest.bottom() - ROW);
            top_row(ui, side(top), run, &mut asked);
            let words = words::of(run, view);
            if run.machine.page() == Page::Pick {
                pick::page(
                    ui,
                    side(middle),
                    editor,
                    canvas,
                    run,
                    view,
                    &words,
                    &mut asked,
                );
            } else {
                question(
                    ui,
                    side(middle),
                    editor,
                    canvas,
                    run,
                    view,
                    &words,
                    &mut asked,
                );
            }
            bottom_row(ui, side(bottom), run, &mut asked);
        });
    asked
}

fn side(r: Rect) -> Rect {
    r.shrink2(egui::vec2(SIDE, 0.0))
}

/// Draws in `rect`, laid out by `layout`.
fn inside<R>(ui: &mut Ui, rect: Rect, layout: Layout, add: impl FnOnce(&mut Ui) -> R) -> R {
    let place = egui::UiBuilder::new().max_rect(rect).layout(layout);
    ui.scope_builder(place, add).inner
}

/// The three steps, and the way out.
fn top_row(ui: &mut Ui, rect: Rect, run: &Run, asked: &mut Vec<Asked>) {
    let at = run.machine.page().step();
    inside(ui, rect, Layout::left_to_right(Align::Center), |ui| {
        for (i, step) in ["Light", "Look", "Pick"].into_iter().enumerate() {
            let (dot, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
            let colour = if i <= at { SIGNAL } else { LINE };
            ui.painter().circle_filled(dot.center(), 4.0, colour);
            let text = RichText::new(step).size(13.0);
            let r = ui.label(if i == at {
                text.family(theme::strong_family()).color(TEXT)
            } else {
                text.color(MUTED)
            });
            let stands = match i.cmp(&at) {
                std::cmp::Ordering::Less => ", done",
                std::cmp::Ordering::Equal => ", now",
                std::cmp::Ordering::Greater => "",
            };
            theme::named(r, &format!("Step {} of 3, {step}{stands}", i + 1));
            ui.add_space(10.0);
        }
        // Once it is saved there is nothing left to put off.
        if run.machine.page() != Page::Kept {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if quiet(ui, NOT_NOW).clicked() {
                    asked.push(Asked::Press(Press::NotNow));
                }
            });
        }
    });
}

/// The way back, and help.
fn bottom_row(ui: &mut Ui, rect: Rect, run: &Run, asked: &mut Vec<Asked>) {
    inside(ui, rect, Layout::left_to_right(Align::Center), |ui| {
        if run.machine.can_go_back() && quiet(ui, BACK).clicked() {
            asked.push(Asked::Press(Press::Back));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let r = quiet(ui, HELP);
            theme::expands(&r, run.machine.help());
            if r.clicked() {
                asked.push(Asked::Press(Press::Help));
            }
        });
    });
}

/// A button that is not the next thing.
fn quiet(ui: &mut Ui, text: &str) -> egui::Response {
    let words = RichText::new(text).size(14.0);
    ui.add(egui::Button::new(words).min_size(egui::vec2(0.0, 32.0)))
}

/// A page with a picture of the room over its words.
#[allow(clippy::too_many_arguments)]
fn question(
    ui: &mut Ui,
    rect: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    run: &mut Run,
    view: &View<'_>,
    words: &Words,
    asked: &mut Vec<Asked>,
) {
    let low = rect.height() < LOW;
    // The words take the same room on every page, so nothing jumps from one to the next.
    let height = if low { 228.0 } else { 250.0 };
    let top = (rect.height() - height).max(0.0);
    let (picture, below) = rect.split_top_bottom_at_y(rect.top() + top);
    let drawn = picture.height() >= LEAST_PICTURE;
    let below = if drawn { below } else { rect };
    let help = run.machine.help();
    if drawn && help {
        inside(ui, picture, Layout::top_down(Align::Center), |ui| {
            scroll(ui, "first-light-help", |ui| {
                ui.add_space(12.0);
                tips(ui, run.machine.page());
            });
        });
    } else if drawn {
        scene(ui, picture, editor, canvas, run, view);
    }
    inside(ui, below, Layout::top_down(Align::Center), |ui| {
        scroll(ui, "first-light-words", |ui| {
            ui.add_space(if low { 6.0 } else { 14.0 });
            if help && !drawn {
                tips(ui, run.machine.page());
            }
            says(ui, words, low);
            if let Some(why) = run.said.as_deref() {
                trouble(ui, why);
            }
            if run.machine.page() == Page::Which {
                displays(ui, run, view, asked);
            }
            ways(ui, run, words, asked);
        });
    });
}

fn scroll(ui: &mut Ui, id: &str, add: impl FnOnce(&mut Ui)) {
    egui::ScrollArea::vertical()
        .id_salt(id)
        .auto_shrink([false, false])
        .show(ui, |ui| ui.vertical_centered(add));
}

/// The question and its sentence. A screen reader hears a new one by itself.
fn says(ui: &mut Ui, words: &Words, low: bool) {
    let size = if low { 26.0 } else { 36.0 };
    let title = RichText::new(&words.title)
        .size(size)
        .family(theme::strong_family())
        .color(TEXT);
    let r = ui.label(title);
    ui.ctx().accesskit_node_builder(r.id, |node| {
        node.set_role(egui::accesskit::Role::Status);
        node.set_live(egui::accesskit::Live::Polite);
        node.set_label(words.title.as_str());
    });
    ui.add_space(4.0);
    let width = ui.available_width().min(620.0);
    let line = RichText::new(&words.says).size(16.0).color(MUTED);
    let place = egui::vec2(width, 0.0);
    ui.allocate_ui_with_layout(place, Layout::top_down(Align::Center), |ui| {
        ui.label(line);
    });
}

fn trouble(ui: &mut Ui, why: &str) {
    ui.add_space(8.0);
    ui.allocate_ui(egui::vec2(ui.available_width().min(620.0), 0.0), |ui| {
        theme::notice(ui, why, theme::WARNING);
    });
}

/// The one button to press, how far something is, and the quiet way.
fn ways(ui: &mut Ui, run: &mut Run, words: &Words, asked: &mut Vec<Asked>) {
    if let Some(far) = words.far {
        ui.add_space(16.0);
        let bar = egui::ProgressBar::new(far)
            .desired_width(ui.available_width().min(460.0))
            .desired_height(8.0)
            .fill(SIGNAL);
        theme::named(ui.add(bar), "How far it is");
    }
    if let Some((text, ask)) = &words.main {
        ui.add_space(16.0);
        let r = theme::primary_button_large(ui, text);
        run.focus(&r, text);
        if r.clicked() {
            asked.push(ask.clone());
        }
    }
    if let Some((text, ask)) = &words.other {
        ui.add_space(12.0);
        let r = quiet(ui, text);
        if words.main.is_none() && run.machine.page() != Page::Which {
            run.focus(&r, text);
        }
        if r.clicked() {
            asked.push(ask.clone());
        }
    }
    if let Some((text, ask)) = &words.extra {
        ui.add_space(6.0);
        if quiet(ui, text).clicked() {
            asked.push(ask.clone());
        }
    }
}

/// A button for each display the light could go to: none is the bright one, as lumap does not
/// know.
fn displays(ui: &mut Ui, run: &mut Run, view: &View<'_>, asked: &mut Vec<Asked>) {
    let free = run.machine.free().to_vec();
    ui.add_space(12.0);
    for (i, name) in free.iter().enumerate() {
        let label = view
            .monitor(name)
            .map_or_else(|| name.clone(), display_label);
        let words = RichText::new(&label)
            .size(17.0)
            .family(theme::strong_family());
        let r = ui.add(egui::Button::new(words).min_size(egui::vec2(280.0, 44.0)));
        if i == 0 {
            run.focus(&r, "display");
        }
        if r.clicked() {
            asked.push(Asked::Press(Press::Display(name.clone())));
        }
        ui.add_space(4.0);
    }
    if free.len() > 1 {
        ui.add_space(6.0);
        if quiet(ui, EVERY).clicked() {
            asked.push(Asked::Press(Press::Every));
        }
    }
}

/// What helps on `page`, and the way to the guide.
fn tips(ui: &mut Ui, page: Page) {
    ui.allocate_ui(egui::vec2(ui.available_width().min(620.0), 0.0), |ui| {
        theme::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                for tip in words::tips(page) {
                    ui.label(RichText::new(*tip).size(15.0));
                    ui.add_space(4.0);
                }
                let ctx = ui.ctx().clone();
                help_topics::help_link_button(
                    ui,
                    "Read more in the guide",
                    "Light up your wall",
                    GUIDE,
                    help_topics::is_show_mode(&ctx),
                    help_topics::has_open_outputs(&ctx),
                );
            });
        });
    });
    ui.add_space(12.0);
}

/// The room, with what the page is about in the projector's light.
fn scene(
    ui: &mut Ui,
    rect: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    run: &mut Run,
    view: &View<'_>,
) {
    let room = Room::within(rect);
    let eye = run.machine.eye();
    let what = match run.machine.page() {
        Page::Plug | Page::Which | Page::NoLight => Scene::Dark,
        Page::Glow | Page::NotSeen | Page::Failed | Page::Pick => Scene::Glow,
        Page::Look => Scene::Stripes,
        Page::Looking => match eye {
            Eye::Turn { .. } | Eye::Waking(_) | Eye::Idle => Scene::Glow,
            Eye::Reading(far, _) => Scene::Read(*far),
            Eye::Thinking | Eye::Showing | Eye::Ready => Scene::Read(1.0),
            Eye::Choosing(_) | Eye::NotSeen | Eye::Failed(_) => Scene::Stripes,
        },
        Page::Fit => {
            fit::page(ui, &room, editor);
            return;
        }
        Page::Kept => Scene::Picture,
    };
    room.paint(&ui.painter_at(rect), what);
    if what == Scene::Picture {
        playing(ui, room.picture(), editor, canvas, run, view);
    }
}

/// What the projector shows now, or would show if there were one.
fn playing(
    ui: &Ui,
    rect: Rect,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    run: &mut Run,
    view: &View<'_>,
) {
    let Some(projector) = editor.project.outputs.first().map(|o| o.id.clone()) else {
        return;
    };
    run.sim.view = WallSimView::SingleProjector(projector);
    let as_sent = WallSimSettings {
        mode: WallSimModeSetting::RawProjector,
        show_handles: false,
        show_controller_glow: false,
        ..view.wall.clone()
    };
    super::super::wall_sim_paint::paint_contents(
        ui,
        rect,
        editor,
        canvas,
        &mut run.sim,
        &as_sent,
        view.format,
        view.now,
    );
}
