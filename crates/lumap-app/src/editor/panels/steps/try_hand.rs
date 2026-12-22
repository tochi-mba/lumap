//! "Try your hand": the one place that shows what lumap sees of a hand. It has three doors, all
//! under its name: beside paint that is drawn by hand, beside Hands above the canvas, and on the
//! Camera card where signs are tied to things. Each has a mark with the state in a few words.

use super::super::super::Editor;
use super::super::PanelState;
use crate::theme::PillTone;
use eframe::egui::{self, RichText, Stroke};
use lumap_core::cammap::{CamKey, Gesture};
use lumap_core::project::LooksAt;
use lumap_session::hand_point::{meant, reading};
use lumap_session::hand_sight::{late_words, HandSight};
use lumap_session::vision::Seen;
use lumap_sources::Frame;
use lumap_vision::gestures::pinch_point;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The name of the window and of every button that opens it.
pub const TRY_HAND: &str = "Try your hand";
/// The switch that says whether hands are followed at all.
pub const FOLLOW: &str = "Follow hands";
/// The button that undoes the last wipe.
pub const BRING_BACK: &str = "Bring the paint back";

/// How long an answer about the hand models is kept: it is read from the disk.
const MODELS_KEPT: Duration = Duration::from_secs(2);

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

/// What the app knows of the hand in this frame.
#[derive(Clone)]
pub struct HandNews {
    /// Whether it is seen, and why not.
    pub sight: HandSight,
    /// How many seconds late the camera is, when that is enough to notice.
    pub late: Option<f64>,
    /// Something follows hands now, so there is a state to tell.
    pub wanted: bool,
    /// The camera's last report.
    pub seen: Option<Seen>,
    /// The camera faces the person, so its picture is shown as their mirror.
    pub mirrored: bool,
    /// Its newest picture, while the window is open.
    pub frame: Option<Arc<Frame>>,
}

/// The window's state.
#[derive(Default)]
pub struct TryHand {
    /// Whether the window is open.
    pub open: bool,
    /// What the app knows, made anew in every frame.
    pub news: Option<HandNews>,
    /// What a test says the camera sees.
    #[cfg(test)]
    pub pretend: Option<HandNews>,
    /// Why hands cannot be followed on this computer, and when that was looked up.
    models: Option<(Instant, Option<String>)>,
    /// The picture as a texture, and when it was made.
    picture: Option<(f64, egui::TextureHandle)>,
}

impl TryHand {
    /// Why hands cannot be followed on this computer, when they cannot.
    pub fn missing(&mut self, now: Instant) -> Option<String> {
        let kept = self
            .models
            .as_ref()
            .filter(|(at, _)| now.saturating_duration_since(*at) < MODELS_KEPT);
        if let Some((_, why)) = kept {
            return why.clone();
        }
        let why = super::room::hands_missing();
        self.models = Some((now, why.clone()));
        why
    }
}

/// The button that opens the window, with a mark beside it that says whether the hand is seen.
pub fn door(ui: &mut egui::Ui, state: &mut PanelState) {
    if ui
        .button(TRY_HAND)
        .on_hover_text("See what the camera sees of your hand, and which sign it makes")
        .clicked()
    {
        state.try_hand.open = true;
    }
    if let Some(news) = &state.try_hand.news {
        let blocked = matches!(news.sight, HandSight::Off | HandSight::Missing(_));
        if news.wanted || blocked {
            crate::theme::pill_tone(ui, news.sight.short(), tone(&news.sight))
                .on_hover_text(news.sight.words());
        }
    }
}

fn tone(sight: &HandSight) -> PillTone {
    match sight {
        HandSight::Seen => PillTone::Signal,
        HandSight::Missing(_) | HandSight::Stopped => PillTone::Live,
        _ => PillTone::Neutral,
    }
}

