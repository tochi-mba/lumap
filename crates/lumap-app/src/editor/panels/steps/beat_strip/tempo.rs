//! What puts a song's beat right: "This is one", the tempo and the metre, each one undo step.

use super::listening::not_heard_why;
use crate::editor::Editor;
use crate::theme::{named, Switch, TARGET};
use eframe::egui::{self, RichText};
use lumap_core::beatmap::{tapped_bpm, SongBeat, MAX_BPM, MIN_BPM};
use lumap_session::state::beat::TapGo;
use std::time::Duration;

/// Pressed on the first beat of a bar while the song plays.
pub const ONE: &str = "This is one";
/// Said only when lumap is not sure where the bars begin.
pub const NOT_SURE: &str = "Not sure where the bar starts. Tap along for four beats.";
/// How sure lumap has to be of the bars to say nothing.
const SURE: f64 = 0.5;
/// Seconds of tap inactivity before a 4+ tap run commits as one undo step.
const TAP_SETTLE_SECS: f64 = 1.4;

#[derive(Clone, Default)]
struct TapSession {
    track: usize,
    taps: Vec<f64>,
    last_tap: f64,
    anchor_song_time: Option<f64>,
}

/// Song position inside track `track` in seconds when that track is currently playing.
fn playing_into_song(editor: &Editor, track: usize) -> Option<f64> {
    let now = editor.sources.time();
    let pos = editor.jukebox.position(now)?;
    let seg = editor
        .project
        .soundtrack
        .segments()
        .into_iter()
        .find(|s| s.track == track && pos >= s.start && pos < s.start + s.end)?;
    Some((pos - seg.start).max(0.0))
}

/// Commits a `SongBeat` transformation as a single undo step and updates the status line.
fn apply_beat_edit(
    editor: &mut Editor,
    track: usize,
    undo_label: &str,
    f: impl FnOnce(&SongBeat) -> SongBeat,
) -> bool {
    if editor.show_mode {
        return false;
    }
    let Some(old) = editor.song_beat(track).cloned() else {
        return false;
    };
    let new = f(&old);
    if new == old {
        return false;
    }
    let bpm = new.bpm;
    let metre = new.beats_per_bar();
    let ok = editor.edit_named(undo_label, move |p| p.beatmap.set(new));
    if ok {
        if bpm.is_finite() && bpm > 0.0 {
            editor.status = format!("{bpm:.0} BPM ({metre}/4). Rebuild show to follow it.");
        } else {
            editor.status = "Beat updated. Rebuild show to follow it.".into();
        }
    }
    ok
}

/// The song's name and what was heard of its beat.
pub(super) fn heading(ui: &mut egui::Ui, editor: &Editor, track: usize) {
    let Some(song) = editor.project.soundtrack.tracks.get(track) else {
        return;
    };
    let beat = editor.song_beat(track);
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("Song: {}", song.label())).strong());
        match beat {
            None => {
                ui.label(RichText::new("not heard").weak())
                    .on_hover_text(not_heard_why(editor, track));
            }
            Some(b) if !b.has_clear_beat() => {
                let msg = if b.bars.is_empty() {
                    "No sound or clear beat was found in this song"
                } else {
                    "No clear beat: scenes change by loudness"
                };
                ui.label(RichText::new(msg).color(crate::theme::WARNING).small());
            }
            Some(b) => {
                ui.label(format!("{:.0} BPM", b.bpm));
                crate::theme::pill_tone(
                    ui,
                    &format!("{}/4", b.beats_per_bar()),
                    crate::theme::PillTone::Neutral,
                );
            }
        }
    });
}

