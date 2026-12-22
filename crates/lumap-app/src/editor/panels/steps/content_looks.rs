//! The looks on the library's shelf: the best twelve as it opens, every look by category once
//! it is unfolded, what a search finds, and what to do when it finds nothing.

use super::content::{add_tile, grid, Filter, Tile};
use super::content_drop;
use super::content_previews::look_preview;
use super::library_menu::LibraryMenu;
use crate::editor::panels::PanelState;
use crate::editor::state::ambient::month_of_day;
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::looks::{occasions, BEST, LOOKS};
use lumap_core::project::GeneratorCategory;
use lumap_session::versions::words::day_of;
use std::time::{SystemTime, UNIX_EPOCH};

/// What the search box takes, on hover.
pub(super) const SEARCH_HINT: &str =
    "A name, or what it is for: party, calm, christmas, halloween, kids, sleep";

/// The looks `query` asks for: whether there are any, the tile that was clicked, and whether a
/// moving preview is in view.
pub(super) fn section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    query: &str,
    now: f64,
    menu: &mut LibraryMenu,
) -> (bool, Option<Tile>, bool) {
    let cats: Vec<(GeneratorCategory, Vec<usize>)> = GeneratorCategory::ALL
        .into_iter()
        .filter_map(|cat| {
            let list: Vec<usize> = (0..LOOKS.len())
                .filter(|&i| LOOKS[i].category() == cat && occasions::matches(query, &LOOKS[i]))
                .collect();
            (!list.is_empty()).then_some((cat, list))
        })
        .collect();
    if cats.is_empty() {
        return (false, None, false);
    }
    if query.is_empty() {
        season(ui, state);
    }
    let total: usize = cats.iter().map(|(_, v)| v.len()).sum();
    crate::theme::section_header(ui, &format!("Looks ({total})"));
    let folded = state.library.filter == Filter::All && query.is_empty();
    let (mut clicked, mut anim) = (None, false);
    if folded && !state.library.more_looks {
        let best = BEST
            .iter()
            .filter_map(|name| LOOKS.iter().position(|l| l.name == *name))
            .collect();
        let title = format!("Best looks ({})", BEST.len());
        anim |= group(ui, editor, state, menu, &mut clicked, (&title, best), now);
    } else {
        for (category, cat_looks) in &cats {
            let title = format!("{} ({})", category.label(), cat_looks.len());
            let looks = cat_looks.clone();
            anim |= group(ui, editor, state, menu, &mut clicked, (&title, looks), now);
        }
    }
    if folded {
        let names: Vec<&str> = cats.iter().map(|(c, _)| c.label()).collect();
        content_drop::more_looks_toggle(
            ui,
            &mut state.library.more_looks,
            total - BEST.len(),
            &names.join(", "),
        );
    }
    (true, clicked, anim)
}

/// In the weeks of a day people decorate for, a button that searches for what suits it: the same
/// search as typing the word.
fn season(ui: &mut egui::Ui, state: &mut PanelState) {
    let days = state.library.today.unwrap_or_else(|| {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let offset = lumap_sources::live_input::localtime::utc_offset();
        day_of(since.map_or(0, |d| d.as_secs()), offset)
    });
    let month = month_of_day(days);
    let day = (0..31)
        .take_while(|back| month_of_day(days - back) == month)
        .count();
    let Some((word, name)) = occasions::near(month, day as u32) else {
        return;
    };
    ui.add_space(4.0);
    if ui
        .button(format!("Ideas for {name}"))
        .on_hover_text(format!(
            "Shows the looks and room effects that suit it, like a search for \"{word}\""
        ))
        .clicked()
    {
        state.library.search = word.into();
    }
}

/// One group of looks under its title, folded away by a click on it. Returns whether a moving
/// preview is in view.
fn group(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    menu: &mut LibraryMenu,
    clicked: &mut Option<Tile>,
    (title, looks): (&str, Vec<usize>),
    now: f64,
) -> bool {
    let mut anim = false;
    egui::CollapsingHeader::new(title)
        .id_salt(("lumap-library-looks", title))
        .default_open(true)
        .show(ui, |ui| {
            grid(ui, |ui| {
                for i in looks {
                    let lib = &mut state.library;
                    let (_, vis) = add_tile(
                        ui,
                        editor,
                        menu,
                        clicked,
                        Tile::Look(i),
                        LOOKS[i].name,
                        LOOKS[i].blurb,
                        |ctx| {
                            look_preview(ctx, lib, i, now).map(|h| {
                                let [w, hp] = h.size();
                                (h.id(), (w as u32, hp as u32))
                            })
                        },
                    );
                    anim |= vis;
                }
            });
        });
    anim
}

/// Says that nothing matches `search`, and offers words that find something: a click on one
/// searches for it.
pub(super) fn no_matches(ui: &mut egui::Ui, search: &mut String) {
    ui.add_space(12.0);
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("No matches")
                .family(crate::theme::strong_family())
                .color(crate::theme::TEXT),
        );
        ui.label(
            RichText::new(format!(
                "Nothing matches \"{}\". These words find looks:",
                search.trim()
            ))
            .weak()
            .small(),
        );
        ui.horizontal_wrapped(|ui| {
            for word in occasions::TRY {
                if ui
                    .button(word)
                    .on_hover_text(format!("Search for {word}"))
                    .clicked()
                {
                    *search = word.into();
                }
            }
        });
    });
}
