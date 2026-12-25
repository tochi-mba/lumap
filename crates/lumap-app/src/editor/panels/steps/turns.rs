//! The controls of pictures that take turns on a surface: how long each is up, and the order.

use super::super::super::Editor;
use super::super::apply_source_drag;
use eframe::egui::{self, RichText};
use lumap_core::project::turns::{LONGEST_TURN, SHORTEST_TURN};
use lumap_core::project::{SourceKind, Turns};

/// The label of how long each picture is up.
pub const EACH_UP_FOR: &str = "Each is up for";

/// Controls of the source `id`, whose pictures take turns.
pub fn controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, turns: &Turns) {
    ui.separator();
    let mut seconds = turns.every();
    ui.horizontal(|ui| {
        let label = ui.label(EACH_UP_FOR);
        let r = ui
            .add(
                egui::DragValue::new(&mut seconds)
                    .range(SHORTEST_TURN..=LONGEST_TURN)
                    .speed(0.1)
                    .max_decimals(1)
                    .suffix(" seconds"),
            )
            .labelled_by(label.id);
        apply_source_drag(editor, id, &r, |k| {
            if let SourceKind::Turns(turns) = k {
                turns.seconds = seconds;
            }
        });
    });
    let up = turns.at(editor.sources.time()).map(|t| t.now.to_string());
    let mut earlier = None;
    for (i, of) in turns.of.iter().enumerate() {
        ui.horizontal(|ui| {
            let now = up.as_deref() == Some(of.as_str());
            let text = if now {
                format!("{}. {of}, up now", i + 1)
            } else {
                format!("{}. {of}", i + 1)
            };
            ui.add(egui::Label::new(text).truncate());
            if i > 0 {
                let r = ui
                    .small_button("Earlier")
                    .on_hover_text(format!("Show {of} before the one above it"));
                r.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        ui.is_enabled(),
                        format!("Earlier: {of}"),
                    )
                });
                if r.clicked() {
                    earlier = Some(i);
                }
            }
        });
    }
    if let Some(i) = earlier {
        editor.edit_source(id, |k| {
            if let SourceKind::Turns(turns) = k {
                turns.of.swap(i - 1, i);
            }
        });
    }
    ui.label(
        RichText::new(
            "Each picture changes softly into the next, round and round. A film has the same \
             time as a photo and goes on where it was when its turn comes again.",
        )
        .weak()
        .small(),
    );
}
