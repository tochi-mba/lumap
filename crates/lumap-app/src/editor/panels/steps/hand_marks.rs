//! Hands drawn from their 21 points: over a camera's picture, with the number of each and the
//! sign it makes, and as the small drawings that show how a sign is made. Only what the camera's
//! report says is drawn; nothing is worked out from the picture here.

use crate::theme::icons::{paint_icon, Icon};
use crate::theme::{INK, LINE, LIVE, MUTED, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_session::hand_watch::{HandNumbers, SignNow};
use lumap_session::vision::Seen;
use lumap_vision::fake_hand::{hand, Held};
use lumap_vision::gestures::{palm_size, pinch_point};
use lumap_vision::pointer::main_hand;

/// The lines between the 21 points of a hand, joint to joint.
const BONES: [[usize; 2]; 21] = [
    [0, 1],
    [1, 2],
    [2, 3],
    [3, 4],
    [0, 5],
    [5, 6],
    [6, 7],
    [7, 8],
    [5, 9],
    [9, 10],
    [10, 11],
    [11, 12],
    [9, 13],
    [13, 14],
    [14, 15],
    [15, 16],
    [13, 17],
    [17, 18],
    [18, 19],
    [19, 20],
    [0, 17],
];

/// How large the tile of one sign is.
const TILE: egui::Vec2 = egui::vec2(80.0, 86.0);

/// What is written beside the hands in a camera's picture.
pub struct Marks<'a> {
    /// The picture is shown as the person's mirror.
    pub mirrored: bool,
    /// How far a held fist has come towards wiping the paint, `0..=1`.
    pub wiping: Option<f64>,
    /// The number of each hand.
    pub numbers: &'a HandNumbers,
    /// The sign the first hand makes.
    pub sign: Option<SignNow>,
}

/// Draws every hand `seen` over the camera's picture at `rect`: its points and bones, its number,
/// and on the first one, which draws and makes signs, where it points, its sign and how far the
/// sign has been held. A hand the last picture missed is faint.
pub fn paint_hands(painter: &egui::Painter, rect: Rect, seen: &Seen, marks: &Marks<'_>) {
    let (w, h) = (f64::from(seen.size.0.max(1)), f64::from(seen.size.1.max(1)));
    let place = |p: Vec2| {
        let x = (p.x / w) as f32;
        let x = if marks.mirrored { 1.0 - x } else { x };
        egui::pos2(
            rect.min.x + x * rect.width(),
            rect.min.y + (p.y / h) as f32 * rect.height(),
        )
    };
    let first = main_hand(&seen.hands).map(|h| h.track);
    for hand in &seen.hands {
        let colour = if hand.carried {
            SIGNAL.gamma_multiply(0.4)
        } else {
            SIGNAL
        };
        // A hand across the room is a few pixels: its points must not cover it.
        let palm = palm_size(hand).unwrap_or_default() / w * f64::from(rect.width());
        let joint = (palm as f32 * 0.08).clamp(1.0, 2.5);
        skeleton(painter, &hand.landmarks.map(place), joint, colour);
        let sign = marks.sign.filter(|_| first == Some(hand.track));
        if first == Some(hand.track) {
            let tip = place(pinch_point(hand));
            painter.circle_stroke(tip, 8.0, Stroke::new(2.0, TEXT));
            if sign.is_some_and(|s| s.gesture == Gesture::Pinch) {
                painter.circle_filled(tip, 5.0, colour);
            }
            if let Some(share) = marks.wiping {
                crate::editor::outputs_paint::closing_ring(painter, tip, 15.0, (share, LIVE));
            }
        }
        if let Some(number) = marks.numbers.of(hand.track) {
            plate(painter, rect, place(hand.landmarks[0]), number, sign);
        }
    }
}

fn skeleton(painter: &egui::Painter, points: &[Pos2; 21], joint: f32, colour: Color32) {
    for [a, b] in BONES {
        painter.line_segment([points[a], points[b]], Stroke::new(joint * 0.6, colour));
    }
    for p in points {
        painter.circle_filled(*p, joint, colour);
    }
}

/// The hand's number and its sign, under the wrist and inside the picture at `rect`. The line
/// under them fills while the sign is held, and is full once it counts.
fn plate(painter: &egui::Painter, rect: Rect, wrist: Pos2, number: usize, sign: Option<SignNow>) {
    let words = sign.map_or_else(
        || number.to_string(),
        |s| format!("{number}  {}", s.gesture.label()),
    );
    let galley = painter.layout_no_wrap(words, egui::FontId::proportional(12.0), TEXT);
    let size = galley.size() + egui::vec2(10.0, 8.0);
    let most = (rect.max - size).max(rect.min);
    let min = (wrist + egui::vec2(-size.x / 2.0, 8.0)).clamp(rect.min, most);
    let plate = Rect::from_min_size(min, size);
    painter.rect_filled(plate, 4.0, INK.gamma_multiply(0.85));
    painter.galley(min + egui::vec2(5.0, 3.0), galley, TEXT);
    if let Some(sign) = sign {
        let line = Rect::from_min_max(egui::pos2(min.x, plate.max.y - 3.0), plate.max);
        painter.rect_filled(line, 1.0, LINE);
        let held = egui::vec2(size.x * sign.hold as f32, 3.0);
        painter.rect_filled(Rect::from_min_size(line.min, held), 1.0, SIGNAL);
    }
}

