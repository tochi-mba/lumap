//! What the selected cue sets beyond a stored look: addresses written in the show file by hand,
//! or put there by *Remix look*. Folded away on its card in the cue list, and not there at all
//! for a cue that has none.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_session::plain_words;

/// The name of the fold for a cue with `n` of them.
#[must_use]
pub fn heading(n: usize) -> String {
    let things = if n == 1 { "thing" } else { "things" };
    format!("Also sets {n} more {things}")
}

/// The fold on the card of cue `i`: each one in words, its address on hover.
pub fn fold(ui: &mut egui::Ui, editor: &Editor, i: usize) {
    let kept = editor.cue_keeps(i);
    let Some(cue) = editor.project.cues.get(i).filter(|_| !kept.is_empty()) else {
        return;
    };
    egui::CollapsingHeader::new(heading(kept.len()))
        .id_salt(("lumap-cue-keeps", cue.id.as_str()))
        .default_open(false)
        .show(ui, |ui| {
            ui.label(
                RichText::new(
                    "Saving what is on now into this cue leaves these in it. A colour or a speed \
                     takes what is on now.",
                )
                .weak()
                .small(),
            );
            for address in &kept {
                if let Some(value) = cue.values.get(address) {
                    ui.label(format!(
                        "{}: {}",
                        plain_words::address(address),
                        plain_words::value(value)
                    ))
                    .on_hover_text(address.as_str());
                }
            }
        });
}
