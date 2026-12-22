//! The parts of a song on its strip: named blocks above the bars, whose edges are dragged to
//! another bar, and under the strip the same parts as a list of buttons, for the keyboard, for
//! a screen reader, and for a song with more parts than there is room to name. A part is told
//! by its name and by the shape of its block, never by a colour.

use super::{play_from, Scale, LIVE};
use crate::editor::Editor;
use crate::theme::{named, TARGET};
use eframe::egui::{self, accesskit, Key, RichText, Sense, Stroke};
use lumap_core::beatmap::SongBeat;
use lumap_core::song_parts::{PartKind, SongPart};
use lumap_core::soundtrack::{clock, Segment};
use std::fmt::Write as _;

/// How tall the row of blocks is: as tall as anything that is pressed.
pub(in crate::editor) const HEIGHT: f32 = TARGET;
/// Lists longer than this scroll in a box of their own.
const LONG: usize = 16;

/// Moves the picked part's beginning a bar towards the start of the song.
pub const EARLIER: &str = "Begin a bar earlier";
/// Moves it a bar on.
pub const LATER: &str = "Begin a bar later";
/// Puts it back where lumap heard it.
pub const BACK: &str = "Put the part back";

/// The part that was picked last, and the song it is of.
#[derive(Clone, PartialEq)]
struct Pick {
    path: String,
    part: usize,
}

fn pick_id() -> egui::Id {
    egui::Id::unique("lumap-song-strip-pick")
}

fn beat_of<'a>(editor: &'a Editor, segment: &Segment) -> Option<&'a SongBeat> {
    editor
        .song_beat(segment.track)
        .filter(|b| !b.parts.is_empty())
}

/// The parts that are heard before the music is cut or the song ends.
fn sounding<'a>(beat: &'a SongBeat, segment: &Segment) -> &'a [SongPart] {
    let end = beat.parts.partition_point(|p| p.from < segment.end);
    &beat.parts[..end]
}

fn picked(ui: &egui::Ui, beat: &SongBeat) -> Option<usize> {
    let pick: Pick = ui.data(|d| d.get_temp(pick_id()))?;
    (pick.path == beat.path && pick.part < beat.parts.len()).then_some(pick.part)
}

fn pick(ui: &egui::Ui, path: &str, part: usize) {
    let path = path.to_string();
    ui.data_mut(|d| d.insert_temp(pick_id(), Pick { path, part }));
}

/// Which of `parts` is on at `into` seconds into the song.
fn part_at(parts: &[SongPart], into: f64) -> Option<usize> {
    parts.iter().rposition(|p| p.from <= into)
}

/// True when the song on the strip has parts.
pub(super) fn any(editor: &Editor, segment: &Segment) -> bool {
    beat_of(editor, segment).is_some()
}

/// What the part on at `at` on the show's timeline is called.
pub(super) fn name_at(editor: &Editor, segment: &Segment, at: f64) -> Option<&'static str> {
    let parts = sounding(beat_of(editor, segment)?, segment);
    let i = part_at(parts, at - segment.start)?;
    Some(parts[i].kind.label())
}

/// Picks the part on at `at` on the show's timeline.
pub(super) fn pick_at(ui: &egui::Ui, editor: &Editor, segment: &Segment, at: f64) {
    if let Some(beat) = beat_of(editor, segment) {
        if let Some(i) = part_at(sounding(beat, segment), at - segment.start) {
            pick(ui, &beat.path, i);
        }
    }
}

/// How high a block's shape begins and ends, as shares of its height.
fn shape(kind: PartKind) -> (f32, f32) {
    match kind {
        PartKind::Start => (0.1, 0.4),
        PartKind::Quiet => (0.3, 0.3),
        PartKind::Steady => (0.6, 0.6),
        PartKind::Rising => (0.1, 1.0),
        PartKind::Big => (1.0, 1.0),
        PartKind::Break => (0.08, 0.08),
        PartKind::End => (0.4, 0.05),
    }
}

