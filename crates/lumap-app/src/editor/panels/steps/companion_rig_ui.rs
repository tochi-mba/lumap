//! Companion studio, Appearance & Rig: the animated face (`AvatarRig`). A sprite sheet (one row
//! per mood; idle, blink, talk-mid and talk-open across) or separate layers (head, eyes open and
//! shut, mouth shut and open) that blink, lip-sync and bob in place of the still portrait.

use super::super::super::Editor;
use super::super::Actions;
use eframe::egui::{self, RichText};
use lumap_core::companion::{AvatarRig, CompanionCommand, LayeredRig, SpriteSheetRig};

/// The picker's label.
pub const RIG_PICKER: &str = "Face animation";
/// No rig: the still portrait (or the drawn face).
pub const RIG_NONE: &str = "Still face";
/// A sprite-sheet rig.
pub const RIG_SHEET: &str = "Sprite sheet";
/// A layered rig.
pub const RIG_LAYERED: &str = "Layered parts";

/// One image of a rig, picked with a file dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RigSlot {
    /// The sprite sheet.
    Sheet,
    /// The layered rig's head.
    Base,
    /// Eyes open.
    EyesOpen,
    /// Eyes shut (blink).
    EyesClosed,
    /// Mouth shut.
    MouthClosed,
    /// Mouth open (talking).
    MouthOpen,
}

impl RigSlot {
    /// The layered rig's parts, in the order they are listed.
    pub const LAYERS: [Self; 5] = [
        Self::Base,
        Self::EyesOpen,
        Self::EyesClosed,
        Self::MouthClosed,
        Self::MouthOpen,
    ];

    /// Field label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sheet => "Sprite sheet image",
            Self::Base => "Head layer",
            Self::EyesOpen => "Eyes open layer",
            Self::EyesClosed => "Eyes shut layer",
            Self::MouthClosed => "Mouth shut layer",
            Self::MouthOpen => "Mouth open layer",
        }
    }

    /// A rig of this slot's kind with nothing set yet.
    #[must_use]
    pub fn empty_rig(self) -> AvatarRig {
        if self == Self::Sheet {
            AvatarRig::SpriteSheet(SpriteSheetRig::default())
        } else {
            AvatarRig::Layered(LayeredRig::default())
        }
    }

    fn field(self, rig: &mut AvatarRig) -> Option<&mut String> {
        match (self, rig) {
            (Self::Sheet, AvatarRig::SpriteSheet(s)) => Some(&mut s.path),
            (Self::Base, AvatarRig::Layered(l)) => Some(&mut l.base_path),
            (Self::EyesOpen, AvatarRig::Layered(l)) => Some(&mut l.eyes_open_path),
            (Self::EyesClosed, AvatarRig::Layered(l)) => Some(&mut l.eyes_closed_path),
            (Self::MouthClosed, AvatarRig::Layered(l)) => Some(&mut l.mouth_closed_path),
            (Self::MouthOpen, AvatarRig::Layered(l)) => Some(&mut l.mouth_open_path),
            _ => None,
        }
    }

    /// Puts `path` in this slot of `rig`, turning it into this slot's kind of rig first when it
    /// is the other kind.
    pub fn set(self, rig: &mut AvatarRig, path: String) {
        if self.field(rig).is_none() {
            *rig = self.empty_rig();
        }
        if let Some(f) = self.field(rig) {
            *f = path;
        }
    }
}

/// Which kind of rig, for the picker.
fn kind_label(rig: Option<&AvatarRig>) -> &'static str {
    match rig {
        None => RIG_NONE,
        Some(AvatarRig::SpriteSheet(_)) => RIG_SHEET,
        Some(AvatarRig::Layered(_)) => RIG_LAYERED,
    }
}