/// On the Camera card: the door, why signs cannot be made here, and whose left a swipe goes to.
pub fn for_signs(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState) {
    ui.horizontal_wrapped(|ui| door(ui, state));
    let news = state.try_hand.news.as_ref();
    if let Some(HandSight::Missing(why)) = news.map(|n| &n.sight) {
        let words = HandSight::Missing(why.clone()).words();
        ui.colored_label(crate::theme::LIVE, words);
        ui.label(
            RichText::new("Zones work without them. Installing lumap again puts them back.")
                .weak()
                .small(),
        );
    }
    let camera = &editor.project.camera;
    let swipes = camera.map.mappings.iter().any(|m| {
        matches!(
            m.key,
            CamKey::Gesture {
                gesture: Gesture::SwipeLeft | Gesture::SwipeRight
            }
        )
    });
    if swipes || editor.cam_learn.is_some() {
        let words = match camera.looks_at(&camera.main_camera()) {
            LooksAt::Wall => {
                "Swipe left means your left when the camera is behind you, looking at the wall. \
                 If it faces you, set Looks at to People in the room for it, in Rig."
            }
            LooksAt::People | LooksAt::Desk => {
                "Swipe left means your left: this camera faces you, as Rig says."
            }
        };
        ui.label(RichText::new(words).weak().small());
    }
}

/// The window, while it is open. A live show closes it (see `LumapApp::tell_of_the_hand`).
pub fn window(ctx: &egui::Context, editor: &mut Editor, state: &mut PanelState) {
    if !state.try_hand.open {
        return;
    }
    let mut open = true;
    let room = ctx.content_rect();
    let width = (room.width() - 48.0).clamp(240.0, 480.0);
    egui::Window::new(TRY_HAND)
        .open(&mut open)
        .default_width(width)
        .max_width(width)
        .max_height((room.height() - 64.0).max(160.0))
        .resizable(false)
        .collapsible(false)
        .vscroll(true)
        .show(ctx, |ui| contents(ui, editor, &mut state.try_hand));
    state.try_hand.open = open;
    // It follows the hand, so it keeps up with the camera.
    ctx.request_repaint_after(Duration::from_millis(33));
}

fn contents(ui: &mut egui::Ui, editor: &mut Editor, hand: &mut TryHand) {
    let news = hand.news.clone();
    let wiping = editor.hands.wiping;
    picture(ui, hand, news.as_ref(), wiping);
    // Room for the longest of them, so that nothing below jumps while the hand comes and goes.
    ui.vertical(|ui| {
        ui.set_min_height(84.0);
        let Some(news) = &news else {
            return;
        };
        let words = RichText::new(news.sight.words()).family(crate::theme::strong_family());
        ui.label(words);
        if news.sight == HandSight::Seen {
            let sign = sign_words(news, wiping.is_some());
            ui.label(sign);
        }
        if let Some(seconds) = news.late {
            ui.label(RichText::new(late_words(seconds)).weak());
        }
    });
    ui.horizontal_wrapped(|ui| {
        let mut follow = !editor.hands.off;
        crate::theme::toggle(ui, &mut follow, FOLLOW).on_hover_text(
            "Off: no hand draws, moves a corner or makes a sign, until you turn it on again or \
             start lumap anew",
        );
        editor.hands.off = !follow;
        if editor.can_bring_paint_back()
            && ui
                .button(BRING_BACK)
                .on_hover_text("Undo the last wipe")
                .clicked()
        {
            editor.bring_paint_back();
        }
    });
    ui.label(
        RichText::new(
            "Pinch to draw or to hold a corner. Hold any other sign for a moment. Keep a fist \
             closed for a second to wipe the paint.",
        )
        .weak()
        .small(),
    );
}

