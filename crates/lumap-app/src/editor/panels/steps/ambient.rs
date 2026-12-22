//! Step 4, Show: the Ambient card. What the room shows between shows: switched on or off, how
//! long it waits, and its pieces, each sitting on a mapped surface. Every control here works
//! while live, because a room that is always on is always live.

use super::super::super::state::ambient::Content;
use super::super::super::Editor;
use super::super::Actions;
pub use super::ambient_inspectors::{clock_controls, notice_controls, notice_glow_controls};
use super::ambient_sections::{add_row, ambient_put, ambient_tuning_section};
use eframe::egui;
use lumap_core::ambient::Phase;
use lumap_core::project::{
    BannerLook, BannerStyle, ClockFace, PictureFrame, SourceKind, NOTICE_IMAGE_PEAK, OWN_SOURCE,
};

mod cast_rules;
mod day_strip;
mod focus;
mod followers;
mod grab;
mod health;
mod inspector;
mod menu;
mod night;
pub mod notices;
pub(super) mod piece_audio;
pub mod piece_menu;
mod pieces;
mod presence;
mod quiet;
mod room_canvas;
mod snapshots;
mod studio;
pub(in crate::editor) use room_canvas::canvas_pick;
pub use studio::{live_room, perform_room};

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
        ("Word clock".to_string(), clock(ClockFace::Word)),
        ("Split flap clock".to_string(), clock(ClockFace::SplitFlip)),
        (
            "Sun horizon clock".to_string(),
            clock(ClockFace::SolarHorizon),
        ),
        ("Bauhaus clock".to_string(), clock(ClockFace::Bauhaus)),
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
/// piece has a sound. M does the same while the show is not live.
pub fn sound_toggle(ui: &mut egui::Ui, editor: &mut Editor) {
    let a = &editor.project.ambient;
    if !a.pieces.iter().any(|p| p.sound.is_some()) {
        return;
    }
    let mut on = a.sound;
    let playing = editor.ambient_sound.sounding().len();
    // In a live show M mutes everything, and saves nothing: it is another switch than this one.
    let how = if editor.show_mode { "" } else { " or press M" };
    let tip = if on {
        format!(
            "The ambient scene's sounds are heard ({playing} playing). Click{how} to mute them."
        )
    } else {
        format!("The ambient scene's sounds are muted. Click{how} to hear them.")
    };
    if ui
        .toggle_value(&mut on, "Ambient sound")
        .on_hover_text(tip)
        .changed()
    {
        editor.ambient_settings(|a| a.sound = on);
    }
}