fn paint_block(painter: &egui::Painter, rect: egui::Rect, n: usize, kind: PartKind, on: bool) {
    let (from, to) = shape(kind);
    let y = |share: f32| rect.bottom() - rect.height() * share;
    let outline = vec![
        rect.left_bottom(),
        egui::pos2(rect.left(), y(from)),
        egui::pos2(rect.right(), y(to)),
        rect.right_bottom(),
    ];
    painter.add(egui::Shape::convex_polygon(
        outline,
        crate::theme::MUTED.linear_multiply(0.3),
        Stroke::NONE,
    ));
    let edge = if on {
        Stroke::new(1.5, crate::theme::SIGNAL)
    } else {
        Stroke::new(1.0, crate::theme::LINE)
    };
    painter.rect_stroke(rect, 2.0, edge, egui::StrokeKind::Inside);
    // Its name when there is room, else its number in the list, else the shape alone.
    for text in [kind.label().to_string(), n.to_string()] {
        let font = egui::FontId::proportional(11.0);
        let galley = painter.layout_no_wrap(text, font, crate::theme::TEXT);
        if galley.size().x + 8.0 <= rect.width() {
            let at = rect.center() - galley.size() / 2.0;
            painter.galley(at, galley, crate::theme::TEXT);
            break;
        }
    }
}

/// The song's parts as blocks along the top of its strip, and the edges between them, which can
/// be dragged.
pub(super) fn blocks(ui: &mut egui::Ui, editor: &mut Editor, segment: &Segment, scale: &Scale) {
    let Some(beat) = beat_of(editor, segment).cloned() else {
        return;
    };
    let parts = sounding(&beat, segment);
    let on = picked(ui, &beat);
    let row = scale.rect.with_max_y(scale.rect.top() + HEIGHT);
    let painter = ui.painter_at(scale.rect);
    let x = |into: f64| scale.x(segment.start + into);
    for (i, part) in parts.iter().enumerate() {
        let block = egui::Rect::from_x_y_ranges(x(part.from)..=x(part.to), row.y_range());
        paint_block(&painter, block.shrink(1.0), i + 1, part.kind, on == Some(i));
    }
    for (i, part) in parts.iter().enumerate().skip(1) {
        let edge = x(part.from);
        if beat.cut_heard_at(i).is_some() {
            // Moved by hand: a small diamond on the edge.
            let c = egui::pos2(edge, row.center().y);
            let diamond = [(0.0, -4.0), (4.0, 0.0), (0.0, 4.0), (-4.0, 0.0)];
            painter.add(egui::Shape::convex_polygon(
                diamond.map(|(dx, dy)| c + egui::vec2(dx, dy)).to_vec(),
                crate::theme::TEXT,
                Stroke::new(1.0, crate::theme::INK),
            ));
        }
        if editor.show_mode {
            continue;
        }
        // Half way to its neighbours at most, so each edge can be taken hold of.
        let near = (edge - x(parts[i - 1].from)).min(x(part.to) - edge) / 2.0;
        let grip = egui::Rect::from_center_size(
            egui::pos2(edge, row.center().y),
            egui::vec2(near.clamp(2.0, 7.0) * 2.0, HEIGHT),
        );
        let id = ui.scope_id().with(("song-part-edge", segment.track, i));
        let r = ui
            .interact(grip, id, Sense::DRAG)
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        if r.drag_started() {
            let from = ui.input(|i| i.pointer.press_origin());
            if let Some(from) = from.or_else(|| r.interact_pointer_pos()) {
                ui.data_mut(|d| d.insert_temp(id, from.x));
            }
        }
        // How far it was dragged, from where it was taken hold of: a click moves nothing.
        let dragged = r.interact_pointer_pos().map(|p| {
            let from: f32 = ui.data(|d| d.get_temp(id)).unwrap_or(p.x);
            p.x - from
        });
        let to = dragged
            .filter(|dx| dx.abs() >= 2.0)
            .and_then(|dx| beat.cut_lands(i, scale.t(edge + dx) - segment.start));
        let Some(to) = to else {
            continue;
        };
        if r.dragged() {
            painter.vline(
                x(to),
                scale.rect.y_range(),
                Stroke::new(2.0, crate::theme::SIGNAL),
            );
            r.show_tooltip_text(format!("{} begins at {}", part.kind.label(), clock(to)));
        } else if r.drag_stopped() {
            pick(ui, &beat.path, i);
            editor.move_cut(segment.track, i, to);
        }
    }
}

