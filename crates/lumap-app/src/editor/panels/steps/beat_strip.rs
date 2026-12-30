//! The song strip: the Beat & energy card under the songs. It is there as soon as there is a
//! song, says how far lumap is with listening, and then draws what it heard: the bars as
//! columns as tall as they are loud, the song's parts as named blocks above them, the hits of
//! the made show as ticks below, and a playhead that plays the music from where it is put (by
//! click, drag or keyboard). With more than one song the whole music comes first and one song
//! under it. What was heard wrong is put right here: a part's edge is dragged to another bar
//! (`parts.rs`), and the tempo, the metre and the "one" are set below (`tempo.rs`). A made
//! show that no longer matches its music says so.

use super::super::super::Editor;
use super::super::{PanelState, PerformTab};
use super::controllers::card;
use crate::theme::TARGET;
use eframe::egui::{self, Key, Sense, Stroke};
use lumap_core::beatmap::SongBeat;
use lumap_core::cues::{part_of, start_times, Cue};
use lumap_core::soundtrack::{clock, Segment};

pub mod listening;
pub mod parts;
pub mod tempo;

/// The accessible name of the strip of the whole music.
pub const STRIP_LABEL: &str = "Beat and energy";
/// The accessible name of the strip of one song, when there are more.
pub const SONG_STRIP: &str = "Song strip";
/// Why nothing on the card moves the show while it is locked live.
const LIVE: &str = "The show is locked live: unlock it to use the song strip.";

/// Strip height in points (exceeds the 24 pt target minimum and stays readable in a dark booth).
const STRIP_HEIGHT: f32 = 52.0;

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
    let moved = editor.moved_surface_since_made();
    let stale = editor.made_show_stale();
    let pill = if stale {
        "Out of date".to_string()
    } else if editor.maker.hearing().is_some() {
        "Listening".to_string()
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
        listening::status(ui, editor);
        strips(ui, editor, state);
        rebuild_row(ui, editor, stale, moved.as_deref(), heard > 0, seconds);
    });
}

/// The whole music when there is more than one song, then the one song that is picked: its
/// strip, its parts, and what puts its beat right.
fn strips(ui: &mut egui::Ui, editor: &mut Editor, state: &PanelState) {
    let on_cues = state.perform_tab == PerformTab::Cues;
    let track = tempo_song(editor, state);
    let segments = editor.project.soundtrack.segments();
    let one = segments.len() == 1 && editor.project.soundtrack.tracks.len() == 1;
    if !one {
        let whole = View {
            from: 0.0,
            seconds: editor.project.soundtrack.seconds(),
            name: STRIP_LABEL,
            segment: None,
        };
        strip(ui, editor, on_cues, &whole);
    }
    tempo::heading(ui, editor, track);
    match segments.iter().find(|s| s.track == track) {
        Some(segment) => {
            let view = View {
                from: segment.start,
                seconds: segment.end,
                name: if one { STRIP_LABEL } else { SONG_STRIP },
                segment: Some(*segment),
            };
            strip(ui, editor, on_cues, &view);
            let storyboard = storyboard(ui, editor, on_cues);
            parts::list(ui, editor, segment, storyboard);
        }
        None => {
            ui.label(
                egui::RichText::new("The music ends before this song plays.")
                    .weak()
                    .small(),
            );
        }
    }
    tempo::controls(ui, editor, track);
}

/// Notice shown when an own surface moved after the show was made, with its Make it again button.
pub(super) fn moved_surface_notice(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    surface: &str,
    seconds: f64,
) {
    let can = !editor.maker.making() && !editor.show_mode;
    ui.horizontal_wrapped(|ui| {
        crate::theme::pill_tone(ui, "Out of date", crate::theme::PillTone::Signal);
        ui.label(
            egui::RichText::new(format!(
                "The show was made before you moved {surface}. Make it again to follow it."
            ))
            .color(crate::theme::SIGNAL)
            .small(),
        );
        if ui
            .add_enabled(
                can,
                egui::Button::new("Make it again").min_size(egui::vec2(0.0, TARGET)),
            )
            .on_hover_text(
                "Makes the show again so its looks follow the moved surface (one undo step)",
            )
            .on_disabled_hover_text("Unlock the editor, or wait for the listening to end")
            .clicked()
        {
            editor.make_show(seconds);
        }
    });
}

