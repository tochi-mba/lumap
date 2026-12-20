//! The Beat & energy card under the show maker: the music's bars, phrases, drops and loud
//! passages as the show maker heard them, drawn along the show's timeline with a playhead that
//! plays the music from where it is put (by click, drag, or keyboard). A song's tempo, metre
//! (3/4 or 4/4) and bar start ("one") can be put right here, the made show can keep your own
//! surfaces lit, and a made show that no longer matches its music says so.

use super::super::super::Editor;
use super::super::{PanelState, PerformTab};
use super::controllers::card;
use crate::theme::{named, Switch, TARGET};
use eframe::egui::{self, Key, RichText, Sense, Stroke};
use lumap_core::beatmap::{tapped_bpm, SongBeat, MAX_BPM, MIN_BPM};
use lumap_core::cues::{part_of, start_times, Cue};
use lumap_core::soundtrack::{clock, Segment};
use std::time::Duration;

/// The accessible name of the strip.
pub const STRIP_LABEL: &str = "Beat and energy";

/// Seconds of tap inactivity before a 4+ tap run commits as one undo step.
const TAP_SETTLE_SECS: f64 = 1.4;
/// Strip height in points (exceeds the 24 pt target minimum and stays readable in a dark booth).
const STRIP_HEIGHT: f32 = 52.0;

#[derive(Clone, Default)]
struct TapSession {
    track: usize,
    taps: Vec<f64>,
    last_tap: f64,
    anchor_song_time: Option<f64>,
}

/// The card. Shown once the show has songs.
pub fn card_ui(ui: &mut egui::Ui, editor: &mut Editor, state: &PanelState) {
    if editor.project.soundtrack.is_empty() {
        return;
    }
    let music = &editor.project.soundtrack;
    let heard = music
        .tracks
        .iter()
        .filter(|t| editor.project.beatmap.song(&t.path).is_some())
        .count();
    let stale = editor.made_show_stale();
    let pill = if stale {
        "Out of date".to_string()
    } else if heard == 0 {
        "Not heard yet".to_string()
    } else {
        format!("{heard} of {} heard", music.tracks.len())
    };
    let seconds = if state.show_to_music {
        music.seconds()
    } else {
        state.show_minutes * 60.0
    };
    card(ui, "Beat & energy", &pill, heard > 0, |ui| {
        if heard == 0 {
            ui.label(
                RichText::new(
                    "Make the show and lumap listens to every song: their tempo, bars and loud \
                     passages appear here, and are kept with the project.",
                )
                .weak()
                .small(),
            );
        } else {
            strip(ui, editor, state.perform_tab == PerformTab::Cues);
            song_tempo(ui, editor, state);
        }
        let mut keep = editor.project.beatmap.keep_surfaces;
        let r = ui
            .add_enabled(
                !editor.show_mode,
                Switch::toggle(keep, "Keep my surface content"),
            )
            .on_hover_text(
                "Making the show puts its looks on top of what your own surfaces show, instead \
                 of turning them off",
            )
            .on_disabled_hover_text("Unlock the editor to change how the show is made");
        if r.clicked() {
            keep = !keep;
            editor.set_keep_surfaces(keep);
        }
        rebuild_row(ui, editor, stale, heard > 0, seconds);
    });
}

/// "Out of date" with Rebuild show, and Listen again.
fn rebuild_row(ui: &mut egui::Ui, editor: &mut Editor, stale: bool, heard: bool, seconds: f64) {
    let can = !editor.maker.busy() && !editor.show_mode;
    ui.horizontal_wrapped(|ui| {
        if stale {
            crate::theme::pill_tone(ui, "Out of date", crate::theme::PillTone::Signal);
            if ui
                .add_enabled(
                    can,
                    egui::Button::new("Rebuild show").min_size(egui::vec2(0.0, TARGET)),
                )
                .on_hover_text(
                    "The music, a tempo, metre or Keep my surface content changed since the show \
                     was made: make it again to follow them (one undo step)",
                )
                .on_disabled_hover_text("Unlock the editor, or wait for the listening to end")
                .clicked()
            {
                editor.make_show(seconds);
            }
        }
        if heard
            && ui
                .add_enabled(
                    can,
                    egui::Button::new("Listen again").min_size(egui::vec2(0.0, TARGET)),
                )
                .on_hover_text("Listen to every song afresh and make the show from what is heard")
                .on_disabled_hover_text("Unlock the editor, or wait for the listening to end")
                .clicked()
        {
            editor.listen_and_make(seconds);
        }
    });
}

