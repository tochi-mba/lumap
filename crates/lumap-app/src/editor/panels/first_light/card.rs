//! First light on the start page: the first thing somebody new sees, and the way back into a
//! run that was closed in the middle. Whoever has shows already finds it as a plain row.

use super::room::{Room, Scene};
use super::words::{GO_ON, START};
use crate::editor::panels::steps::setup::display_name;
use crate::editor::panels::{Actions, StartPageCtx};
use crate::editor::MonitorInfo;
use crate::theme::{self, MUTED, TEXT};
use eframe::egui::{self, Align, Layout, RichText, Ui};
use lumap_session::first_light::name;

/// The card's heading.
pub const TITLE: &str = "Light up your wall";
/// The least width with a picture beside the words.
const WITH_PICTURE: f32 = 620.0;

/// What the card is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Card {
    /// Somebody new: it begins here.
    Start,
    /// A run was closed in the middle.
    GoOn,
}

/// Which card the start page shows, if any. `new_here` says that nothing was ever made here.
pub fn which(ctx: &StartPageCtx<'_>, new_here: bool) -> Option<Card> {
    if ctx.settings.first_light.is_some() {
        Some(Card::GoOn)
    } else if new_here && ctx.current_show.is_none() {
        Some(Card::Start)
    } else {
        None
    }
}

/// Draws the card's inside. `bright` when nothing else on the page is the next thing.
pub fn show(ui: &mut Ui, ctx: &StartPageCtx<'_>, card: Card, bright: bool, actions: &mut Actions) {
    let wide = ui.available_width() >= WITH_PICTURE;
    ui.horizontal_top(|ui| {
        if wide {
            let size = egui::vec2(ui.available_width() * 0.38, 124.0);
            let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            Room::within(rect).paint(&ui.painter_at(rect), Scene::Glow);
            ui.add_space(12.0);
        }
        ui.with_layout(Layout::top_down(Align::Min), |ui| {
            ui.label(
                RichText::new(TITLE)
                    .size(24.0)
                    .family(theme::strong_family())
                    .color(TEXT),
            );
            ui.label(RichText::new(says(ctx, card)).color(MUTED));
            ui.add_space(10.0);
            let text = match card {
                Card::Start => START,
                Card::GoOn => GO_ON,
            };
            let r = if bright {
                theme::primary_button_large(ui, text)
            } else {
                ui.add(egui::Button::new(text).min_size(egui::vec2(180.0, 32.0)))
            };
            if r.clicked() {
                actions.first_light = true;
            }
        });
    });
}

fn says(ctx: &StartPageCtx<'_>, card: Card) -> String {
    if let (Card::GoOn, Some(file)) = (card, &ctx.settings.first_light) {
        return format!(
            "{} is saved. Go on where you were: the light comes back, and you pick what plays.",
            name::of(file)
        );
    }
    let light = where_the_light_goes(ctx.monitors, ctx.editor_monitor);
    format!(
        "One question at a time, about five minutes. {light} It ends with a show that is saved."
    )
}

/// Said before the press: nothing ever lights up on a display without a word.
fn where_the_light_goes(monitors: &[MonitorInfo], here: Option<&str>) -> String {
    let here = here
        .and_then(|name| monitors.iter().position(|m| m.name == name))
        .unwrap_or(0);
    let others = monitors.iter().enumerate().filter(|(i, _)| *i != here);
    let others: Vec<&MonitorInfo> = others.map(|(_, m)| m).collect();
    match others.as_slice() {
        [] => "Plug in your projector, or go on without one.".into(),
        [one] => format!(
            "The light goes on {}, not on this screen.",
            display_name(one)
        ),
        _ => "You say which display is the projector.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display(name: &str) -> MonitorInfo {
        MonitorInfo {
            name: name.into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }
    }

    #[test]
    fn the_card_says_where_the_light_goes_before_it_goes_there() {
        let [one, two, three] = ["DISPLAY1", "DISPLAY2", "DISPLAY3"].map(display);
        let alone = where_the_light_goes(std::slice::from_ref(&one), None);
        assert!(alone.contains("Plug in your projector"), "{alone}");
        let pair = [one, two];
        let said = where_the_light_goes(&pair, Some("DISPLAY1"));
        assert!(said.contains("Display 2, not on this screen"), "{said}");
        // lumap itself is on the second display: the first is the projector then.
        let said = where_the_light_goes(&pair, Some("DISPLAY2"));
        assert!(said.contains("Display 1, not on this screen"), "{said}");
        let [one, two] = pair;
        let said = where_the_light_goes(&[one, two, three], None);
        assert!(said.contains("You say which"), "{said}");
    }
}
