//! Step 4, Show: the music the show plays and the show that makes itself. Two cards at the top
//! of the right-hand panel: the songs in playing order, and the button that turns what is
//! mapped (and the songs) into a whole cue list.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use super::controllers::card;
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::autoshow::{MAX_SECONDS, MIN_SECONDS};
use lumap_core::soundtrack::{clock, Soundtrack};

/// Drag-and-drop payload carrying the dragged track index.
#[derive(Debug, Clone, Copy)]
struct TrackDrag(usize);

/// "1 song", "3 songs".
fn songs(n: usize) -> String {
    format!("{n} {}", if n == 1 { "song" } else { "songs" })
}

/// How long the music lasts when nothing cuts it short.
fn whole(music: &Soundtrack) -> f64 {
    music.total_seconds()
}

/// Hover explanation shown while song reordering and removal are paused for listening.
const WAIT_LISTENING: &str = "Wait until lumap has listened to the songs";

/// Label for the follow-music checkbox, honest when music exceeds [`MAX_SECONDS`].
fn music_length_label(music_whole: f64) -> String {
    if music_whole > MAX_SECONDS {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mins = (MAX_SECONDS / 60.0).round() as u32;
        format!(
            "The first {mins} minutes (the music is {})",
            clock(music_whole)
        )
    } else {
        format!("As long as the music ({})", clock(music_whole))
    }
}

fn track_exists_cached(ctx: &egui::Context, resolved: &std::path::Path) -> bool {
    #[derive(Clone)]
    struct CachedFile {
        at: std::time::Instant,
        exists: bool,
    }
    let key = egui::Id::NULL.with(("lumap-track-exists", resolved));
    let now = std::time::Instant::now();
    if let Some(c) = ctx.data(|d| d.get_temp::<CachedFile>(key)) {
        if now.saturating_duration_since(c.at) < std::time::Duration::from_secs(2) {
            return c.exists;
        }
    }
    let exists = resolved.is_file();
    ctx.data_mut(|d| {
        d.insert_temp(key, CachedFile { at: now, exists });
    });
    exists
}

/// The Music card, the song strip under it, and the Show maker card.
pub fn cards(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    music(ui, editor, state, actions);
    super::beat_strip::card_ui(ui, editor, state);
    maker(ui, editor, state);
}