/// The controls that put the bars, the metre and the tempo of song `track` right.
pub(super) fn controls(ui: &mut egui::Ui, editor: &mut Editor, track: usize) {
    if editor.project.soundtrack.tracks.get(track).is_none() {
        return;
    }
    let beat = editor.song_beat(track).cloned();
    let locked = editor.show_mode;
    let clear_beat = beat.as_ref().is_some_and(SongBeat::has_clear_beat);
    let into_song = playing_into_song(editor, track);
    if let Some(b) = &beat {
        if clear_beat && b.sure.is_some_and(|sure| sure < SURE) {
            ui.label(RichText::new(NOT_SURE).color(crate::theme::WARNING).small());
        } else {
            // The line goes while a button below it is held (a press on "This is one" takes it
            // away). Its id is kept, or the next row would get this one's and the click with it.
            ui.skip_ahead_auto_ids(1);
        }
        one_row(ui, editor, track, locked, into_song);
        metre_row(ui, editor, track, b, clear_beat, locked);
    }
    tempo_controls(
        ui,
        editor,
        track,
        beat.as_ref(),
        clear_beat,
        locked,
        into_song,
    );
}

/// "This is one": counted when it is pressed down, not when it is let go, because that is when
/// the beat is. A key or a screen reader presses it in one go.
fn one_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    track: usize,
    locked: bool,
    into_song: Option<f64>,
) {
    let id = egui::Id::unique("lumap-this-is-one");
    let (mut go, mut counted): (TapGo, bool) = ui.data(|d| d.get_temp(id)).unwrap_or_default();
    ui.horizontal_wrapped(|ui| {
        let r = ui
            .add_enabled(
                !locked && into_song.is_some(),
                egui::Button::new(ONE).min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text(
                "Press it on the first beat of a bar while the song plays, or go on tapping \
                 along with the beat. The beats lumap heard stay; the bars move to your tap.",
            )
            .on_disabled_hover_text(if locked {
                "Unlock the editor to set where the bars begin"
            } else {
                "Play this song first, then press on the first beat of a bar"
            });
        let down = r.is_pointer_button_down_on();
        let tapped = if down && ui.input(|i| i.pointer.primary_pressed()) {
            counted = true;
            true
        } else if r.clicked() {
            !std::mem::take(&mut counted)
        } else {
            counted &= down;
            false
        };
        if let Some(into) = into_song.filter(|_| tapped) {
            editor.this_is_one(track, into, &mut go);
        }
        let says = if locked {
            "Unlock the editor to adjust tempo or bars."
        } else if into_song.is_none() {
            "Play this song to say where its bars begin."
        } else {
            "Press on the first beat of a bar, or tap along."
        };
        ui.label(RichText::new(says).weak().small());
    });
    ui.data_mut(|d| d.insert_temp(id, (go, counted)));
}

fn tempo_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    track: usize,
    beat: Option<&SongBeat>,
    clear_beat: bool,
    locked: bool,
    into_song: Option<f64>,
) {
    let taps_id = egui::Id::unique("lumap-beat-taps-session");
    let mut session: TapSession = ui.data(|d| d.get_temp(taps_id)).unwrap_or_default();
    if session.track != track {
        session = TapSession {
            track,
            ..TapSession::default()
        };
    }

    let why_scale = if locked {
        "Unlock the editor to change the tempo"
    } else if beat.is_none() {
        not_heard_why(editor, track)
    } else {
        "No steady tempo was heard yet: tap BPM to set one"
    };
    let can_halve = clear_beat && !locked && beat.is_some_and(|b| b.bpm * 0.5 >= MIN_BPM);
    let can_double = clear_beat && !locked && beat.is_some_and(|b| b.bpm * 2.0 <= MAX_BPM);
    let can_tap = beat.is_some() && !locked;

    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                can_halve,
                egui::Button::new("x0.5").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text("Half the tempo: the show maker heard it twice too fast")
            .on_disabled_hover_text(why_scale)
            .clicked()
        {
            editor.scale_bpm(track, 0.5);
        }
        if ui
            .add_enabled(
                can_double,
                egui::Button::new("x2").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text("Double the tempo: the show maker heard it twice too slow")
            .on_disabled_hover_text(why_scale)
            .clicked()
        {
            editor.scale_bpm(track, 2.0);
        }
        tap_bpm_controls(
            ui,
            editor,
            track,
            can_tap,
            why_scale,
            into_song,
            &mut session,
        );
    });
    ui.data_mut(|d| d.insert_temp(taps_id, session));
}