/// "Out of date" with Rebuild show (or Make it again when a surface moved), and Listen again.
fn rebuild_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    stale: bool,
    moved_surface: Option<&str>,
    heard: bool,
    seconds: f64,
) {
    let can = !editor.maker.making() && !editor.show_mode;
    let music_stale =
        editor.has_made_show() && editor.project.beatmap.stale(&editor.project.soundtrack);
    if let Some(surface) = moved_surface {
        moved_surface_notice(ui, editor, surface, seconds);
    }
    ui.horizontal_wrapped(|ui| {
        if music_stale || (stale && moved_surface.is_none()) {
            if moved_surface.is_none() {
                crate::theme::pill_tone(ui, "Out of date", crate::theme::PillTone::Signal);
            }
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
                .on_hover_text(
                    "Listen to every song afresh and make the show from what is heard. Parts you \
                     moved stay where you put them.",
                )
                .on_disabled_hover_text("Unlock the editor, or wait for the listening to end")
                .clicked()
        {
            editor.listen_and_make(seconds);
        }
    });
}

/// The stretch of the show's timeline a strip draws.
struct View {
    /// Where it begins, in seconds on the timeline.
    from: f64,
    /// How long it is, in seconds.
    seconds: f64,
    /// What it is called.
    name: &'static str,
    /// The song it is, drawn with its parts; `None` for the whole music.
    segment: Option<Segment>,
}

/// Where on the strip a time is, and back.
struct Scale {
    rect: egui::Rect,
    from: f64,
    total: f64,
}

impl Scale {
    fn x(&self, t: f64) -> f32 {
        let f = if self.total.is_finite() && self.total > 0.0 && t.is_finite() {
            ((t - self.from) / self.total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.rect.left() + self.rect.width() * f as f32
    }

    fn t(&self, x: f32) -> f64 {
        if !self.total.is_finite() || self.total <= 0.0 {
            return self.from;
        }
        let f = f64::from(((x - self.rect.left()) / self.rect.width().max(1.0)).clamp(0.0, 1.0));
        self.from + f * self.total
    }
}

/// Next cursor time after a keyboard navigation key (`ArrowLeft`/`Right`/`Home`/`End`).
fn cursor_step(current: f64, total: f64, delta: f64) -> f64 {
    if !total.is_finite() || total <= 0.0 {
        return 0.0;
    }
    (current + delta).clamp(0.0, total)
}

/// True when the Storyboard is on screen beside the strip: the strip then moves the show, not
/// only the music.
fn storyboard(ui: &egui::Ui, editor: &Editor, on_cues: bool) -> bool {
    on_cues
        && super::show::active_perform_view(ui.ctx(), editor)
            == super::show::PerformView::Storyboard
}

/// The strip itself: every heard bar as a column as tall as it is loud, phrase markers, song
/// joins, hits and the playhead, and for one song its parts. Click, drag, or use the keyboard to
/// play from there.
fn strip(ui: &mut egui::Ui, editor: &mut Editor, on_cues: bool, view: &View) {
    let now = editor.sources.time();
    let total = view.seconds;
    let width = ui.available_width().max(120.0);
    let head = if view.segment.is_some() {
        parts::HEIGHT
    } else {
        0.0
    };
    let locked = editor.show_mode;
    let sense = if locked {
        Sense::hover()
    } else {
        Sense::click_and_drag()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, STRIP_HEIGHT + head), sense);
    let scale = Scale {
        rect,
        from: view.from,
        total,
    };
    let painter = ui.painter_at(rect);
    let focused = response.has_focus();
    paint_frame(&painter, rect, focused);
    let bars = Scale {
        rect: rect.with_min_y(rect.top() + head),
        ..scale
    };
    match &view.segment {
        Some(segment) => paint_song(&painter, &bars, editor, segment),
        None => {
            for segment in &editor.project.soundtrack.segments() {
                paint_song(&painter, &bars, editor, segment);
            }
        }
    }
    paint_hits(&painter, &bars, &editor.project.cues);

    let end = view.from + total;
    let playhead = editor
        .jukebox
        .position(now)
        .filter(|at| *at >= view.from && *at <= end);
    let cursor_id = egui::Id::unique("lumap-beat-strip-cursor").with(view.name);
    let cursor = playhead
        .or_else(|| ui.data(|d| d.get_temp(cursor_id)))
        .unwrap_or(view.from);
    let cursor = if total > 0.0 {
        cursor.clamp(view.from, end)
    } else {
        view.from
    };
    let storyboard = storyboard(ui, editor, on_cues);
    if let Some(segment) = &view.segment {
        parts::blocks(ui, editor, segment, &scale);
    }
    if let Some(at) = playhead {
        paint_playhead(&painter, &scale, at, crate::theme::TEXT);
    } else if focused {
        paint_playhead(&painter, &scale, cursor, crate::theme::SIGNAL);
    }

    let response = named_strip(response, editor, view, &scale, cursor, locked);
    if locked {
        return;
    }
    let released = response.clicked() || response.drag_stopped();
    let pointer = response.interact_pointer_pos();
    if let Some(pos) = pointer.filter(|_| released) {
        let target = scale.t(pos.x);
        ui.data_mut(|d| d.insert_temp(cursor_id, target));
        if let Some(segment) = &view.segment {
            parts::pick_at(ui, editor, segment, target);
        }
        play_from(editor, storyboard, target, now);
    } else if let Some(pos) = pointer.filter(|_| response.dragged()) {
        // While it is dragged only the card under it follows: the show moves when it is let
        // go, so a drag never starts a decoder on every frame.
        if storyboard {
            peek_moment(ui.ctx(), editor, scale.t(pos.x));
        }
    } else if focused {
        keep_arrows(ui, response.id);
        let by_part = view
            .segment
            .is_some_and(|segment| parts::keys(ui, editor, &segment, cursor, storyboard));
        if !by_part {
            handle_strip_keys(ui, editor, cursor_id, cursor, view, now, storyboard);
        }
    }
}

fn paint_frame(painter: &egui::Painter, rect: egui::Rect, focused: bool) {
    painter.rect_filled(rect, 4.0, crate::theme::RAISED);
    let border = if focused {
        Stroke::new(1.5, crate::theme::SIGNAL)
    } else {
        Stroke::new(1.0, crate::theme::LINE)
    };
    painter.rect_stroke(rect, 4.0, border, egui::StrokeKind::Inside);
}

/// Left and right are the strip's own: they do not hand the keyboard to the next control.
fn keep_arrows(ui: &egui::Ui, id: egui::Id) {
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            id,
            egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            },
        );
    });
}