/// The keyboard on the strip of a song with parts: left and right pick a part, Home and End the
/// first and the last, Enter plays from it. With Shift the arrows are the strip's own small
/// steps. True when a key was one of these.
pub(super) fn keys(
    ui: &egui::Ui,
    editor: &mut Editor,
    segment: &Segment,
    cursor: f64,
    storyboard: bool,
) -> bool {
    let Some(beat) = beat_of(editor, segment) else {
        return false;
    };
    let parts = sounding(beat, segment);
    let here = picked(ui, beat)
        .filter(|i| *i < parts.len())
        .or_else(|| part_at(parts, cursor - segment.start));
    let step = ui.input(|i| {
        if i.modifiers.shift {
            None
        } else {
            part_step(i, here, parts.len())
        }
    });
    if let Some(to) = step {
        pick(ui, &beat.path, to);
        return true;
    }
    let play = ui.input(|i| i.key_pressed(Key::Enter) || i.key_pressed(Key::Space));
    let at = picked(ui, beat).and_then(|i| parts.get(i)).map(|p| p.from);
    match at.filter(|_| play) {
        Some(from) => {
            let now = editor.sources.time();
            play_from(editor, storyboard, segment.start + from, now);
            true
        }
        None => false,
    }
}

/// The part an arrow key, Home or End goes to from `here`, of `count`.
fn part_step(input: &egui::InputState, here: Option<usize>, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    if input.key_pressed(Key::ArrowRight) {
        Some(here.map_or(0, |i| (i + 1).min(last)))
    } else if input.key_pressed(Key::ArrowLeft) {
        Some(here.map_or(0, |i| i.saturating_sub(1)))
    } else if input.key_pressed(Key::Home) {
        Some(0)
    } else {
        input.key_pressed(Key::End).then_some(last)
    }
}

/// Everything about part `i` in words, beginning with what is written on its button.
fn in_words(beat: &SongBeat, parts: &[SongPart], i: usize) -> String {
    let part = &parts[i];
    let mut said = format!(
        "{} to {}, part {} of {}",
        written(part, i),
        clock(part.to),
        i + 1,
        parts.len()
    );
    if let Some(first) = parts[..i].iter().position(|p| p.group == part.group) {
        let _ = write!(said, ", sounds like part {}", first + 1);
    }
    if beat.cut_heard_at(i).is_some() {
        said.push_str(", moved by hand");
    }
    said
}

/// What is written on the button of part `i`.
fn written(part: &SongPart, i: usize) -> String {
    format!("{} {} {}", i + 1, part.kind.label(), clock(part.from))
}

/// The parts as a list of buttons under the strip: press one to hear it. Then what can be done
/// with the one that is picked.
pub(super) fn list(ui: &mut egui::Ui, editor: &mut Editor, segment: &Segment, storyboard: bool) {
    let Some(song) = editor.project.soundtrack.tracks.get(segment.track) else {
        return;
    };
    let name = song.label();
    let Some(beat) = editor.song_beat(segment.track).cloned() else {
        return;
    };
    if beat.parts.is_empty() {
        let why = if beat.bars.is_empty() {
            "No parts: the song is silent, or too short to tell."
        } else {
            "No parts yet: this song was heard by an older lumap. Listen again finds them."
        };
        ui.label(RichText::new(why).weak().small());
        return;
    }
    let parts = sounding(&beat, segment);
    let show = |ui: &mut egui::Ui, editor: &mut Editor| {
        ui.horizontal_wrapped(|ui| {
            ui.ctx().accesskit_node_builder(ui.unique_id(), |node| {
                node.set_role(accesskit::Role::List);
                node.set_label(format!("Parts of {name}"));
            });
            buttons(ui, editor, segment, &beat, parts, storyboard);
        });
    };
    if parts.len() > LONG {
        egui::ScrollArea::vertical()
            .id_salt("lumap-song-parts")
            .max_height(TARGET * 4.0 + 12.0)
            .show(ui, |ui| show(ui, editor));
    } else {
        show(ui, editor);
    }
    match picked(ui, &beat).filter(|i| *i < parts.len()) {
        Some(i) => picked_part(ui, editor, segment.track, &beat, i),
        None => {
            ui.label(
                RichText::new("Press a part to hear it. Drag its edge on the strip to move it.")
                    .weak()
                    .small(),
            );
        }
    }
}

