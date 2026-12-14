//! The Beat & energy card under the show maker: the music's bars and loud passages as the show
//! maker heard them, drawn along the show's timeline with a playhead that plays the music from
//! where it is put. The tempo of a song is put right here (x0.5, x2, Tap BPM), the made show
//! can keep your own surfaces lit, and a made show that no longer matches its music says so.

use super::super::super::Editor;
use super::super::PanelState;
use super::controllers::card;
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::beatmap::tapped_bpm;
use lumap_core::soundtrack::{clock, Segment};

/// The accessible name of the strip.
pub const STRIP_LABEL: &str = "Beat and energy";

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
            strip(ui, editor);
            song_tempo(ui, editor, state);
        }
        let mut keep = editor.project.beatmap.keep_surfaces;
        let r = ui
            .add_enabled(
                !editor.show_mode,
                egui::Checkbox::new(&mut keep, "Keep my surface content"),
            )
            .on_hover_text(
                "Making the show puts its looks on top of what your own surfaces show, instead \
                 of turning them off",
            )
            .on_disabled_hover_text("Unlock the editor to change how the show is made");
        if r.changed() {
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
                .add_enabled(can, egui::Button::new("Rebuild show"))
                .on_hover_text(
                    "The music, a tempo or Keep my surface content changed since the show was \
                     made: make it again to follow them (one undo step)",
                )
                .on_disabled_hover_text("Unlock the editor, or wait for the listening to end")
                .clicked()
            {
                editor.make_show(seconds);
            }
        }
        if heard
            && ui
                .add_enabled(can, egui::Button::new("Listen again"))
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
        let f = if self.total > 0.0 {
            (t / self.total).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.rect.left() + self.rect.width() * f as f32
    }

    fn t(&self, x: f32) -> f64 {
        let f = f64::from(((x - self.rect.left()) / self.rect.width().max(1.0)).clamp(0.0, 1.0));
        f * self.total
    }
}

/// The strip itself: every heard bar as a column as tall as it is loud, the songs' joins, and
/// the playhead. A click or a drag plays the music from there.
fn strip(ui: &mut egui::Ui, editor: &mut Editor) {
    let now = editor.sources.time();
    let music = editor.project.soundtrack.clone();
    let segments = music.segments();
    let total = music.seconds();
    let width = ui.available_width().max(120.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 44.0), Sense::click_and_drag());
    let scale = Scale { rect, total };
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 3.0, crate::theme::RAISED);
    for segment in &segments {
        paint_song(&painter, &scale, editor, segment);
    }
    let playhead = editor.jukebox.position(now);
    if let Some(at) = playhead {
        let x = scale.x(at);
        painter.vline(x, rect.y_range(), Stroke::new(2.0, crate::theme::TEXT));
    }
    let label = format!(
        "{STRIP_LABEL}: {} of {}",
        clock(playhead.unwrap_or(0.0)),
        clock(total)
    );
    let response = response
        .on_hover_text("Click or drag to play the music from there")
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    response.widget_info(move || egui::WidgetInfo::labeled(egui::Role::Slider, true, &label));
    let released = response.clicked() || response.drag_stopped();
    if let Some(pos) = response.interact_pointer_pos().filter(|_| released) {
        editor.play_music_from(scale.t(pos.x), now);
    }
}

/// One song's bars, between where it starts and where the next one comes in.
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
    for (i, (bar, energy)) in beat.bars.iter().zip(&beat.energy).enumerate() {
        let at = segment.start + bar;
        if at >= end {
            break;
        }
        let next = beat
            .bars
            .get(i + 1)
            .map_or(end, |b| (segment.start + b).min(end));
        let height = (rect.height() - 4.0) * energy.clamp(0.0, 1.0) as f32;
        let column = egui::Rect::from_min_max(
            egui::pos2(scale.x(at), rect.bottom() - 2.0 - height),
            egui::pos2(
                (scale.x(next) - 1.0).max(scale.x(at) + 1.0),
                rect.bottom() - 2.0,
            ),
        );
        let colour = if *energy > 0.75 {
            crate::theme::SIGNAL
        } else {
            crate::theme::MUTED
        };
        painter.rect_filled(column, 1.0, colour);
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

/// The song's name and tempo, and the buttons that put the tempo right.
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
    let bpm = editor.song_beat(i).map(|b| b.bpm);
    let locked = editor.show_mode;
    let taps_id = egui::Id::unique("lumap-beat-taps");
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(name).strong());
        match bpm {
            Some(bpm) => ui.label(format!("{bpm:.0} BPM")),
            None => ui.label(RichText::new("not heard").weak()),
        };
        let can = bpm.is_some() && !locked;
        let why = if locked {
            "Unlock the editor to change the tempo"
        } else {
            "Make the show first: lumap listens to the song for its tempo"
        };
        if ui
            .add_enabled(can, egui::Button::new("x0.5"))
            .on_hover_text("Half the tempo: the show maker heard it twice too fast")
            .on_disabled_hover_text(why)
            .clicked()
        {
            editor.scale_bpm(i, 0.5);
        }
        if ui
            .add_enabled(can, egui::Button::new("x2"))
            .on_hover_text("Double the tempo: the show maker heard it twice too slow")
            .on_disabled_hover_text(why)
            .clicked()
        {
            editor.scale_bpm(i, 2.0);
        }
        let tap = ui
            .add_enabled(can, egui::Button::new("Tap BPM"))
            .on_hover_text("Tap along with the beat, four times or more")
            .on_disabled_hover_text(why);
        let mut taps: Vec<f64> = ui.data(|d| d.get_temp(taps_id)).unwrap_or_default();
        if tap.clicked() {
            taps.push(ui.input(|input| input.time));
            if let Some(tapped) = tapped_bpm(&taps).filter(|_| taps.len() >= 4) {
                editor.set_bpm(i, tapped);
            }
            let keep = taps.len().saturating_sub(16);
            taps.drain(..keep);
            ui.data_mut(|d| d.insert_temp(taps_id, taps.clone()));
        }
        if let Some(tapped) = tapped_bpm(&taps) {
            ui.label(RichText::new(format!("tapped {tapped:.0}")).weak().small());
        }
    });
}