/// The rig section of the Appearance & Rig tab.
pub fn rig_section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.add_space(6.0);
    crate::theme::section_header(ui, "Animated face");
    let current = editor.project.companion.avatar_rig.clone();
    let mut picked = kind_label(current.as_ref());
    egui::ComboBox::from_label(RIG_PICKER)
        .selected_text(picked)
        .show_ui(ui, |ui| {
            for k in [RIG_NONE, RIG_SHEET, RIG_LAYERED] {
                ui.selectable_value(&mut picked, k, k);
            }
        });
    if picked != kind_label(current.as_ref()) {
        let rig = match picked {
            RIG_SHEET => Some(AvatarRig::SpriteSheet(SpriteSheetRig::default())),
            RIG_LAYERED => Some(AvatarRig::Layered(LayeredRig::default())),
            _ => None,
        };
        editor.apply_companion_command(CompanionCommand::SetAvatarRig(rig));
        return;
    }
    let Some(mut rig) = current else {
        ui.label(
            RichText::new(
                "A sprite sheet or separate face layers make the face blink, talk and bob.",
            )
            .weak()
            .small(),
        );
        return;
    };
    let before = rig.clone();
    let mut commit = false;
    match &mut rig {
        AvatarRig::SpriteSheet(sheet) => {
            path_row(ui, RigSlot::Sheet, &mut sheet.path, actions, &mut commit);
            ui.horizontal_wrapped(|ui| {
                commit |= count(ui, "Sheet columns", &mut sheet.cols);
                commit |= count(ui, "Sheet rows", &mut sheet.rows);
            });
            ui.label(
                RichText::new(
                    "Columns: idle, blink, talk, talk open. Rows: one per mood, Neutral first.",
                )
                .weak()
                .small(),
            );
            commit |= motion(
                ui,
                &mut sheet.blink_interval,
                &mut sheet.talk_fps,
                &mut sheet.head_bob,
            );
        }
        AvatarRig::Layered(layers) => {
            let mut whole = AvatarRig::Layered(std::mem::take(layers));
            for slot in RigSlot::LAYERS {
                if let Some(value) = slot.field(&mut whole) {
                    path_row(ui, slot, value, actions, &mut commit);
                }
            }
            if let AvatarRig::Layered(l) = whole {
                *layers = l;
            }
            commit |= motion(
                ui,
                &mut layers.blink_interval,
                &mut layers.talk_fps,
                &mut layers.head_bob,
            );
        }
    }
    if rig != before {
        editor.companion_settings_live(commit, |c| c.avatar_rig = Some(rig));
    } else if commit {
        editor.commit();
    }
}

/// An image path field with a Browse button that opens a file dialog.
fn path_row(
    ui: &mut egui::Ui,
    slot: RigSlot,
    value: &mut String,
    actions: &mut Actions,
    commit: &mut bool,
) {
    ui.horizontal_wrapped(|ui| {
        let lbl = ui.label(slot.label());
        let r = ui
            .add(egui::TextEdit::singleline(value).desired_width(150.0))
            .labelled_by(lbl.id);
        *commit |= r.lost_focus();
        let browse = ui.small_button("Browse");
        browse.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("Browse {}", slot.label().to_ascii_lowercase()),
            )
        });
        if browse.clicked() {
            actions.pick_companion_rig = Some(slot);
        }
    });
}

/// A whole-number field (`1..=32`); returns whether an edit finished.
fn count(ui: &mut egui::Ui, label: &str, n: &mut u32) -> bool {
    let lbl = ui.label(label);
    let r = ui
        .add(egui::DragValue::new(n).range(1..=32).speed(0.1))
        .labelled_by(lbl.id);
    r.drag_stopped() || r.lost_focus()
}

/// Blink, talk speed and head bob; returns whether an edit finished.
fn motion(ui: &mut egui::Ui, blink: &mut f32, talk: &mut f32, bob: &mut f32) -> bool {
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        for (value, range, text) in [
            (blink, 0.0..=10.0, "Blink every (s)"),
            (talk, 1.0..=24.0, "Talk frames/s"),
            (bob, 0.0..=0.15, "Head bob"),
        ] {
            let r = ui.add(egui::Slider::new(value, range).text(text));
            done |= r.drag_stopped() || r.lost_focus();
        }
    });
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slots_fill_their_rig_and_switch_its_kind() {
        let mut rig = RigSlot::Sheet.empty_rig();
        RigSlot::Sheet.set(&mut rig, "sheet.png".into());
        assert!(matches!(&rig, AvatarRig::SpriteSheet(s) if s.path == "sheet.png"));
        // A layer turns a sprite sheet into a layered rig.
        RigSlot::MouthOpen.set(&mut rig, "mouth.png".into());
        let AvatarRig::Layered(l) = &rig else {
            panic!("expected layers")
        };
        assert_eq!(l.mouth_open_path, "mouth.png");
        assert!(l.base_path.is_empty());
        for slot in RigSlot::LAYERS {
            RigSlot::set(slot, &mut rig, slot.label().into());
        }
        let AvatarRig::Layered(l) = &rig else {
            panic!("expected layers")
        };
        assert_eq!(l.eyes_closed_path, RigSlot::EyesClosed.label());
        assert_eq!(kind_label(Some(&rig)), RIG_LAYERED);
        assert_eq!(kind_label(None), RIG_NONE);
    }
}