/// Where on the strip a time is, and back.
struct Scale {
    rect: egui::Rect,
    total: f64,
}

impl Scale {
    fn x(&self, t: f64) -> f32 {
        let f = if self.total.is_finite() && self.total > 0.0 && t.is_finite() {
            (t / self.total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.rect.left() + self.rect.width() * f as f32
    }

    fn t(&self, x: f32) -> f64 {
        if !self.total.is_finite() || self.total <= 0.0 {
            return 0.0;
        }
        let f = f64::from(((x - self.rect.left()) / self.rect.width().max(1.0)).clamp(0.0, 1.0));
        f * self.total
    }
}

/// Next cursor time after a keyboard navigation key (`ArrowLeft`/`Right`/`Home`/`End`).
fn cursor_step(current: f64, total: f64, delta: f64) -> f64 {
    if !total.is_finite() || total <= 0.0 {
        return 0.0;
    }
    (current + delta).clamp(0.0, total)
}

/// The strip itself: every heard bar as a column as tall as it is loud, phrase markers,
/// song joins, and the playhead. Click, drag, or use keyboard arrows to play from there.
fn strip(ui: &mut egui::Ui, editor: &mut Editor, on_cues: bool) {
    let now = editor.sources.time();
    let music = editor.project.soundtrack.clone();
    let segments = music.segments();
    let total = music.seconds();
    let width = ui.available_width().max(120.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, STRIP_HEIGHT), Sense::click_and_drag());
    let scale = Scale { rect, total };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 4.0, crate::theme::RAISED);
    let border = if response.has_focus() {
        Stroke::new(1.5, crate::theme::SIGNAL)
    } else {
        Stroke::new(1.0, crate::theme::LINE)
    };
    painter.rect_stroke(rect, 4.0, border, egui::StrokeKind::Inside);

    for segment in &segments {
        paint_song(&painter, &scale, editor, segment);
    }

    let playhead = editor.jukebox.position(now);
    let cursor_id = egui::Id::unique("lumap-beat-strip-cursor");
    let mut cursor = playhead.unwrap_or_else(|| ui.data(|d| d.get_temp(cursor_id)).unwrap_or(0.0));
    if total > 0.0 {
        cursor = cursor.clamp(0.0, total);
    } else {
        cursor = 0.0;
    }

    if let Some(at) = playhead {
        paint_playhead(&painter, &scale, at, crate::theme::TEXT);
    } else if response.has_focus() {
        paint_playhead(&painter, &scale, cursor, crate::theme::SIGNAL);
    }

    let hover_tip = match response.hover_pos() {
        Some(pos) if total > 0.0 => format!(
            "{} · Click, drag or use arrow keys to play from here",
            clock(scale.t(pos.x))
        ),
        _ => "Click, drag or use arrow keys to play the music from there".to_string(),
    };
    let shown_time = playhead.unwrap_or(cursor);
    let label = format!("{STRIP_LABEL}: {} of {}", clock(shown_time), clock(total));
    let response = response
        .on_hover_text(hover_tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Slider, true, &label));

    // The Storyboard is on screen beside the strip: the strip moves the show, not only the music.
    let storyboard = on_cues
        && super::show::active_perform_view(ui.ctx(), editor)
            == super::show::PerformView::Storyboard;
    let released = response.clicked() || response.drag_stopped();
    if let Some(pos) = response.interact_pointer_pos().filter(|_| released) {
        let target = scale.t(pos.x);
        ui.data_mut(|d| d.insert_temp(cursor_id, target));
        play_from(editor, storyboard, target, now);
    } else if let Some(pos) = response
        .interact_pointer_pos()
        .filter(|_| response.dragged())
    {
        // While it is dragged only the card under it follows: the show moves when it is let
        // go, so a drag never starts a decoder on every frame.
        if storyboard {
            peek_moment(ui.ctx(), editor, scale.t(pos.x));
        }
    } else if response.has_focus() {
        handle_strip_keys(ui, editor, cursor_id, cursor, total, now, storyboard);
    }
}

/// Where the strip's peek at a moment is kept for the Storyboard to scroll to.
pub(super) fn peek_id() -> egui::Id {
    egui::Id::unique("lumap-beat-strip-peek")
}