fn tap_bpm_controls(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    track: usize,
    can_tap: bool,
    why_disabled: &str,
    into_song: Option<f64>,
    session: &mut TapSession,
) {
    let tap = ui
        .add_enabled(
            can_tap,
            egui::Button::new("Tap BPM").min_size(egui::vec2(0.0, TARGET)),
        )
        .on_hover_text("Tap along with the beat four times or more")
        .on_disabled_hover_text(why_disabled);
    let now_ui = ui.input(|input| input.time);
    if tap.clicked() {
        if session.taps.last().is_some_and(|t| now_ui - *t > 2.0) {
            session.taps.clear();
            session.anchor_song_time = None;
        }
        if session.taps.is_empty() {
            session.anchor_song_time = into_song;
        }
        session.taps.push(now_ui);
        session.last_tap = now_ui;
        let keep = session.taps.len().saturating_sub(16);
        session.taps.drain(..keep);
    }
    let tapped = tapped_bpm(&session.taps);
    let settled =
        session.taps.len() >= 4 && tapped.is_some() && now_ui - session.last_tap >= TAP_SETTLE_SECS;
    if let Some(bpm) = tapped.filter(|_| session.taps.len() >= 4) {
        let apply_clicked = ui
            .add_enabled(
                can_tap,
                egui::Button::new(format!("Use {bpm:.0} BPM")).min_size(egui::vec2(0.0, TARGET)),
            )
            .on_disabled_hover_text("Tap a steady beat first.")
            .on_hover_text("Apply the tapped tempo in one undo step")
            .clicked();
        if apply_clicked || settled {
            let anchor = session.anchor_song_time;
            let taps = std::mem::take(&mut session.taps);
            let changed = apply_beat_edit(editor, track, "Tap tempo", |b| match anchor {
                // Tapped to the song: its own beats stay where they fit the taps.
                Some(at) => {
                    let into: Vec<f64> = taps.iter().map(|t| at + t - taps[0]).collect();
                    b.fit_taps(&into)
                }
                None => b.at_bpm_anchored(bpm, None),
            });
            if !changed {
                editor.status = "Your taps fit the beat as it is: nothing to change.".into();
            }
            session.anchor_song_time = None;
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
    } else if !session.taps.is_empty() {
        let left = 4usize.saturating_sub(session.taps.len());
        if left > 0 {
            ui.label(RichText::new(format!("Tap {left} more")).weak().small());
        }
    }
}

fn metre_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    track: usize,
    beat: &SongBeat,
    clear_beat: bool,
    locked: bool,
) {
    if !clear_beat {
        let hint = if locked {
            "No bars to count: this song has no steady pulse."
        } else {
            "Tap BPM below if this song has a steady pulse, or leave it to change scenes by loudness."
        };
        ui.label(RichText::new(hint).weak().small());
        return;
    }
    let metre = beat.beats_per_bar();
    ui.horizontal_wrapped(|ui| {
        let can = !locked;
        for target in [3u8, 4u8] {
            let label = format!("{target}/4");
            let full = format!("{target}/4 metre");
            let resp = named(
                ui.add_enabled(can, Switch::choice(metre == target, label))
                    .on_hover_text(format!("Count {target} beats to each bar"))
                    .on_disabled_hover_text("Unlock the editor to change the metre"),
                &full,
            );
            if resp.clicked() && metre != target {
                apply_beat_edit(editor, track, "Change metre", |b| b.with_metre(target));
            }
        }
        if named(
            ui.add_enabled(
                can,
                egui::Button::new("< 1").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text("Move where bar 1 starts one beat earlier")
            .on_disabled_hover_text("Unlock the editor to move bar 1"),
            "Move bar start one beat earlier",
        )
        .clicked()
        {
            apply_beat_edit(editor, track, "Shift bar start", |b| b.shift_bars(-1));
        }
        if named(
            ui.add_enabled(
                can,
                egui::Button::new("1 >").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text("Move where bar 1 starts one beat later")
            .on_disabled_hover_text("Unlock the editor to move bar 1"),
            "Move bar start one beat later",
        )
        .clicked()
        {
            apply_beat_edit(editor, track, "Shift bar start", |b| b.shift_bars(1));
        }
    });
}
