//! Step 4, Show: the Ambient card. What the room shows between shows: switched on or off, how
//! long it waits, and its pieces, each sitting on a mapped surface. Every control here works
//! while live, because a room that is always on is always live.

use super::super::super::state::ambient::Content;
use super::super::super::Editor;
use super::super::Actions;
pub use super::ambient_inspectors::{clock_controls, notice_controls, notice_glow_controls};
use super::ambient_sections::{add_row, ambient_tuning_section};
use eframe::egui::{self, RichText};
use lumap_core::ambient::Phase;
use lumap_core::project::{
    BannerLook, BannerStyle, ClockFace, PictureFrame, SourceKind, NOTICE_IMAGE_PEAK, OWN_SOURCE,
};

mod pieces;

/// What the pill on the card says, and whether it is lit.
pub fn pill(editor: &Editor) -> (String, bool) {
    let s = editor.ambient_standing();
    match (s.phase, s.next_in) {
        (Phase::On | Phase::FadingIn, _) => ("On".into(), true),
        (Phase::FadingOut, _) => ("Leaving".into(), true),
        _ if s.held => ("Held off".into(), false),
        (Phase::Waiting, Some(t)) => (format!("In {:.0} s", t.ceil()), false),
        _ if editor.project.ambient.pieces.is_empty() => ("Empty".into(), false),
        _ if !s.enabled => ("By hand".into(), false),
        _ => ("Standing by".into(), false),
    }
}

/// What the menu calls a piece with no hours of its own.
const ALL_DAY: &str = "All day";

/// The things a piece can show, by the name the menu gives them.
pub(super) fn choices(editor: &Editor) -> Vec<(String, Content)> {
    let clock = |face| {
        Content::Kind(SourceKind::Clock {
            face,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide: false,
        })
    };
    // The glow keeps time with the show's banner, so it takes the banner's timing.
    let (speed, passes, wide, images, style) = editor
        .project
        .sources
        .iter()
        .find_map(|s| match s.kind {
            SourceKind::Notifications {
                speed,
                passes,
                wide,
                images,
                banner,
                ..
            } => Some((speed, passes, wide, images, banner.style)),
            _ => None,
        })
        .unwrap_or((2.5, 2, 4.0, true, BannerStyle::Rich));
    let mut all = vec![
        ("Clock with hands".to_string(), clock(ClockFace::Analog)),
        ("Clock with digits".to_string(), clock(ClockFace::Digital)),
        ("Orbit clock".to_string(), clock(ClockFace::Orbit)),
        ("Pulse clock".to_string(), clock(ClockFace::Pulse)),
        (
            "Notifications banner".to_string(),
            Content::Kind(SourceKind::Notifications {
                speed: 2.5,
                color: [1.0; 4],
                passes: 2,
                wide: 4.0,
                images: true,
                image_peak: NOTICE_IMAGE_PEAK,
                picture: PictureFrame::default(),
                banner: BannerLook::default(),
            }),
        ),
        (
            "Notifications glow".to_string(),
            Content::Kind(SourceKind::NoticeGlow {
                color: [1.0, 0.82, 0.55, 1.0],
                peak: 0.6,
                speed,
                passes,
                wide,
                images,
                style,
            }),
        ),
    ];
    all.extend(lumap_core::project::NowPlayingStyle::ALL.map(|style| {
        (
            format!("Now playing, {}", style.label().to_lowercase()),
            Content::Kind(SourceKind::NowPlaying(lumap_core::project::NowPlaying {
                style,
                ..Default::default()
            })),
        )
    }));
    all.extend(lumap_core::project::StatusStyle::ALL.map(|style| {
        (
            format!("Device status, {}", style.label().to_lowercase()),
            Content::Kind(SourceKind::DeviceStatus(
                lumap_core::project::DeviceStatus {
                    style,
                    ..Default::default()
                },
            )),
        )
    }));
    all.extend(lumap_core::looks::LOOKS.iter().map(|l| {
        (
            format!("Look: {}", l.name),
            Content::Look(l.name.to_string()),
        )
    }));
    all.extend(
        editor
            .project
            .sources
            .iter()
            .filter(|s| !s.id.starts_with(OWN_SOURCE))
            .map(|s| (format!("Content: {}", s.id), Content::Source(s.id.clone()))),
    );
    all
}