/// The moment (a part of the show, never a hit) that is on at `at` seconds of the show's
/// timeline. `None` when the list has no timeline.
#[must_use]
pub fn moment_at(cues: &[Cue], at: f64) -> Option<usize> {
    let index = start_times(cues).iter().rposition(|start| *start <= at)?;
    part_of(cues, index)
}

/// Selects the moment on at `at` and asks the Storyboard to bring its card into view.
fn peek_moment(ctx: &egui::Context, editor: &mut Editor, at: f64) {
    if let Some(i) = moment_at(&editor.project.cues, at) {
        editor.selected_cue = Some(i);
        ctx.data_mut(|d| d.insert_temp(peek_id(), i));
    }
}

/// Puts the show (on the Storyboard: the cues with the music) or the music at `at`.
fn play_from(editor: &mut Editor, storyboard: bool, at: f64, now: f64) {
    if storyboard {
        editor.play_show_from(at, now);
    } else {
        editor.play_music_from(at, now);
    }
}

fn paint_playhead(painter: &egui::Painter, scale: &Scale, at: f64, color: egui::Color32) {
    let x = scale.x(at);
    let rect = scale.rect;
    painter.vline(x, rect.y_range(), Stroke::new(2.0, color));
    let head = vec![
        egui::pos2(x - 4.0, rect.top()),
        egui::pos2(x + 4.0, rect.top()),
        egui::pos2(x, rect.top() + 5.0),
    ];
    painter.add(egui::Shape::convex_polygon(head, color, Stroke::NONE));
}

fn handle_strip_keys(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    cursor_id: egui::Id,
    cursor: f64,
    total: f64,
    now: f64,
    storyboard: bool,
) {
    let (step, jump_home, jump_end, play) = ui.input(|i| {
        let step_size = if i.modifiers.shift { 1.0 } else { 5.0 };
        let delta = if i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown) {
            Some(-step_size)
        } else if i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp) {
            Some(step_size)
        } else {
            None
        };
        (
            delta,
            i.key_pressed(Key::Home),
            i.key_pressed(Key::End),
            i.key_pressed(Key::Enter) || i.key_pressed(Key::Space),
        )
    });
    let next = if let Some(d) = step {
        Some(cursor_step(cursor, total, d))
    } else if jump_home {
        Some(0.0)
    } else if jump_end {
        Some(total)
    } else {
        None
    };
    if let Some(target) = next {
        ui.data_mut(|d| d.insert_temp(cursor_id, target));
        play_from(editor, storyboard, target, now);
    } else if play {
        play_from(editor, storyboard, cursor, now);
    }
}

fn bar_color(energy: f64, prev_energy: Option<f64>) -> egui::Color32 {
    let is_drop = prev_energy.is_some_and(|prev| energy - prev >= 0.25 && energy >= 0.65);
    if energy > 0.75 || is_drop {
        crate::theme::SIGNAL
    } else {
        crate::theme::MUTED
    }
}