/// The strip's hover text, its pointer and what a screen reader is told of it.
fn named_strip(
    response: egui::Response,
    editor: &Editor,
    view: &View,
    scale: &Scale,
    at: f64,
    locked: bool,
) -> egui::Response {
    let into = at - view.from;
    let label = format!("{}: {} of {}", view.name, clock(into), clock(view.seconds));
    let has_parts = view.segment.is_some_and(|s| parts::any(editor, &s));
    let tip = match response.hover_pos() {
        _ if locked => LIVE.to_string(),
        Some(pos) if view.seconds > 0.0 => {
            let t = scale.t(pos.x);
            let part = view
                .segment
                .and_then(|s| parts::name_at(editor, &s, t))
                .map(|name| format!(" · {name}"))
                .unwrap_or_default();
            format!(
                "{}{part} · Click to hear it from here",
                clock(t - view.from)
            )
        }
        _ if has_parts => "Arrow keys pick a part, Enter plays from it".to_string(),
        _ => "Click, drag or use arrow keys to play the music from there".to_string(),
    };
    response.widget_info(move || egui::WidgetInfo::slider(!locked, into, &label));
    let response = response.on_hover_text(tip);
    if locked {
        response
    } else {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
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

/// What the part of the song that is on at `at` seconds of the show's timeline is called: during
/// a crossfade, of the song coming in. `None` when no song plays then or its parts are not known.
pub(super) fn part_name_at(editor: &Editor, at: f64) -> Option<&'static str> {
    let segments = editor.project.soundtrack.segments();
    let segment = segments.iter().rev().find(|s| s.sounds_at(at))?;
    parts::name_at(editor, segment, at)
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
    view: &View,
    now: f64,
    storyboard: bool,
) {
    let (from, total) = (view.from, view.seconds);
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
        Some(from + cursor_step(cursor - from, total, d))
    } else if jump_home {
        Some(from)
    } else if jump_end {
        Some(from + total.max(0.0))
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

/// Bars that are drawn as one column.
struct Column {
    x0: f32,
    x1: f32,
    energy: f64,
    color: egui::Color32,
}

/// The bars of `beat` as columns at least two points wide: a mix of two hours has more bars
/// than the strip has points, and the loudest of those that share one is what is seen.
fn columns(beat: &SongBeat, segment: &Segment, scale: &Scale) -> Vec<Column> {
    let end = segment.start + segment.end;
    let mut out: Vec<Column> = Vec::new();
    let mut before: Option<f64> = None;
    for (i, (&bar, &energy)) in beat.bars.iter().zip(&beat.energy).enumerate() {
        if !bar.is_finite() {
            continue;
        }
        let at = segment.start + bar;
        if at >= end {
            break;
        }
        let energy = if energy.is_finite() {
            energy.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let next = beat
            .bars
            .get(i + 1)
            .copied()
            .filter(|b| b.is_finite())
            .map_or(end, |b| (segment.start + b).min(end));
        let (x0, x1) = (scale.x(at), scale.x(next));
        let color = bar_color(energy, before);
        match out.last_mut().filter(|last| x1 - last.x0 < 2.0) {
            Some(last) => {
                last.x1 = x1;
                if energy > last.energy {
                    last.energy = energy;
                    last.color = color;
                }
            }
            None => out.push(Column {
                x0,
                x1,
                energy,
                color,
            }),
        }
        before = Some(energy);
    }
    out
}

/// One song's bars, phrase ticks, and song joins between where it starts and the next song.
fn paint_song(painter: &egui::Painter, scale: &Scale, editor: &Editor, segment: &Segment) {
    let rect = scale.rect;
    let Some(track) = editor.project.soundtrack.tracks.get(segment.track) else {
        return;
    };
    if segment.start > scale.from {
        painter.vline(
            scale.x(segment.start),
            rect.y_range(),
            Stroke::new(1.0, crate::theme::LINE),
        );
    }
    let Some(beat) = editor.project.beatmap.song(&track.path) else {
        return;
    };
    for column in columns(beat, segment, scale) {
        let height = ((rect.height() - 12.0) * column.energy as f32).max(2.0);
        let gap = if column.x1 - column.x0 > 2.5 {
            1.0
        } else {
            0.0
        };
        let right = (column.x1 - gap)
            .max(column.x0 + 1.0)
            .min(rect.right() - 1.0);
        let bottom = rect.bottom() - 6.0;
        let column_rect = egui::Rect::from_min_max(
            egui::pos2(column.x0, bottom - height),
            egui::pos2(right, bottom),
        );
        painter.rect_filled(column_rect, 1.0, column.color);
    }
    if !beat.has_clear_beat() {
        return;
    }
    let mut last = f32::NEG_INFINITY;
    for bar in beat.bars.iter().step_by(4) {
        let x = scale.x(segment.start + bar);
        if x - last < 5.0 || *bar >= segment.end {
            continue;
        }
        last = x;
        painter.vline(
            x,
            rect.top() + 1.0..=rect.top() + 5.0,
            Stroke::new(1.0, crate::theme::TEXT.linear_multiply(0.45)),
        );
    }
}

/// The hits of light of the show there is, as ticks along the bottom.
fn paint_hits(painter: &egui::Painter, scale: &Scale, cues: &[Cue]) {
    let rect = scale.rect;
    let mut last = f32::NEG_INFINITY;
    for (cue, at) in cues.iter().zip(start_times(cues)) {
        if !cue.is_hit() || at < scale.from || at > scale.from + scale.total {
            continue;
        }
        let x = scale.x(at);
        if x - last < 3.0 {
            continue;
        }
        last = x;
        painter.vline(
            x,
            rect.bottom() - 5.0..=rect.bottom() - 1.0,
            Stroke::new(1.5, crate::theme::TEXT),
        );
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

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn scale_and_cursor_handle_zero_and_non_finite_totals() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 0.0), egui::vec2(200.0, 50.0));
        let zero = Scale {
            rect,
            from: 0.0,
            total: 0.0,
        };
        assert_eq!(zero.x(5.0), 10.0);
        assert_eq!(zero.t(100.0), 0.0);
        let nan = Scale {
            rect,
            from: 0.0,
            total: f64::NAN,
        };
        assert_eq!(nan.x(f64::NAN), 10.0);
        assert_eq!(nan.t(100.0), 0.0);
        let normal = Scale {
            rect,
            from: 0.0,
            total: 100.0,
        };
        assert_eq!(normal.x(50.0), 110.0);
        assert!((normal.t(110.0) - 50.0).abs() < 1e-6);
        // One song of many: the strip begins where the song does.
        let second = Scale {
            rect,
            from: 40.0,
            total: 20.0,
        };
        assert_eq!(second.x(50.0), 110.0);
        assert!((second.t(110.0) - 50.0).abs() < 1e-6);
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

    #[test]
    fn a_two_hour_mix_is_drawn_with_no_more_columns_than_there_is_room_for() {
        let beat = SongBeat {
            bpm: 120.0,
            bars: (0..3600).map(|i| f64::from(i) * 2.0).collect(),
            energy: (0..3600)
                .map(|i| if i == 1000 { 1.0 } else { 0.3 })
                .collect(),
            ..SongBeat::default()
        };
        let segment = Segment {
            track: 0,
            start: 0.0,
            end: 7200.0,
            fade_in: 0.0,
            fade_out: 0.0,
        };
        let scale = Scale {
            rect: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 50.0)),
            from: 0.0,
            total: 7200.0,
        };
        let drawn = columns(&beat, &segment, &scale);
        assert!(drawn.len() <= 300, "{}", drawn.len());
        assert!(
            drawn.iter().any(|c| c.energy == 1.0),
            "the one loud bar is still seen"
        );
        let last = drawn.last().map_or(0.0, |c| c.x1);
        assert!((last - 300.0).abs() < 1.0);
    }
}
