//! Inspectors for ambient-oriented clock, notifications glow, and banner sources.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::project::{
    BannerEntrance, BannerLook, BannerStyle, ClockFace, FrameHarmony, PictureFrame, SourceKind,
    NOTICE_IMAGE_PEAK, OWN_SOURCE, PICTURE_SCALE_RANGE,
};

/// A clock's settings in the content inspector: its face, seconds, 12 or 24 hours and colour.
/// The clock on the wall follows at once; nothing is reopened.
pub fn clock_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::Clock {
        face,
        seconds,
        hours24,
        color,
        glow,
        wide,
    } = kind
    else {
        return;
    };
    ui.separator();
    let mut chosen = *face;
    egui::ComboBox::from_label("Clock face")
        .selected_text(chosen.label())
        .show_ui(ui, |ui| {
            for f in ClockFace::ALL {
                ui.selectable_value(&mut chosen, f, f.label());
            }
        });
    let mut secs = *seconds;
    ui.checkbox(&mut secs, "Show seconds");
    let mut h24 = *hours24;
    ui.add_enabled(
        matches!(chosen, ClockFace::Digital | ClockFace::Pulse),
        egui::Checkbox::new(&mut h24, "24 hours"),
    );
    let mut is_wide = *wide;
    ui.add_enabled(
        chosen == ClockFace::Digital,
        egui::Checkbox::new(&mut is_wide, "Wide digits"),
    )
    .on_hover_text("For a wide place: the digits fill it instead of sitting in a square.");
    let mut halo = *glow;
    ui.horizontal(|ui| {
        let label = ui.label("Clock glow");
        ui.add(egui::Slider::new(&mut halo, 0.0..=1.0).show_value(false))
            .labelled_by(label.id);
    });
    let mut c = *color;
    ui.horizontal(|ui| {
        ui.label("Clock colour");
        ui.color_edit_button_rgba_unmultiplied(&mut c);
    });
    let moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    let restyled = is_wide != *wide || (halo - glow).abs() > f32::EPSILON;
    if chosen != *face || secs != *seconds || h24 != *hours24 || moved || restyled {
        let new = SourceKind::Clock {
            face: chosen,
            seconds: secs,
            hours24: h24,
            color: c,
            glow: halo,
            wide: is_wide,
        };
        if id.starts_with(OWN_SOURCE) {
            // A clock made for an ambient piece: it can be restyled while live.
            let id = id.to_string();
            editor.edit_ambient(|p| {
                if let Some(s) = p.sources.iter_mut().find(|s| s.id == id) {
                    s.kind = new;
                }
            });
        } else {
            editor.edit_source(id, |k| *k = new);
        }
    }
}

/// A notifications glow's brightness cap and colour. Its timing is the banner's.
pub fn notice_glow_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::NoticeGlow { color, peak, .. } = kind else {
        return;
    };
    ui.separator();
    let mut top = *peak;
    ui.horizontal(|ui| {
        let label = ui.label("Glow brightness");
        ui.add(egui::Slider::new(&mut top, 0.0..=1.0))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "The brightest it gets at a notification. OSC: /source/{id}/peak"
            ));
    });
    let mut c = *color;
    ui.horizontal(|ui| {
        ui.label("Glow colour");
        ui.color_edit_button_rgba_unmultiplied(&mut c);
    });
    let moved = c
        .iter()
        .zip(color.iter())
        .any(|(a, b)| (a - b).abs() > f32::EPSILON);
    if moved || (top - peak).abs() > f32::EPSILON {
        let mut new = kind.clone();
        if let SourceKind::NoticeGlow { color, peak, .. } = &mut new {
            *color = c;
            *peak = top;
        }
        if id.starts_with(OWN_SOURCE) {
            let id = id.to_string();
            editor.edit_ambient(|p| {
                if let Some(s) = p.sources.iter_mut().find(|s| s.id == id) {
                    s.kind = new;
                }
            });
        } else {
            editor.edit_source(id, |k| *k = new);
        }
    }
}