/// One song's bars, phrase ticks, and song joins between where it starts and the next song.
fn paint_song(painter: &egui::Painter, scale: &Scale, editor: &Editor, segment: &Segment) {
    let rect = scale.rect;
    let Some(track) = editor.project.soundtrack.tracks.get(segment.track) else {
        return;
    };
    let start_x = scale.x(segment.start);
    if segment.track > 0 {
        painter.vline(
            start_x,
            rect.y_range(),
            Stroke::new(1.0, crate::theme::LINE),
        );
    }
    let Some(beat) = editor.project.beatmap.song(&track.path) else {
        return;
    };
    let end = segment.start + segment.end;
    let mut prev_energy: Option<f64> = None;
    for (i, (&bar, &raw_energy)) in beat.bars.iter().zip(&beat.energy).enumerate() {
        if !bar.is_finite() {
            continue;
        }
        let at = segment.start + bar;
        if at >= end {
            break;
        }
        let energy = if raw_energy.is_finite() {
            raw_energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let next = beat
            .bars
            .get(i + 1)
            .copied()
            .filter(|b| b.is_finite())
            .map_or(end, |b| (segment.start + b).min(end));
        let height = ((rect.height() - 8.0) * energy as f32).max(2.0);
        let x0 = scale.x(at);
        let x1 = (scale.x(next) - 1.0).max(x0 + 1.0).min(rect.right() - 1.0);
        let column = egui::Rect::from_min_max(
            egui::pos2(x0, rect.bottom() - 3.0 - height),
            egui::pos2(x1, rect.bottom() - 3.0),
        );
        painter.rect_filled(column, 1.0, bar_color(energy, prev_energy));
        if beat.has_clear_beat() && i % 4 == 0 {
            painter.vline(
                x0,
                rect.top() + 2.0..=rect.top() + 6.0,
                Stroke::new(1.0, crate::theme::TEXT.linear_multiply(0.45)),
            );
        }
        prev_energy = Some(energy);
    }
}

/// The song the tempo buttons work on: the one selected in the Music card, else the one that
/// plays, else the first.
fn tempo_song(editor: &Editor, state: &PanelState) -> usize {
    let now = editor.sources.time();
    let music = &editor.project.soundtrack;
    state
        .song
        .filter(|i| *i < music.tracks.len())
        .or_else(|| editor.jukebox.position(now).and_then(|t| music.track_at(t)))
        .unwrap_or(0)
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

/// The song's name, tempo/metre readout, and the controls that put tempo and bars right.
fn song_tempo(ui: &mut egui::Ui, editor: &mut Editor, state: &PanelState) {
    let i = tempo_song(editor, state);
    let Some(name) = editor
        .project
        .soundtrack
        .tracks
        .get(i)
        .map(lumap_core::soundtrack::Track::label)
    else {
        return;
    };
    let beat = editor.song_beat(i).cloned();
    let locked = editor.show_mode;
    let clear_beat = beat.as_ref().is_some_and(SongBeat::has_clear_beat);
    let into_song = playing_into_song(editor, i);

    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(&name).strong());
        match &beat {
            None => {
                ui.label(RichText::new("not heard").weak());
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

    tempo_controls(ui, editor, i, beat.as_ref(), clear_beat, locked, into_song);
    if let Some(b) = beat.as_ref() {
        bar_and_metre_row(ui, editor, i, b, clear_beat, locked, into_song);
    }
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
        "Make the show first: lumap listens to the song for its tempo"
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
            apply_beat_edit(editor, track, "Tap tempo", |b| {
                b.at_bpm_anchored(bpm, anchor)
            });
            session.taps.clear();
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

fn bar_and_metre_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    track: usize,
    beat: &SongBeat,
    clear_beat: bool,
    locked: bool,
    into_song: Option<f64>,
) {
    if !clear_beat {
        let hint = if locked {
            "Unlock the editor to adjust tempo or bars."
        } else {
            "Tap BPM above if this song has a steady pulse, or leave it to change scenes by loudness."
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
        let here_why = if locked {
            "Unlock the editor to set bar 1"
        } else {
            "Play this song to mark where bar 1 starts"
        };
        if ui
            .add_enabled(
                can && into_song.is_some(),
                egui::Button::new("Bar starts here").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text("Align the nearest bar start to where the song plays right now")
            .on_disabled_hover_text(here_why)
            .clicked()
        {
            if let Some(into) = into_song {
                apply_beat_edit(editor, track, "Set bar start", |b| b.bar_starts_at(into));
            }
        }
    });
    if locked {
        ui.label(
            RichText::new("Unlock the editor to adjust tempo or bars.")
                .weak()
                .small(),
        );
    } else if into_song.is_none() {
        ui.label(
            RichText::new("Play this song to mark Bar starts here.")
                .weak()
                .small(),
        );
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn scale_and_cursor_handle_zero_and_non_finite_totals() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 0.0), egui::vec2(200.0, 50.0));
        let zero = Scale { rect, total: 0.0 };
        assert_eq!(zero.x(5.0), 10.0);
        assert_eq!(zero.t(100.0), 0.0);
        let nan = Scale {
            rect,
            total: f64::NAN,
        };
        assert_eq!(nan.x(f64::NAN), 10.0);
        assert_eq!(nan.t(100.0), 0.0);
        let normal = Scale { rect, total: 100.0 };
        assert_eq!(normal.x(50.0), 110.0);
        assert!((normal.t(110.0) - 50.0).abs() < 1e-6);
        assert_eq!(cursor_step(10.0, 60.0, -20.0), 0.0);
        assert_eq!(cursor_step(58.0, 60.0, 5.0), 60.0);
        assert_eq!(cursor_step(10.0, 0.0, 5.0), 0.0);
    }

    #[test]
    fn bar_color_highlights_loud_and_drop_bars() {
        assert_eq!(bar_color(0.8, Some(0.8)), crate::theme::SIGNAL);
        assert_eq!(bar_color(0.7, Some(0.3)), crate::theme::SIGNAL);
        assert_eq!(bar_color(0.5, Some(0.45)), crate::theme::MUTED);
    }
}