/// One glanceable status strip inside the top card summarizing active Room Mode behaviors
/// without repeating any interactive control names from below.
fn room_status_pills(ui: &mut egui::Ui, editor: &Editor) {
    use crate::editor::state::ambient::NightPhase;
    use crate::theme::{pill_tone, PillTone};

    let night = editor.night_status();
    let slots = &editor.project.followers.slots;
    let grab_on = editor.project.followers.grab.enabled;
    let (_, focus_on) = focus::pill(editor);
    let pin_count = editor.list_memory_pins(false).len();
    let has_any =
        night.phase != NightPhase::Off || !slots.is_empty() || grab_on || focus_on || pin_count > 0;
    if !has_any {
        return;
    }

    ui.horizontal_wrapped(|ui| {
        match night.phase {
            NightPhase::Off => {}
            NightPhase::Scheduled => {
                pill_tone(ui, "Wind-down scheduled", PillTone::Info)
                    .on_hover_text("Evening wind-down warms the room automatically at dusk or bedtime.");
            }
            NightPhase::Manual => {
                pill_tone(ui, "Warm wind-down on", PillTone::Warning)
                    .on_hover_text("Warm evening wind-down and softer sound levels are active.");
            }
            NightPhase::WaitingForShow => {
                pill_tone(ui, night.phase.label(), PillTone::Info)
                    .on_hover_text("The live show plays as it was made. The room warms and dims again when the ambient scene is back on the wall.");
            }
            NightPhase::Asleep => {
                pill_tone(ui, "Room asleep", PillTone::Live)
                    .on_hover_text("Asleep phase is active: walls show only the calm orientation sliver.");
            }
        }
        if !slots.is_empty() {
            let pinned = editor.any_follower_pinned();
            let text = if pinned {
                format!("{} pinned", slots.len())
            } else {
                format!("{} following", slots.len())
            };
            pill_tone(
                ui,
                &text,
                if pinned {
                    PillTone::Warning
                } else {
                    PillTone::Signal
                },
            )
            .on_hover_text(if pinned {
                "One or more Follower screens are locked onto a chosen wall."
            } else {
                "Follower screens automatically follow you toward whichever wall you face."
            });
        }
        if grab_on {
            let summary = editor.active_grab_summary();
            pill_tone(
                ui,
                "Grab active",
                if summary.paused_for_show {
                    PillTone::Warning
                } else {
                    PillTone::Signal
                },
            )
            .on_hover_text(
                "Grab & snap lets you pick up widgets or followers with a hand pinch or controller.",
            );
        }
        let (focus_pill, focus_on) = focus::pill(editor);
        if focus_on {
            pill_tone(ui, focus_pill, PillTone::Warning)
                .on_hover_text("Focus / Do Not Disturb softens wall alerts and pauses distractions.");
        }
        if pin_count > 0 {
            let noun = if pin_count == 1 { "note" } else { "notes" };
            pill_tone(ui, &format!("{pin_count} wall {noun}"), PillTone::Neutral)
                .on_hover_text("Spatial memory pins placed via Companion or Phone Remote.");
        }
    });
}

/// The card's body: the room's one switch and Atmospheres at the top, Your room & wall pieces
/// right below so the layout stays front and center, then grouped Room behaviors (Presence,
/// Follower screens, Grab & snap, Evening wind-down), and Timing, style & daylight at the end.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let a = editor.project.ambient.clone();
    let (status, lit) = pill(editor);
    crate::theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        crate::theme::notice(
            ui,
            &format!("Ambient: {status}"),
            if lit {
                crate::theme::SIGNAL
            } else {
                crate::theme::MUTED
            },
        );
        studio::room_switch(ui, editor);
        studio::first_piece(ui, editor);
        notices::friends(ui, editor);
        room_status_pills(ui, editor);
        health::line(ui, editor);
    });
    ui.add_space(4.0);
    day_strip::strip(ui, editor);
    ui.add_space(4.0);
    studio::atmospheres(ui, actions);
    ui.add_space(4.0);
    if let Some(prev) = snapshots::section(ui, editor) {
        match prev {
            snapshots::SnapshotAudioPreview::InteractionEvent { clip, .. }
            | snapshots::SnapshotAudioPreview::GyroSweep { clip } => {
                editor.preview_spatial_sfx(&clip, None);
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Use what is on the wall")
            .on_hover_text(
                "One piece for every surface that is lit now, showing what it shows now.",
            )
            .clicked()
        {
            editor.ambient_keep_wall();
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
    crate::theme::section_header(ui, "Your room");
    room_canvas::show(ui, editor);
    inspector::show(ui, editor);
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
    ui.add_space(6.0);
    crate::theme::section_header(ui, "Room behaviors");
    presence::card(ui, editor);
    ui.add_space(4.0);
    followers::card(ui, editor);
    ui.add_space(4.0);
    grab::section(ui, editor);
    ui.add_space(4.0);
    night::card(ui, editor);
    ui.add_space(4.0);
    focus::card(ui, editor);
    ui.add_space(4.0);
    notices::card(ui, editor);
    ui.add_space(4.0);
    menu::section(ui, editor);
    ui.add_space(4.0);
    cast_rules::section(ui, editor);
    ui.add_space(8.0);
    crate::theme::section_header(ui, "Timing, style & daylight");
    ambient_tuning_section(ui, editor, &a, today_sun, actions);
}
