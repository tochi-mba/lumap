//! Surface values that are stored as a fraction (`0..=1`) and shown as a percentage. Only the
//! words on screen change: the project file, OSC, MIDI, cues and undo all keep the fraction.

use super::super::super::Editor;
use super::super::finish_drag;
use eframe::egui;
use lumap_core::params::ParamValue;

/// What Opacity is, for its tooltip.
pub const OPACITY_HINT: &str =
    "How solid this surface is: 100% covers what is behind it, 0% cannot be seen.";

/// What Level is, for its tooltip: the brightness trim that Even out bright and pale sets.
pub const LEVEL_HINT: &str = "Brightness trim for this surface: 100% is full brightness. \
     Even out bright and pale (in Tools, above the canvas) sets it from the scan so a pale surface does \
     not glare beside a dark one. Change it here by hand.";

/// What Feather is, for its tooltip.
pub const FEATHER_HINT: &str =
    "How soft the edge of this shape is: 0% is a hard edge, more fades it out.";

/// A stored fraction as a whole percentage: `0.8` is "80%".
#[must_use]
pub fn percent_text(value: f64) -> String {
    format!("{:.0}%", value * 100.0)
}

/// A typed percentage as the fraction to store: "80", "80%" and " 80 % " are all `0.8`.
/// `None` when it is not a number.
#[must_use]
pub fn parse_percent(text: &str) -> Option<f64> {
    let number = text.trim().trim_end_matches('%').trim_end();
    number
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(|v| v / 100.0)
}

/// A slider for a parameter stored as a fraction, shown and typed as a percentage, with a
/// tooltip saying what it is. It edits the way every parameter slider does (`set_param` while
/// it moves, one undo step when it stops), so what is stored stays `0..=1`.
pub fn percent_slider(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    label: &str,
    address: &str,
    hint: &str,
) {
    let mut value = editor
        .get_param(address)
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let r = ui
        .add(
            egui::Slider::new(&mut value, 0.0..=1.0)
                .text(label)
                .custom_formatter(|v, _| percent_text(v))
                .custom_parser(parse_percent),
        )
        .on_hover_text(hint);
    super::super::param_menu::param_menu(&r, editor, address, Some((0.0, 1.0)), percent_text);
    if super::super::param_menu::moved(&r) {
        editor.set_param(address, ParamValue::Number(value));
    }
    finish_drag(editor, &r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fraction_reads_as_a_whole_percentage() {
        assert_eq!(percent_text(0.0), "0%");
        assert_eq!(percent_text(0.8), "80%");
        assert_eq!(percent_text(1.0), "100%");
        // A cut-out's feather runs to 0.3: it reads as 30%, not as a third of a slider.
        assert_eq!(percent_text(0.3), "30%");
        assert_eq!(percent_text(0.074), "7%");
    }

    #[test]
    fn a_typed_percentage_is_stored_as_the_fraction() {
        assert_eq!(parse_percent("80"), Some(0.8));
        assert_eq!(parse_percent("80%"), Some(0.8));
        assert_eq!(parse_percent(" 80 % "), Some(0.8));
        assert_eq!(parse_percent("12.5%"), Some(0.125));
        assert_eq!(parse_percent("0"), Some(0.0));
        assert_eq!(parse_percent(""), None);
        assert_eq!(parse_percent("%"), None);
        assert_eq!(parse_percent("half"), None);
        assert_eq!(parse_percent("NaN"), None);
        assert_eq!(parse_percent("inf%"), None);
        // What is shown parses back to what is stored, to the whole percent.
        for stored in [0.0, 0.25, 0.8, 1.0] {
            assert_eq!(parse_percent(&percent_text(stored)), Some(stored));
        }
    }

    #[test]
    fn the_tooltips_say_what_each_value_is() {
        assert!(LEVEL_HINT.contains("Even out bright and pale"));
        assert!(LEVEL_HINT.contains("Brightness"));
        assert!(OPACITY_HINT.contains("100%"));
        for hint in [OPACITY_HINT, LEVEL_HINT, FEATHER_HINT] {
            assert!(hint.is_ascii(), "{hint}");
        }
    }
}