/// Which sign the hand makes, in words.
fn sign_words(news: &HandNews, wiping: bool) -> String {
    if wiping {
        return "Keep your fist closed to wipe the paint. Open it to stop.".into();
    }
    let readings = news
        .seen
        .as_ref()
        .map(|s| meant(&s.gestures, news.mirrored));
    let readings = readings.unwrap_or_default();
    Gesture::ALL
        .into_iter()
        .find(|g| reading(&readings, *g) >= 0.5)
        .map_or_else(
            || "It makes no sign now.".to_string(),
            |g| format!("Your sign: {}.", g.label()),
        )
}

/// The camera's picture with the hand's points on it.
fn picture(ui: &mut egui::Ui, hand: &mut TryHand, news: Option<&HandNews>, wiping: Option<f64>) {
    let frame = news.and_then(|n| n.frame.as_ref());
    let shape = frame.map_or(9.0 / 16.0, |f| f.height as f32 / f.width.max(1) as f32);
    let width = ui.available_width();
    // A phone held upright sends a tall picture: it is made to fit.
    let height = (width * shape).min(300.0);
    let size = egui::vec2((height / shape).min(width), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "Your hand, as the camera sees it")
    });
    ui.painter().rect_filled(rect, 6.0, crate::theme::INK);
    let (Some(news), Some(frame)) = (news, frame) else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No picture yet",
            egui::FontId::proportional(13.0),
            crate::theme::MUTED,
        );
        return;
    };
    let t = ui.input(|i| i.time);
    if hand.picture.as_ref().is_none_or(|(at, _)| t - *at >= 0.05) {
        let image =
            crate::editor::thumbs::downscale_rgba(&frame.rgba, frame.width, frame.height, 480);
        let options = egui::TextureOptions::LINEAR;
        if let Some((at, texture)) = &mut hand.picture {
            texture.set(image, options);
            *at = t;
        } else {
            let texture = ui.ctx().load_texture("try-hand", image, options);
            hand.picture = Some((t, texture));
        }
    }
    let Some((_, texture)) = &hand.picture else {
        return;
    };
    let (left, right) = if news.mirrored {
        (1.0, 0.0)
    } else {
        (0.0, 1.0)
    };
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(right, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(seen) = &news.seen {
        paint_hands(&ui.painter_at(rect), rect, seen, news.mirrored, wiping);
    }
}

/// Draws the 21 points of every hand `seen` over the camera's picture at `rect`. One the last
/// picture missed is faint, and `wiping` (`0..=1`) closes a ring round the hand that wipes.
pub fn paint_hands(
    painter: &egui::Painter,
    rect: egui::Rect,
    seen: &Seen,
    mirrored: bool,
    wiping: Option<f64>,
) {
    let (w, h) = (f64::from(seen.size.0.max(1)), f64::from(seen.size.1.max(1)));
    let place = |p: lumap_core::geom::Vec2| {
        let x = (p.x / w) as f32;
        let x = if mirrored { 1.0 - x } else { x };
        egui::pos2(
            rect.min.x + x * rect.width(),
            rect.min.y + (p.y / h) as f32 * rect.height(),
        )
    };
    for (i, hand) in seen.hands.iter().enumerate() {
        let colour = if hand.carried {
            crate::theme::SIGNAL.gamma_multiply(0.4)
        } else {
            crate::theme::SIGNAL
        };
        let points = hand.landmarks.map(place);
        for [a, b] in BONES {
            painter.line_segment([points[a], points[b]], Stroke::new(1.5, colour));
        }
        for p in points {
            painter.circle_filled(p, 2.5, colour);
        }
        let tip = place(pinch_point(hand));
        // The first hand is the one that draws and makes signs.
        if i == 0 {
            painter.circle_stroke(tip, 8.0, Stroke::new(2.0, egui::Color32::WHITE));
            if reading(&seen.gestures, Gesture::Pinch) >= 0.5 {
                painter.circle_filled(tip, 5.0, colour);
            }
            if let Some(share) = wiping {
                crate::editor::outputs_paint::closing_ring(painter, tip, 15.0, share);
            }
        }
    }
}