/// The songs, in playing order.
#[allow(clippy::too_many_lines)]
fn music(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    struct TrackRow {
        path: String,
        label: String,
        seconds: f64,
        missing: bool,
    }
    let base = editor.base_dir();
    let now = editor.sources.time();
    let playing_pos = editor
        .jukebox
        .playing()
        .then(|| editor.jukebox.position(now))
        .flatten();
    let (count, is_empty, total_secs, crossfade, active_track, tracks) = {
        let music = &editor.project.soundtrack;
        // During a crossfade two songs sound: the one coming in is the one that is "playing",
        // as the transport line and the live console say it.
        let active_track = playing_pos.and_then(|pos| music.track_at(pos));
        let tracks: Vec<TrackRow> = music
            .tracks
            .iter()
            .map(|track| TrackRow {
                path: track.path.clone(),
                label: track.label(),
                seconds: track.seconds,
                missing: !track_exists_cached(
                    ui.ctx(),
                    &lumap_sources::resolve(&track.path, &base),
                ),
            })
            .collect();
        (
            music.tracks.len(),
            music.is_empty(),
            whole(music),
            music.crossfade,
            active_track,
            tracks,
        )
    };
    let pill = if is_empty {
        "None".to_string()
    } else {
        format!("{} · {}", songs(count), clock(total_secs))
    };
    let locked = editor.show_mode;
    let listening = editor.maker.hearing().is_some();
    let hold_list = locked || listening;
    card(ui, "Music", &pill, !is_empty, |ui| {
        if is_empty {
            ui.label(
                RichText::new(
                    "Add songs and the show plays them in order, each fading into the next. \
                     GO on the first cue starts the music.",
                )
                .weak()
                .small(),
            );
        }
        if let Some(pos) = playing_pos {
            #[allow(clippy::cast_possible_truncation)]
            let frac = if total_secs > 0.05 {
                (pos / total_secs).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            let title = active_track
                .and_then(|idx| tracks.get(idx))
                .map_or_else(|| "Music".to_string(), |t| t.label.clone());
            ui.add(egui::ProgressBar::new(frac).text(format!(
                "{title}  {} / {}",
                clock(pos),
                clock(total_secs)
            )));
        }
        let mut reorder: Option<(usize, usize)> = None;
        for (i, track) in tracks.iter().enumerate() {
            let missing = track.missing;
            let is_playing = active_track == Some(i);
            let row = egui::Frame::new()
                .fill(if is_playing {
                    crate::theme::RAISED
                } else {
                    egui::Color32::TRANSPARENT
                })
                .stroke(if is_playing {
                    Stroke::new(1.0, crate::theme::SIGNAL)
                } else {
                    Stroke::NONE
                })
                .corner_radius(egui::CornerRadius::same(4))
                .inner_margin(egui::Margin::symmetric(4, 2))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let grip_sense = if hold_list {
                            Sense::hover()
                        } else {
                            Sense::drag()
                        };
                        let (grip_rect, grip_r) =
                            ui.allocate_exact_size(egui::vec2(10.0, 18.0), grip_sense);
                        let dot_color = if listening {
                            crate::theme::MUTED.linear_multiply(0.45)
                        } else {
                            crate::theme::MUTED
                        };
                        for (dx, dy) in [
                            (2.5, 4.5),
                            (7.0, 4.5),
                            (2.5, 9.0),
                            (7.0, 9.0),
                            (2.5, 13.5),
                            (7.0, 13.5),
                        ] {
                            ui.painter().circle_filled(
                                grip_rect.min + egui::vec2(dx, dy),
                                1.2,
                                dot_color,
                            );
                        }
                        if !hold_list {
                            grip_r
                                .on_hover_text("Drag to reorder song")
                                .on_hover_cursor(egui::CursorIcon::Grab)
                                .dnd_set_drag_payload(TrackDrag(i));
                        } else if listening {
                            crate::theme::named(
                                grip_r,
                                &format!("Reorder {} (waiting)", track.label),
                            )
                            .on_hover_text(WAIT_LISTENING);
                        }
                        ui.label(
                            RichText::new(format!("{}", i + 1))
                                .family(crate::theme::strong_family())
                                .color(if is_playing {
                                    crate::theme::SIGNAL
                                } else {
                                    crate::theme::MUTED
                                }),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(clock(track.seconds)).weak().small());
                            if is_playing {
                                crate::theme::pill_tone(
                                    ui,
                                    "playing",
                                    crate::theme::PillTone::Signal,
                                );
                            }
                            ui.with_layout(
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    let text = if missing {
                                        RichText::new(&track.label).color(crate::theme::LIVE)
                                    } else if is_playing {
                                        RichText::new(&track.label).color(crate::theme::SIGNAL)
                                    } else {
                                        RichText::new(&track.label)
                                    };
                                    let hover = if missing {
                                        format!("This file is missing: {}", track.path)
                                    } else {
                                        track.path.clone()
                                    };
                                    let r = ui
                                        .add(
                                            egui::Button::selectable(state.song == Some(i), text)
                                                .truncate(),
                                        )
                                        .on_hover_text(hover);
                                    if r.clicked() {
                                        state.song = (state.song != Some(i)).then_some(i);
                                    }
                                    if !hold_list {
                                        r.context_menu(|ui| {
                                            super::music_menus::song(ui, editor, state, i);
                                        });
                                    }
                                },
                            );
                        });
                    });
                });
            if !hold_list {
                let rect = row.response.rect;
                let target = ui.interact(rect, ui.scope_id().with(("track", i)), Sense::hover());
                if let Some(dragged) = target.dnd_hover_payload::<TrackDrag>() {
                    if dragged.0 != i {
                        let y = if dragged.0 < i {
                            rect.bottom()
                        } else {
                            rect.top()
                        };
                        ui.painter().hline(
                            rect.x_range(),
                            y,
                            Stroke::new(2.0, crate::theme::SIGNAL),
                        );
                    }
                }
                if let Some(dragged) = target.dnd_release_payload::<TrackDrag>() {
                    reorder = Some((dragged.0, i));
                }
            }
        }
        if let Some((from, to)) = reorder {
            if editor.move_song_to(from, to) {
                state.song = Some(to);
            }
        }
        if let Some(i) = state.song.filter(|i| *i < count && !locked) {
            ui.horizontal(|ui| {
                let title = &tracks[i].label;
                ui.add_enabled_ui(!listening, |ui| {
                    let up = crate::theme::named(
                        ui.small_button("\u{2191}"),
                        &format!("Move {title} up"),
                    );
                    if up
                        .on_hover_text("Earlier")
                        .on_disabled_hover_text(WAIT_LISTENING)
                        .clicked()
                        && editor.move_song(i, -1)
                    {
                        state.song = Some(i - 1);
                    }
                    let down = crate::theme::named(
                        ui.small_button("\u{2193}"),
                        &format!("Move {title} down"),
                    );
                    if down
                        .on_hover_text("Later")
                        .on_disabled_hover_text(WAIT_LISTENING)
                        .clicked()
                        && editor.move_song(i, 1)
                    {
                        state.song = Some(i + 1);
                    }
                    let remove =
                        crate::theme::named(ui.small_button("Remove"), &format!("Remove {title}"));
                    if remove.on_disabled_hover_text(WAIT_LISTENING).clicked()
                        && editor.remove_song(i)
                    {
                        state.song = None;
                    }
                });
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_enabled_ui(!locked, |ui| {
                let add = if next_step(editor) == NextStep::AddSongs {
                    crate::theme::primary_button(ui, "Add songs")
                } else {
                    ui.button("Add songs")
                };
                if add
                    .on_hover_text("Choose audio files: mp3, flac, wav, m4a and more")
                    .on_disabled_hover_text("The show is locked live: unlock it to change songs.")
                    .clicked()
                {
                    actions.add_songs = true;
                }
            });
            if !is_empty {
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
        if !is_empty {
            ui.horizontal(|ui| {
                let mut crossfade = crossfade;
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
                    .on_hover_text("How long one song takes to fade into the next")
                    .on_disabled_hover_text("The show is locked live: unlock it to change this.");
                if r.changed() {
                    editor.set_crossfade(crossfade);
                }
            });
            super::sync_mode_ui::sync_mode(ui, editor, locked);
        }
        let mut outside = editor.project.outside_music;
        if ui
            .add_enabled(!locked, egui::Checkbox::new(&mut outside, OUTSIDE_MUSIC))
            .on_hover_text(
                "Audio-reactive looks, the Audio scope, and Now Playing react to whatever Spotify, \
                 a browser, or another app plays through this computer's speakers. lumap's own \
                 songs still take over while they play.",
            )
            .on_disabled_hover_text("The show is locked live: unlock it to change this.")
            .changed()
        {
            editor.set_outside_music(outside);
        }
        ui.label(
            RichText::new("lumap listens only while this is on. The sound is never saved or sent.")
                .weak()
                .small(),
        );
        if let Some(notice) = editor.outside_music_notice() {
            ui.label(RichText::new(notice).color(crate::theme::WARNING).small());
        }
    });
}

/// The Music card's switch that reacts to any music the computer plays.
pub const OUTSIDE_MUSIC: &str = "React to any music this computer plays";

/// The show that makes itself: how long, the button, and the progress while it listens.
#[allow(clippy::too_many_lines)]
fn maker(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let made = editor.has_made_show();
    let music_empty = editor.project.soundtrack.is_empty();
    let music_whole = whole(&editor.project.soundtrack);
    card(
        ui,
        "Show maker",
        if made { "Made" } else { "Not made yet" },
        made,
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(
                        "A whole show from what you mapped: looks on every surface, scenes that \
                         change with the music, and a hit of light on the bar where it is loud. It \
                         runs by itself from GO. Your own cues stay.",
                    )
                    .weak()
                    .small(),
                );
                super::super::dialogs::help_topics::card_help_button(
                    ui,
                    "?",
                    super::super::dialogs::help_topics::CardHelp::ShowMaker,
                    editor.show_mode,
                    !editor.open_outputs.is_empty(),
                );
            });
            ui.add_space(4.0);
            if !music_empty {
                ui.checkbox(&mut state.show_to_music, music_length_label(music_whole));
            }
            let timed = music_empty || !state.show_to_music;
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
                music_whole.min(MAX_SECONDS)
            };
            let busy = editor.maker.making();
            let can = !busy && !editor.show_mode && !editor.project.surfaces.is_empty();
            let disabled_reason = if editor.show_mode {
                "Exit live show mode to rebuild or remove the made show"
            } else if busy {
                "Listening to the music and building cues..."
            } else {
                "Map a surface first: after a scan, Straight screen makes one in a click"
            };
            if made {
                let made_cues = editor
                    .project
                    .cues
                    .iter()
                    .filter(|c| lumap_core::autoshow::is_made(&c.id))
                    .count();
                ui.label(
                    RichText::new(format!(
                        "{made_cues} generated cues · {} runtime",
                        clock(seconds)
                    ))
                    .weak()
                    .small(),
                );
            }
            let mut keep = editor.project.beatmap.keep_surfaces;
            let keep_r = ui
                .add_enabled(
                    !editor.show_mode,
                    crate::theme::Switch::toggle(keep, "Keep my surface content"),
                )
                .on_hover_text(
                    "Making the show puts its looks on top of what your own surfaces show, \
                     instead of turning them off",
                )
                .on_disabled_hover_text("Unlock the editor to change how the show is made");
            if keep_r.clicked() {
                keep = !keep;
                editor.set_keep_surfaces(keep);
            }
            let hint = if keep {
                "Your own pictures stay on while the made show plays."
            } else {
                "When on, your own pictures stay on while the made show plays."
            };
            ui.label(RichText::new(hint).weak().small());
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(can, |ui| {
                    let text = if made {
                        "Make the show again"
                    } else {
                        "Make the show"
                    };
                    let make = if next_step(editor) == NextStep::MakeTheShow {
                        crate::theme::primary_button(ui, text)
                    } else {
                        ui.button(text)
                    };
                    if make
                        .on_hover_text("Replaces the last made show, in one undo step")
                        .on_disabled_hover_text(disabled_reason)
                        .clicked()
                    {
                        editor.make_show(seconds);
                    }
                });
                if made
                    && ui
                        .add_enabled(can, egui::Button::new("Remove made show"))
                        .on_hover_text("Takes its layers, looks and cues out again")
                        .on_disabled_hover_text(disabled_reason)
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
            } else if !can {
                ui.label(RichText::new(disabled_reason).weak().small());
            }
            if let Some(note) = editor.new_show_note() {
                ui.label(RichText::new(note).color(crate::theme::SIGNAL).small());
            }
            if made && music_empty {
                if let Some(surface) = editor.moved_surface_since_made() {
                    super::beat_strip::moved_surface_notice(ui, editor, &surface, seconds);
                }
            }
        },
    );
}
/// What a new show waits for: the one button of Perform and the top bar that is bright.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextStep {
    /// There is no song and no cue.
    AddSongs,
    /// There are songs, and no cue yet.
    MakeTheShow,
    /// There are cues to play.
    GoLive,
}

/// The [`NextStep`] of the show that is open.
pub fn next_step(editor: &Editor) -> NextStep {
    if !editor.project.cues.is_empty() {
        NextStep::GoLive
    } else if editor.project.soundtrack.is_empty() {
        NextStep::AddSongs
    } else {
        NextStep::MakeTheShow
    }
}

#[cfg(test)]
mod tests {
    use super::music_length_label;

    #[test]
    fn music_length_label_is_honest_past_sixty_minutes() {
        assert_eq!(music_length_label(60.0), "As long as the music (1:00)");
        assert_eq!(music_length_label(3600.0), "As long as the music (60:00)");
        assert_eq!(
            music_length_label(5400.0),
            "The first 60 minutes (the music is 90:00)"
        );
    }
}
