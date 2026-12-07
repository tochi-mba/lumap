//! Step 4, Show: the music the show plays and the show that makes itself. Two cards at the top
//! of the right-hand panel: the songs in playing order, and the button that turns what is
//! mapped (and the songs) into a whole cue list.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::controllers::card;
use eframe::egui::{self, RichText};
use lumap_core::autoshow::{MAX_SECONDS, MIN_SECONDS};
use lumap_core::soundtrack::{clock, Soundtrack};

/// "1 song", "3 songs".
fn songs(n: usize) -> String {
    format!("{n} {}", if n == 1 { "song" } else { "songs" })
}

/// How long the music lasts when nothing cuts it short.
fn whole(music: &Soundtrack) -> f64 {
    let mut all = music.clone();
    all.length = None;
    all.seconds()
}

/// The Music and Show maker cards.
pub fn cards(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    music(ui, editor, state, actions);
    maker(ui, editor, state);
}

/// The songs, in playing order.
fn music(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    let music = editor.project.soundtrack.clone();
    let count = music.tracks.len();
    let pill = if music.is_empty() {
        "None".to_string()
    } else {
        format!("{} · {}", songs(count), clock(whole(&music)))
    };
    let locked = editor.show_mode;
    card(ui, "Music", &pill, !music.is_empty(), |ui| {
        if music.is_empty() {
            ui.label(
                RichText::new(
                    "Add songs and the show plays them in order, each fading into the next. \
                     GO on the first cue starts the music.",
                )
                .weak()
                .small(),
            );
        }
        let base = editor.base_dir();
        for (i, track) in music.tracks.iter().enumerate() {
            let missing = !lumap_sources::resolve(&track.path, &base).is_file();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{}", i + 1))
                        .family(crate::theme::strong_family())
                        .color(crate::theme::MUTED),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(clock(track.seconds)).weak().small());
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        let text = if missing {
                            RichText::new(track.label()).color(crate::theme::LIVE)
                        } else {
                            RichText::new(track.label())
                        };
                        let hover = if missing {
                            format!("This file is missing: {}", track.path)
                        } else {
                            track.path.clone()
                        };
                        let r = ui
                            .add(egui::Button::selectable(state.song == Some(i), text).truncate())
                            .on_hover_text(hover);
                        if r.clicked() {
                            state.song = (state.song != Some(i)).then_some(i);
                        }
                    });
                });
            });
        }
        if let Some(i) = state.song.filter(|i| *i < count && !locked) {
            ui.horizontal(|ui| {
                if ui.small_button("Move song up").clicked() && editor.move_song(i, -1) {
                    state.song = Some(i - 1);
                }
                if ui.small_button("Move song down").clicked() && editor.move_song(i, 1) {
                    state.song = Some(i + 1);
                }
                if ui.small_button("Remove song").clicked() && editor.remove_song(i) {
                    state.song = None;
                }
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!locked, |ui| {
                let add = if music.is_empty() {
                    crate::theme::primary_button(ui, "Add songs")
                } else {
                    ui.button("Add songs")
                };
                if add
                    .on_hover_text("Choose audio files: mp3, flac, wav, m4a and more")
                    .clicked()
                {
                    actions.add_songs = true;
                }
            });
            if !music.is_empty() {
                let playing = editor.jukebox.playing();
                if ui
                    .button(if playing { "Stop music" } else { "Play music" })
                    .on_hover_text(
                        "Hear the songs and how they fade into each other, without the cues",
                    )
                    .clicked()
                {
                    editor.toggle_music(editor.sources.time());
                }
            }
        });
        if !music.is_empty() {
            ui.horizontal(|ui| {
                let mut crossfade = music.crossfade;
                let label = ui.label("Crossfade");
                let r = ui
                    .add_enabled(
                        !locked,
                        egui::DragValue::new(&mut crossfade)
                            .range(0.0..=30.0)
                            .speed(0.1)
                            .suffix(" s"),
                    )
                    .labelled_by(label.id)
                    .on_hover_text("How long one song takes to fade into the next");
                if r.changed() {
                    editor.set_crossfade(crossfade);
                }
            });
        }
    });
}

/// The show that makes itself: how long, the button, and the progress while it listens.
fn maker(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let made = editor.has_made_show();
    let music = editor.project.soundtrack.clone();
    card(
        ui,
        "Show maker",
        if made { "Made" } else { "Not made yet" },
        made,
        |ui| {
            ui.label(
                RichText::new(
                    "A whole show from what you mapped: looks on every surface, scenes that \
                     change with the music, and a hit of light on the bar where it is loud. It \
                     runs by itself from GO. Your own cues stay.",
                )
                .weak()
                .small(),
            );
            ui.add_space(4.0);
            if !music.is_empty() {
                ui.checkbox(
                    &mut state.show_to_music,
                    format!("As long as the music ({})", clock(whole(&music))),
                );
            }
            let timed = music.is_empty() || !state.show_to_music;
            if timed {
                ui.horizontal(|ui| {
                    let label = ui.label("Show length");
                    ui.add(
                        egui::DragValue::new(&mut state.show_minutes)
                            .range(MIN_SECONDS / 60.0..=MAX_SECONDS / 60.0)
                            .speed(0.1)
                            .suffix(" min"),
                    )
                    .labelled_by(label.id);
                });
            }
            let seconds = if timed {
                state.show_minutes * 60.0
            } else {
                whole(&music)
            };
            let busy = editor.maker.busy();
            let can = !busy && !editor.show_mode && !editor.project.surfaces.is_empty();
            ui.horizontal(|ui| {
                ui.add_enabled_ui(can, |ui| {
                    let text = if made {
                        "Make the show again"
                    } else {
                        "Make the show"
                    };
                    if crate::theme::primary_button(ui, text)
                        .on_hover_text("Replaces the last made show, in one undo step")
                        .clicked()
                    {
                        editor.make_show(seconds);
                    }
                });
                if made
                    && ui
                        .add_enabled(can, egui::Button::new("Remove made show"))
                        .on_hover_text("Takes its layers, looks and cues out again")
                        .clicked()
                {
                    editor.clear_show();
                }
            });
            if let Some(doing) = &editor.maker.doing {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(RichText::new(doing).weak().small());
                });
            } else if editor.project.surfaces.is_empty() {
                ui.label(
                    RichText::new(
                        "Map a surface first: after a scan, Straight screen makes one in a click.",
                    )
                    .weak()
                    .small(),
                );
            }
        },
    );
}
