//! The right-click menu of a source's colour button. A colour is four live values
//! (`/source/<id>/color/r|g|b|a`), so it has no single address to learn: its menu puts all
//! four back to a fresh source's colour as one undo step, and copies the four addresses.

use super::super::super::Editor;
use super::{fresh_kind, LOCKED_LIVE, NO_DEFAULT};
use eframe::egui;
use lumap_core::project::{colour_paths, SourceColour, SourceKind};

/// Puts the colour back to a fresh source's, as one undo step.
pub const RESET_COLOUR: &str = "Reset colour";
/// Copies the colour's four OSC addresses, one per line.
pub const COPY_COLOUR_OSC: &str = "Copy colour's OSC paths";
/// Why Reset colour is greyed out when the colour is a fresh source's already.
pub const COLOUR_AT_DEFAULT: &str = "It is a new source's colour already.";

/// What the status line says once the four addresses are copied.
#[must_use]
pub fn copied_colour_status(id: &str) -> String {
    format!("Copied the four colour OSC paths of {id}")
}

/// The colour a fresh source of `kind`'s sort starts with (`auto` for a panel that follows its
/// style); `None` for a kind whose colour is its whole point (a solid) or that has no colour.
#[must_use]
pub fn fresh_colour(kind: &SourceKind) -> Option<SourceColour> {
    kind.colour()?;
    if let Some(fresh) = fresh_kind(kind) {
        return fresh.colour();
    }
    if let SourceKind::Room { effect, .. } = kind {
        return Some(SourceColour::Rgba(effect.default_color()));
    }
    // A generator needs its pattern, and paint and room edges their projector, to be read from
    // a file; their tint, stroke and line colours all start white.
    matches!(
        kind,
        SourceKind::Generator { .. } | SourceKind::Paint { .. } | SourceKind::RoomEdges { .. }
    )
    .then_some(SourceColour::Rgba([1.0; 4]))
}

/// Attaches the colour menu to `r`, the response of source `id`'s colour button.
pub(in crate::editor::panels) fn colour_menu(r: &egui::Response, editor: &mut Editor, id: &str) {
    // Its own id: egui's colour button keeps its picker under the default `<button>.popup`,
    // and sharing it would open the picker with this menu.
    egui::Popup::context_menu(r)
        .id(r.id.with("lumap_colour_menu"))
        .show(|ui| colour_items(ui, editor, id));
}

fn colour_items(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    ui.label(
        egui::RichText::new(format!("Colour /source/{id}/color"))
            .weak()
            .small(),
    );
    let kind = editor.project.source(id).map(|s| s.kind.clone());
    let current = kind.as_ref().and_then(SourceKind::colour);
    let fresh = kind.as_ref().and_then(fresh_colour);
    let at_default = matches!((current, fresh), (Some(c), Some(f)) if c.same(f));
    let live = editor.show_mode;
    let why = if fresh.is_none() {
        NO_DEFAULT
    } else if live {
        LOCKED_LIVE
    } else {
        COLOUR_AT_DEFAULT
    };
    if ui
        .add_enabled(
            fresh.is_some() && !live && !at_default,
            egui::Button::new(RESET_COLOUR),
        )
        .on_hover_text("All four parts back to a new source's colour, as one undo step")
        .on_disabled_hover_text(why)
        .clicked()
    {
        if let Some(f) = fresh {
            editor.edit_source(id, |k| {
                k.set_colour(f);
            });
        }
        ui.close();
    }
    ui.separator();
    if ui
        .button(COPY_COLOUR_OSC)
        .on_hover_text("Copy the red, green, blue and alpha addresses, one per line")
        .clicked()
    {
        ui.ctx().copy_text(colour_paths(id));
        editor.status = copied_colour_status(id);
        ui.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::{DeviceStatus, WidgetConfig};

    #[test]
    fn a_fresh_colour_is_a_new_source_of_the_kind() {
        let widget = SourceKind::Widget(WidgetConfig {
            color: [0.1; 4],
            ..WidgetConfig::default()
        });
        assert_eq!(
            fresh_colour(&widget),
            Some(SourceColour::Rgba(WidgetConfig::default().color))
        );
        let status = SourceKind::DeviceStatus(DeviceStatus {
            color: Some([0.2; 4]),
            ..DeviceStatus::default()
        });
        assert_eq!(
            fresh_colour(&status),
            Some(SourceColour::Auto),
            "back to the style's own"
        );
        let generator = SourceKind::Generator {
            pattern: lumap_core::project::GeneratorKind::ALL[0],
            speed: 1.0,
            color: [0.3; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        };
        assert_eq!(fresh_colour(&generator), Some(SourceColour::Rgba([1.0; 4])));
        // Each room effect starts in its own colour; paint and room edges start white.
        for effect in lumap_core::project::RoomEffect::ALL {
            let room = SourceKind::Room {
                projector: "left".into(),
                effect,
                color: [0.2; 4],
                speed: 1.0,
                text: String::new(),
                tuning: lumap_core::project::RoomTuning::default(),
            };
            let own = SourceColour::Rgba(effect.default_color());
            assert_eq!(fresh_colour(&room), Some(own), "{effect:?}");
        }
        let edges = SourceKind::RoomEdges {
            projector: "left".into(),
            color: [0.2; 4],
            speed: 1.0,
        };
        assert_eq!(fresh_colour(&edges), Some(SourceColour::Rgba([1.0; 4])));
        assert_eq!(fresh_colour(&SourceKind::Solid { color: [0.5; 4] }), None);
        assert_eq!(
            fresh_colour(&SourceKind::TestPattern {
                pattern: lumap_core::project::TestPattern::Grid
            }),
            None
        );
        assert!(RESET_COLOUR.is_ascii() && COPY_COLOUR_OSC.is_ascii());
        assert_eq!(
            copied_colour_status("w"),
            "Copied the four colour OSC paths of w"
        );
    }
}