/// How the hand is held for `gesture`.
fn held(gesture: Gesture) -> Held {
    match gesture {
        Gesture::Pinch => Held::Pinch,
        Gesture::OpenPalm | Gesture::SwipeLeft | Gesture::SwipeRight => Held::Open,
        Gesture::Fist => Held::Fist,
        Gesture::ThumbsUp => Held::ThumbsUp,
        Gesture::Point => Held::Point,
    }
}

/// How `gesture` is made, in words.
#[must_use]
pub fn how_to_make(gesture: Gesture) -> &'static str {
    match gesture {
        Gesture::Pinch => "Open your hand, then put the tips of thumb and first finger together.",
        Gesture::OpenPalm => {
            "Raise your closed hand, then open it and hold it still, the palm to the camera."
        }
        Gesture::Fist => "Open your hand, then close all fingers and hold still.",
        Gesture::SwipeLeft => "Hold your open hand still, move it quickly to your left, and stop.",
        Gesture::SwipeRight => {
            "Hold your open hand still, move it quickly to your right, and stop."
        }
        Gesture::ThumbsUp => "Open your hand, then close your fingers and hold the thumb up.",
        Gesture::Point => "Open your hand, then close all fingers but the first.",
    }
}

/// One sign: a drawing of the hand that makes it, its name, a tick once lumap `read` it, and a
/// line that fills while it is held.
pub fn sign_tile(ui: &mut egui::Ui, gesture: Gesture, read: bool, now: Option<SignNow>) {
    let (rect, response) = ui.allocate_exact_size(TILE, egui::Sense::hover());
    let how = how_to_make(gesture);
    let state = if read { "Read." } else { "Not read yet." };
    let name = format!("{}: {state} {how}", gesture.label());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
    let response = response.on_hover_text(how);
    if !ui.is_rect_visible(response.rect) {
        return;
    }
    let painter = ui.painter_at(rect);
    let edge = if read { SIGNAL } else { LINE };
    painter.rect_filled(rect, 6.0, RAISED);
    painter.rect_stroke(rect, 6.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);
    let picture = Rect::from_min_size(rect.min + egui::vec2(16.0, 8.0), egui::vec2(48.0, 50.0));
    drawing(&painter, picture, gesture, if read { SIGNAL } else { TEXT });
    painter.text(
        egui::pos2(rect.center().x, rect.max.y - 16.0),
        egui::Align2::CENTER_CENTER,
        gesture.label(),
        egui::FontId::proportional(11.5),
        if read { TEXT } else { MUTED },
    );
    if read {
        let corner = Rect::from_min_size(
            egui::pos2(rect.max.x - 19.0, rect.min.y + 4.0),
            egui::Vec2::splat(15.0),
        );
        paint_icon(&painter, corner, Icon::Check, SIGNAL);
    }
    if let Some(sign) = now.filter(|s| s.gesture == gesture) {
        let from = egui::pos2(rect.min.x + 6.0, rect.max.y - 5.0);
        let long = (rect.width() - 12.0) * sign.hold as f32;
        painter.rect_filled(
            Rect::from_min_size(from, egui::vec2(long, 3.0)),
            1.0,
            SIGNAL,
        );
    }
}

/// The hand that makes `gesture`, as large as fits in `rect`; a swipe has its arrow under it.
fn drawing(painter: &egui::Painter, rect: Rect, gesture: Gesture, colour: Color32) {
    let way = match gesture {
        Gesture::SwipeLeft => -1.0,
        Gesture::SwipeRight => 1.0,
        _ => 0.0,
    };
    let mut room = rect;
    if way != 0.0 {
        room.max.y -= 12.0;
        let from = egui::pos2(rect.center().x - way * 16.0, rect.max.y - 5.0);
        painter.arrow(from, egui::vec2(way * 32.0, 0.0), Stroke::new(1.5, colour));
    }
    let points = hand(held(gesture), Vec2::ZERO, 1.0, 0)
        .landmarks
        .map(|p| egui::pos2(p.x as f32, p.y as f32));
    let round = Rect::from_points(&points);
    let scale = (room.width() / round.width()).min(room.height() / round.height());
    let points = points.map(|p| room.center() + (p - round.center()) * scale);
    skeleton(painter, &points, 2.2, colour);
}