fn buttons(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    segment: &Segment,
    beat: &SongBeat,
    parts: &[SongPart],
    storyboard: bool,
) {
    let on = picked(ui, beat);
    let mut rows = Vec::with_capacity(parts.len());
    for (i, part) in parts.iter().enumerate() {
        let r = named(
            ui.add_enabled(
                !editor.show_mode,
                egui::Button::selectable(on == Some(i), written(part, i))
                    .min_size(egui::vec2(0.0, TARGET)),
            )
            .on_disabled_hover_text(LIVE),
            &in_words(beat, parts, i),
        );
        if r.clicked() {
            pick(ui, &beat.path, i);
            let now = editor.sources.time();
            play_from(editor, storyboard, segment.start + part.from, now);
        }
        rows.push(r);
    }
    // Left and right go from part to part, whatever row they are on.
    let Some(here) = rows.iter().position(egui::Response::has_focus) else {
        return;
    };
    super::keep_arrows(ui, rows[here].id);
    if let Some(to) = ui.input(|i| part_step(i, Some(here), rows.len())) {
        pick(ui, &beat.path, to);
        rows[to].request_focus();
        rows[to].scroll_to_me(None);
    }
}

/// The picked part: where it begins, and moving that a bar at a time or back.
fn picked_part(ui: &mut egui::Ui, editor: &mut Editor, track: usize, beat: &SongBeat, i: usize) {
    let part = &beat.parts[i];
    let label = part.kind.label();
    let heard = beat.cut_heard_at(i);
    let says = match heard {
        _ if i == 0 => format!("{label} is how the song begins: that stays where it is."),
        Some(heard) => format!(
            "{label} begins at {}. You moved it from {}, and listening again keeps it there.",
            clock(part.from),
            clock(heard)
        ),
        None => format!("{label} begins at {}.", clock(part.from)),
    };
    ui.label(RichText::new(says).weak().small());
    if i == 0 {
        return;
    }
    let locked = editor.show_mode;
    ui.horizontal_wrapped(|ui| {
        for (later, text, stuck) in [
            (false, EARLIER, "The part before it begins only a bar away."),
            (true, LATER, "The part after it begins only a bar away."),
        ] {
            let to = beat.cut_one_bar(i, later);
            let r = ui
                .add_enabled(
                    to.is_some() && !locked,
                    egui::Button::new(text).min_size(egui::vec2(0.0, TARGET)),
                )
                .on_hover_text("Moves where this part begins, as dragging its edge does")
                .on_disabled_hover_text(if locked { LIVE } else { stuck });
            if let (true, Some(to)) = (r.clicked(), to) {
                editor.move_cut(track, i, to);
            }
        }
        if heard.is_some() {
            let free = beat.with_cut_back(i) != *beat;
            let r = ui
                .add_enabled(
                    free && !locked,
                    egui::Button::new(BACK).min_size(egui::vec2(0.0, TARGET)),
                )
                .on_hover_text("Puts where this part begins back to where lumap heard it")
                .on_disabled_hover_text(if locked {
                    LIVE
                } else {
                    "Another part is there now: move that one first."
                });
            if r.clicked() {
                editor.put_cut_back(track, i);
            }
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_told_in_words_and_no_two_kinds_have_one_shape() {
        let part = |from: f64, to: f64, group: u16, kind: PartKind| SongPart {
            from,
            to,
            group,
            kind,
            sure: 1.0,
        };
        let beat = SongBeat {
            bpm: 120.0,
            bars: (0..40).map(|i| f64::from(i) * 2.0).collect(),
            parts: vec![
                part(0.0, 20.0, 0, PartKind::Start),
                part(20.0, 40.0, 1, PartKind::Big),
                part(40.0, 80.0, 1, PartKind::Big),
            ],
            ..SongBeat::default()
        };
        assert_eq!(
            in_words(&beat, &beat.parts, 1),
            "2 Big 0:20 to 0:40, part 2 of 3"
        );
        let moved = beat.with_cut(2, 50.0);
        assert_eq!(
            in_words(&moved, &moved.parts, 2),
            "3 Big 0:50 to 1:20, part 3 of 3, sounds like part 2, moved by hand"
        );
        assert_eq!(part_at(&beat.parts, 39.9), Some(1));
        let kinds = [
            PartKind::Start,
            PartKind::Quiet,
            PartKind::Steady,
            PartKind::Rising,
            PartKind::Big,
            PartKind::Break,
            PartKind::End,
        ];
        for (i, a) in kinds.iter().enumerate() {
            for b in &kinds[i + 1..] {
                let ((a0, a1), (b0, b1)) = (shape(*a), shape(*b));
                let apart = (a0 - b0).abs() + (a1 - b1).abs();
                assert!(apart > 0.15, "{a:?} and {b:?} look alike");
            }
        }
    }
}
