//! Setlists in LIVE LOCK's right-hand console: the evening's shows in order with the one that
//! plays marked, where the setlist is (counting down, playing, resting), and the buttons that
//! run it. Opening another setlist waits until it is stopped; nothing here edits a show.

use super::super::super::playlist::PlaylistAction;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::playlist::PlaylistPhase;

/// Where the setlist is, in words.
#[must_use]
pub fn phase_text(phase: &PlaylistPhase, count: usize) -> String {
    match phase {
        PlaylistPhase::Idle => format!("{count} shows, ready"),
        PlaylistPhase::Countdown { index, remaining } => format!(
            "Show {} starts in {:.0} s",
            index + 1,
            remaining.ceil().max(0.0)
        ),
        PlaylistPhase::Playing { index } => format!("Playing show {} of {count}", index + 1),
        PlaylistPhase::PlayingRemoved { next_index, .. } if *next_index < count => format!(
            "Playing a show that is off the list, then show {}",
            next_index + 1
        ),
        PlaylistPhase::PlayingRemoved { .. } => {
            "Playing a show that is off the list, then the end".to_string()
        }
        PlaylistPhase::Gap {
            next_index,
            remaining,
        } => format!(
            "Show {} in {:.0} s",
            next_index + 1,
            remaining.ceil().max(0.0)
        ),
        PlaylistPhase::Finished => "Finished".to_string(),
    }
}

/// The index of the show the setlist is on (counting down to, playing or resting before).
fn current(phase: &PlaylistPhase) -> Option<usize> {
    match phase {
        PlaylistPhase::Countdown { index, .. } | PlaylistPhase::Playing { index } => Some(*index),
        PlaylistPhase::Gap { next_index, .. } => Some(*next_index),
        PlaylistPhase::PlayingRemoved { .. } | PlaylistPhase::Idle | PlaylistPhase::Finished => {
            None
        }
    }
}

/// The Setlist section of the live console.
pub fn section(ui: &mut egui::Ui, state: &PanelState, actions: &mut Actions) {
    let runner = &state.playlist;
    let entries = &runner.playlist.entries;
    let active = runner.phase.is_active();
    ui.add_space(6.0);
    crate::theme::section_header(ui, "Setlist");
    if !runner.playlist.name.trim().is_empty() {
        ui.label(RichText::new(runner.playlist.name.trim()).strong());
    }
    ui.label(
        RichText::new(phase_text(&runner.phase, entries.len()))
            .small()
            .color(if active {
                crate::theme::SIGNAL
            } else {
                crate::theme::MUTED
            }),
    );
    let on = current(&runner.phase);
    for (i, entry) in entries.iter().enumerate() {
        let line = format!("{}. {}", i + 1, entry.display_name());
        let text = if on == Some(i) {
            RichText::new(line).small().color(crate::theme::SIGNAL)
        } else {
            RichText::new(line).small().weak()
        };
        ui.add(egui::Label::new(text).truncate());
    }
    ui.horizontal_wrapped(|ui| {
        if active {
            if ui
                .button("Next show")
                .on_hover_text("Skip what runs now (the countdown, the rest or the show)")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::SkipNext);
            }
            if crate::theme::danger_button(ui, "Stop setlist")
                .on_hover_text("Stop the setlist; the show that is open stays")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::Stop);
            }
        } else {
            if ui
                .add_enabled(!entries.is_empty(), egui::Button::new("Play setlist"))
                .on_hover_text("Play the shows in order from the first")
                .on_disabled_hover_text("Open a setlist, or add shows on the Setlist card")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::PlayFrom(0));
            }
            if ui
                .button("Open a setlist")
                .on_hover_text("Open a .lumap-setlist.toml in place of this one")
                .clicked()
            {
                actions.playlist = Some(PlaylistAction::OpenSetlist);
            }
            super::playlist::open_last(ui, &state.last_setlist, false, actions);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setlist_says_where_it_is() {
        assert_eq!(phase_text(&PlaylistPhase::Idle, 3), "3 shows, ready");
        let counting = PlaylistPhase::Countdown {
            index: 1,
            remaining: 4.2,
        };
        assert_eq!(phase_text(&counting, 3), "Show 2 starts in 5 s");
        assert_eq!(current(&counting), Some(1));
        let playing = PlaylistPhase::Playing { index: 2 };
        assert_eq!(phase_text(&playing, 3), "Playing show 3 of 3");
        assert_eq!(current(&playing), Some(2));
        let resting = PlaylistPhase::Gap {
            next_index: 1,
            remaining: 0.0,
        };
        assert_eq!(phase_text(&resting, 3), "Show 2 in 0 s");
        assert_eq!(current(&resting), Some(1));
        let taken_out = |next_index| PlaylistPhase::PlayingRemoved {
            next_index,
            gap_seconds: 5.0,
        };
        assert_eq!(
            phase_text(&taken_out(1), 3),
            "Playing a show that is off the list, then show 2"
        );
        assert!(phase_text(&taken_out(3), 3).ends_with("then the end"));
        assert_eq!(current(&taken_out(1)), None);
        assert_eq!(phase_text(&PlaylistPhase::Finished, 3), "Finished");
        assert_eq!(current(&PlaylistPhase::Idle), None);
    }
}