/// What a piece shows, in a few words.
fn shows(editor: &Editor, source: &str) -> String {
    match editor.project.source(source).map(|s| &s.kind) {
        Some(SourceKind::Clock { face, .. }) => format!("clock, {}", face.label().to_lowercase()),
        Some(kind) if source.starts_with(OWN_SOURCE) => kind.label().to_string(),
        Some(_) => source.to_string(),
        None => format!("{source} (missing)"),
    }
}

/// The room's mute for the ambient scene's sounds, wherever the show is run from: shown once a
/// piece has a sound. M does the same.
pub fn sound_toggle(ui: &mut egui::Ui, editor: &mut Editor) {
    let a = &editor.project.ambient;
    if !a.pieces.iter().any(|p| p.sound.is_some()) {
        return;
    }
    let mut on = a.sound;
    let playing = editor.ambient_sound.sounding().len();
    let tip = if on {
        format!("The ambient scene's sounds are heard ({playing} playing). Click or press M to mute them.")
    } else {
        "The ambient scene's sounds are muted. Click or press M to hear them.".to_string()
    };
    if ui
        .toggle_value(&mut on, "Ambient sound")
        .on_hover_text(tip)
        .changed()
    {
        editor.ambient_settings(|a| a.sound = on);
    }
}

/// The card's body, organised action-first: Preview / Use Wall / Presets at the top,
/// pieces on your wall in the middle, and timing/style/daylight controls below.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let a = editor.project.ambient.clone();
    ui.horizontal_wrapped(|ui| {
        let showing = editor.ambient.asked_for() || editor.ambient.showing();
        let drawable = editor.current_ambient_drawable();
        let text = if showing {
            "Send ambient away"
        } else {
            "Show ambient now"
        };
        if ui
            .add_enabled_ui(drawable, |ui| crate::theme::primary_button(ui, text))
            .inner
            .on_hover_text("Also the A key, /ambient/on over OSC and the phone remote.")
            .on_disabled_hover_text(
                "Add a piece below (or press Use what is on the wall) so there is something to show.",
            )
            .clicked()
        {
            editor.ambient_toggle();
        }
        if ui
            .button("Use what is on the wall")
            .on_hover_text(
                "One piece for every surface that is lit now, showing what it shows now.",
            )
            .clicked()
        {
            editor.ambient_keep_wall();
        }
    });
    let mut enabled = a.enabled;
    if ui
        .checkbox(&mut enabled, "Show between shows")
        .on_hover_text("While live, the ambient scene comes by itself whenever the room is quiet.")
        .changed()
    {
        editor.ambient_settings(|a| a.enabled = enabled);
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Quick presets").weak().small());
        for preset in [
            super::super::super::state::ambient::AmbientPreset::WarmRoom,
            super::super::super::state::ambient::AmbientPreset::DeskFocus,
            super::super::super::state::ambient::AmbientPreset::CalmNight,
        ] {
            if ui
                .small_button(preset.label())
                .on_hover_text("Sets up surfaces, clock/looks, and shows Ambient live right away")
                .clicked()
            {
                actions.ambient_preset = Some(preset);
            }
        }
        if !a.pieces.is_empty()
            && ui
                .small_button("Clear ambient")
                .on_hover_text("Remove every piece from the ambient scene")
                .clicked()
        {
            editor.ambient_clear();
        }
    });
    ui.add_space(4.0);
    crate::theme::section_header(ui, "Pieces on your wall");
    if a.pieces.is_empty() {
        crate::theme::empty_state(
            ui,
            "Nothing in the ambient scene yet",
            "Pick a preset above, click Use what is on the wall, or add a clock/look below.",
        );
    }
    let today_sun = editor.today_sun();
    pieces::list(ui, editor, &a, today_sun, actions);
    ui.add_space(6.0);
    add_row(ui, editor);
    ui.add_space(6.0);
    super::ambient_widgets::gallery_ui(ui, editor);
    ui.add_space(8.0);
    crate::theme::section_header(ui, "Timing, style & daylight");
    ambient_tuning_section(ui, editor, &a, today_sun, actions);
}
