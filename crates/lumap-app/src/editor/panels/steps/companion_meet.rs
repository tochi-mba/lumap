//! *Meet your companion*: the plain way in to the AI Companion card. Pick a friend, say hello and
//! it is on the wall, with no account and no key. The same page opens again later, with what it
//! may do and the two ways to give it a brain.

use super::super::super::Editor;
use super::super::missing::{self, Step};
use super::super::PanelState;
use super::companion_studio::StudioTab;
use crate::editor::canvas::CompanionUiState;
use eframe::egui::{self, RichText, Vec2};
use lumap_core::companion::CompanionMood;
use lumap_session::state::companion_meet::{CompanionMay, Friend, FRIENDS};
use lumap_sources::companion::{render, CompanionRenderState};
use lumap_sources::Frame;
use std::sync::{Arc, Once, OnceLock};

/// The page's name, before the companion is on and after.
pub const MEET: &str = "Meet your companion";
/// Puts the picked friend on the wall.
pub const HELLO: &str = "Say hello";
/// How large a friend's face is on its tile, in points.
const FACE: f32 = 72.0;

/// The faces of [`FRIENDS`] as the wall draws them, once drawn. They are drawn away from the
/// editor's thread; `None` until then.
fn faces(ctx: &egui::Context) -> Option<&'static [Arc<Frame>]> {
    static FACES: OnceLock<Vec<Arc<Frame>>> = OnceLock::new();
    static BEGUN: Once = Once::new();
    BEGUN.call_once(|| {
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("companion-friends".into())
            .spawn(move || {
                let draw = |f: &Friend| {
                    let state = CompanionRenderState {
                        name: f.name.into(),
                        style: f.style,
                        accent: f.accent,
                        mood: CompanionMood::Happy,
                        blink: Some(false),
                        ..CompanionRenderState::default()
                    };
                    Arc::new(render(&state, None, 0.0))
                };
                let _ = FACES.set(FRIENDS.iter().map(draw).collect());
                ctx.request_repaint();
            });
    });
    FACES.get().map(Vec::as_slice)
}

/// While the companion is off: pick a friend and say hello.
pub fn front_door(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut CompanionUiState,
) {
    crate::theme::section_header(ui, MEET);
    friends(ui, editor, state, comp_ui);
    small(
        ui,
        "No account needed. It starts with nothing allowed: you choose what it may do next.",
    );
}

/// While it is on: the same page again, with what it may do and its brain. Closed until asked
/// for, except right after a hello.
pub fn again(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut CompanionUiState,
) {
    egui::CollapsingHeader::new(MEET)
        .id_salt("lumap-companion-meet")
        .default_open(false)
        .open(std::mem::take(&mut comp_ui.open_meet).then_some(true))
        .show(ui, |ui| {
            what_it_may_do(ui, editor);
            its_brain(ui, editor, state, comp_ui);
            crate::theme::section_header(ui, "Pick another friend");
            friends(ui, editor, state, comp_ui);
        });
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).weak().small());
}

/// The tiles and the hello.
fn friends(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut CompanionUiState,
) {
    let picked = comp_ui
        .friend
        .or_else(|| Friend::of(&editor.project.companion));
    let faces = faces(ui.ctx());
    ui.horizontal_wrapped(|ui| {
        for (i, friend) in FRIENDS.iter().enumerate() {
            let on = picked == Some(friend);
            ui.vertical(|ui| {
                ui.set_width(FACE + 16.0);
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(FACE), egui::Sense::hover());
                if let Some(face) = faces.and_then(|f| f.get(i)) {
                    let id = format!("companion-friend:{}", friend.name);
                    let (texture, _) = state.thumbs.get(ui.ctx(), &id, face);
                    egui::Image::new((texture, rect.size())).paint_at(ui, rect);
                }
                if crate::theme::choice(ui, on, format!("Pick {}", friend.name))
                    .on_hover_text(friend.says)
                    .clicked()
                {
                    comp_ui.friend = Some(friend);
                }
            });
        }
    });
    if let Some(friend) = picked {
        small(ui, friend.says);
    }
    if editor.project.outputs.is_empty() {
        missing::row(
            ui,
            editor,
            Step::AddProjector,
            "put it on the wall",
            Vec::new(),
        );
    } else if crate::theme::primary_button(ui, HELLO).clicked()
        && editor.meet_companion(comp_ui.friend)
    {
        comp_ui.friend = None;
        comp_ui.open_meet = true;
    }
}

/// The switch's words, and what leaves this computer when it is on.
const fn in_words(what: CompanionMay) -> (&'static str, &'static str) {
    match what {
        CompanionMay::Talk => (
            "Talk to me out loud",
            "This computer's own voice reads its words. Nothing leaves this computer.",
        ),
        CompanionMay::Look => (
            "Look through the camera",
            "An AI you connect gets pictures of your room. They go wherever that AI runs, which \
             can be the internet.",
        ),
        CompanionMay::ChangeLight => (
            "Change the room's light",
            "What the Ambient scene shows, and how bright it is. Nothing leaves this computer.",
        ),
    }
}

fn what_it_may_do(ui: &mut egui::Ui, editor: &mut Editor) {
    crate::theme::section_header(ui, "What may it do?");
    for what in CompanionMay::ALL {
        let (label, leaves) = in_words(what);
        let mut on = what.on(&editor.project.companion);
        if crate::theme::toggle(ui, &mut on, label).changed() {
            editor.let_companion(what, on);
        }
        small(ui, leaves);
    }
}

fn its_brain(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    comp_ui: &mut CompanionUiState,
) {
    crate::theme::section_header(ui, "Its brain");
    small(
        ui,
        if editor.companion_has_a_brain() {
            "It has a brain, so it can chat about anything."
        } else {
            "It does small things by itself, like a timer or a note on the wall. To chat \
             properly it needs a brain. There are two ways:"
        },
    );
    if ui.button("Use my Claude key").clicked() {
        state.settings_open = true;
    }
    small(
        ui,
        "Claude answers on your own account, and you pay Anthropic for what it uses. What you \
         tell it is sent there.",
    );
    if ui.button("Connect my own AI").clicked() {
        comp_ui.studio_tab = StudioTab::Connect;
        comp_ui.open_more = true;
    }
    small(ui, "An AI you already run, here or somewhere else.");
}