/// A notifications banner's pictures: shown or not (for privacy), how bright and how big they
/// get, their frame and its colour rule, and whether the words take the frame's colour.
pub fn notice_controls(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    let SourceKind::Notifications {
        images,
        image_peak,
        picture,
        banner,
        ..
    } = kind
    else {
        return;
    };
    ui.separator();
    let mut words = *banner;
    banner_controls(ui, id, &mut words);
    let mut show = *images;
    ui.checkbox(&mut show, "Show notification pictures")
        .on_hover_text(format!(
            "A message's photo or GIF scrolls at the head of its words. Off keeps pictures              off the wall. OSC: /source/{id}/images"
        ));
    let mut top = *image_peak;
    let mut look = *picture;
    ui.add_enabled_ui(show, |ui| {
        ui.horizontal(|ui| {
            let label = ui.label("Picture brightness");
            ui.add(egui::Slider::new(&mut top, 0.0..=1.0))
                .labelled_by(label.id)
                .on_hover_text(format!(
                    "The brightest a picture gets, so a white photo cannot light the room.                      OSC: /source/{id}/image_peak"
                ));
        });
        picture_controls(ui, id, &mut look);
    });
    if show != *images
        || (top - image_peak).abs() > f32::EPSILON
        || look != *picture
        || words != *banner
    {
        let mut new = kind.clone();
        if let SourceKind::Notifications {
            images,
            image_peak,
            picture,
            banner,
            ..
        } = &mut new
        {
            *images = show;
            *image_peak = top;
            *picture = look;
            *banner = words;
        }
        if id.starts_with(OWN_SOURCE) {
            let id = id.to_string();
            editor.edit_ambient(|p| {
                if let Some(s) = p.sources.iter_mut().find(|s| s.id == id) {
                    s.kind = new;
                }
            });
        } else {
            editor.edit_source(id, |k| *k = new);
        }
    }
}

/// How a banner draws its words: its style, its entrance, its plate and its app colours.
fn banner_controls(ui: &mut egui::Ui, id: &str, look: &mut BannerLook) {
    egui::ComboBox::from_label("Banner style")
        .selected_text(look.style.label())
        .show_ui(ui, |ui| {
            for s in BannerStyle::ALL {
                ui.selectable_value(&mut look.style, s, s.label());
            }
        })
        .response
        .on_hover_text(format!(
            "Rich: the app's name in a chip of its own colour, the title bold, a faint plate              and an entrance. Plain: one line, as the banner first was. OSC: /source/{id}/style"
        ));
    let rich = look.style == BannerStyle::Rich;
    ui.add_enabled_ui(rich, |ui| {
        egui::ComboBox::from_label("Banner entrance")
            .selected_text(look.entrance.label())
            .show_ui(ui, |ui| {
                for e in BannerEntrance::ALL {
                    ui.selectable_value(&mut look.entrance, e, e.label());
                }
            })
            .response
            .on_hover_text(format!(
                "How a new notification comes in on its first pass, in under a second.                  OSC: /source/{id}/entrance"
            ));
        ui.checkbox(&mut look.plate, "Backing plate behind the words")
            .on_hover_text(format!(
                "A faint wash of the app's colour behind the words, so they read on a grey                  wall. OSC: /source/{id}/plate"
            ));
        ui.checkbox(&mut look.app_colours, "A colour for each app")
            .on_hover_text(format!(
                "Each app's name and accents in its own colour, the same every time. Off,                  every app is amber. OSC: /source/{id}/app_colours"
            ));
    });
}

/// A banner picture's size, its frame and the frame's colour rule.
fn picture_controls(ui: &mut egui::Ui, id: &str, look: &mut PictureFrame) {
    let (lo, hi) = PICTURE_SCALE_RANGE;
    ui.horizontal(|ui| {
        let label = ui.label("Picture size");
        ui.add(egui::Slider::new(&mut look.picture_scale, lo..=hi))
            .labelled_by(label.id)
            .on_hover_text(format!(
                "How much of the band's height the picture and its frame fill.                  OSC: /source/{id}/picture_scale"
            ));
    });
    ui.checkbox(&mut look.frame, "Frame notification pictures")
        .on_hover_text(format!(
            "A dark mat and a thin frame round the picture, in a colour taken from it.              OSC: /source/{id}/frame"
        ));
    ui.add_enabled_ui(look.frame, |ui| {
        egui::ComboBox::from_label("Frame colour")
            .selected_text(look.frame_harmony.label())
            .show_ui(ui, |ui| {
                for h in FrameHarmony::ALL {
                    ui.selectable_value(&mut look.frame_harmony, h, h.label());
                }
            })
            .response
            .on_hover_text(format!(
                "How the frame's colour is found from the picture's accent colour.                  OSC: /source/{id}/frame_harmony"
            ));
        ui.checkbox(&mut look.text_follows_frame, "Words follow the frame colour")
            .on_hover_text(format!(
                "The words take the frame's hue, lighter, so picture, frame and words read                  as one. OSC: /source/{id}/text_follows_frame"
            ));
    });
}
