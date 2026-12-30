//! "Try your hands": the one place that shows what lumap sees of a hand and which signs it
//! reads. Nothing in the show changes while it is open. It has a door, under its name, wherever
//! hands are turned on or a sign is given something to do: beside paint that is drawn by hand,
//! beside Hands above the canvas, on the Camera card, and beside the sign of an automation. All
//! but the last have a mark with the state in a few words.

use super::super::super::Editor;
use super::super::PanelState;
use super::hand_marks::{paint_hands, sign_tile, Marks};
use crate::theme::PillTone;
use eframe::egui::{self, RichText};
use lumap_core::cammap::{CamKey, Gesture};
use lumap_core::project::LooksAt;
use lumap_session::hand_sight::HandSight;
use lumap_session::hand_watch::{HandNumbers, SignNow, SignWatch};
use lumap_session::vision::Seen;
use lumap_sources::Frame;
use lumap_vision::gestures::{AlmostSign, Lacks};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The name of the window and of every button that opens it.
pub const TRY_HAND: &str = "Try your hands";
/// The switch that says whether hands are followed at all.
pub const FOLLOW: &str = "Follow hands";
/// The button that undoes the last wipe.
pub const BRING_BACK: &str = "Bring the paint back";
/// The switch that keeps the ring round a hand on the wall in a live show.
pub const RING_LIVE: &str = "Show the ring in a live show";
/// The switch that lets lumap set the camera while it follows a hand.
pub const SET_FOR_HANDS: &str = "Set the camera for quick hands";
/// The button that closes the window.
pub const DONE: &str = "Done";

/// How long an answer about the hand models is kept: it is read from the disk.
const MODELS_KEPT: Duration = Duration::from_secs(2);

/// What the app knows of the hand in this frame.
#[derive(Clone)]
pub struct HandNews {
    /// Whether it is seen, and why not: the line that is told, which stands for a while.
    pub sight: HandSight,
    /// Something follows hands now, so there is a state to tell.
    pub wanted: bool,
    /// The camera's last report.
    pub seen: Option<Seen>,
    /// The camera faces the person, so its picture is shown as their mirror.
    pub mirrored: bool,
    /// Its newest picture, while the window is open.
    pub frame: Option<Arc<Frame>>,
    /// The sign the hand makes.
    pub sign: Option<SignNow>,
}

/// What the window shows of the camera's settings, made anew in every frame.
#[derive(Debug, Clone, Default)]
pub struct CameraForHands {
    /// lumap may set it.
    pub on: bool,
    /// The person changed that just now.
    pub set: Option<bool>,
    /// How it stands, in words.
    pub told: Option<String>,
    /// The camera that is held at settings of lumap's, by the key the hub opens it by.
    pub held: Option<String>,
}

/// The window's state.
#[derive(Default)]
pub struct TryHand {
    /// Whether the window is open.
    pub open: bool,
    /// What the app knows, made anew in every frame.
    pub news: Option<HandNews>,
    /// How the camera is set for the hand.
    pub camera: CameraForHands,
    /// The number of each followed hand.
    pub numbers: HandNumbers,
    /// The sign the hand makes, and the ones that were read since the window opened.
    pub signs: SignWatch,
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

    /// As if the hand models were installed: tests run without them.
    #[cfg(test)]
    pub fn pretend_models(&mut self) {
        self.models = Some((Instant::now() + Duration::from_hours(1), None));
    }

    /// What to write beside the hands of the report `seen`. The sign, and the fist that wipes,
    /// are told of the camera whose hand is followed for them, and of no other.
    pub fn marks(&self, seen: &Seen, mirrored: bool, wiping: Option<f64>) -> Marks<'_> {
        let same = self.news.as_ref().filter(|n| {
            let told = n.seen.as_ref().map(|s| &s.camera);
            told == Some(&seen.camera)
        });
        Marks {
            mirrored,
            wiping: wiping.filter(|_| same.is_some()),
            numbers: &self.numbers,
            sign: same.and_then(|n| n.sign),
        }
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

fn asked_id() -> egui::Id {
    egui::Id::unique("lumap-try-your-hands-asked")
}

/// The same button where nothing of the panels' state is at hand.
pub fn small_door(ui: &mut egui::Ui) {
    if ui
        .small_button(TRY_HAND)
        .on_hover_text("See whether lumap reads your sign, without starting anything")
        .clicked()
    {
        ui.data_mut(|d| d.insert_temp(asked_id(), true));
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
    if let Some(news) = news {
        if matches!(news.sight, HandSight::Missing(_)) {
            ui.colored_label(crate::theme::LIVE, news.sight.words());
            ui.label(RichText::new("Zones work without them.").weak().small());
        } else if news.wanted {
            let min_h = ui.text_style_height(&egui::TextStyle::Small);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), min_h),
                egui::Layout::left_to_right(egui::Align::Min),
                |ui| {
                    ui.set_min_height(min_h);
                    if news.sight != HandSight::Seen {
                        ui.label(RichText::new(news.sight.words()).weak().small());
                    }
                },
            );
        }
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

/// The window, while it is open. A live show closes it (see `LumapApp::tell_of_the_hand`), and so
/// does Escape.
pub fn window(ctx: &egui::Context, editor: &mut Editor, state: &mut PanelState) {
    let asked = ctx.data_mut(|d| d.remove_temp::<bool>(asked_id()));
    state.try_hand.open |= asked.is_some();
    if editor.show_mode {
        state.try_hand.open = false;
    }
    if !state.try_hand.open {
        return;
    }
    let mut open = true;
    let mut done = false;
    let room = ctx.content_rect();
    let width = (room.width() - 48.0).clamp(240.0, 480.0);
    egui::Window::new(TRY_HAND)
        .open(&mut open)
        .default_width(width)
        .max_width(width)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            // Only what is above the switches scrolls: the way out is always on the screen.
            egui::ScrollArea::vertical()
                .max_height((room.height() - 300.0).max(120.0))
                .auto_shrink([false, true])
                .show(ui, |ui| contents(ui, editor, &mut state.try_hand));
            done = switches(ui, editor, &mut state.try_hand.camera);
        });
    state.try_hand.open = open && !done;
    // It follows the hand, so it keeps up with the camera.
    ctx.request_repaint_after(Duration::from_millis(33));
}

fn contents(ui: &mut egui::Ui, editor: &Editor, hand: &mut TryHand) {
    let nothing = if editor.cam_learn.is_some() {
        "Nothing in the show changes while this is open. Camera learn waits until you close it."
    } else {
        "Nothing in the show changes while this is open."
    };
    ui.label(RichText::new(nothing).weak().small());
    let news = hand.news.clone();
    if let Some(news) = news.as_ref() {
        if matches!(news.sight, HandSight::Missing(_)) {
            what_is_missing(ui, editor, &news.sight);
            return;
        }
    }
    picture(ui, hand, news.as_ref());
    // Room for the longest of them, so that nothing below jumps while the hand comes and goes.
    ui.vertical(|ui| {
        ui.set_min_height(66.0);
        let Some(news) = &news else {
            return;
        };
        told(ui, &news.sight);
        if news.sight.good() > 0 {
            ui.label(sign_words(
                news.sign,
                news.seen.as_ref().and_then(|s| s.almost),
            ));
        }
    });
    let read = hand.signs.how_many();
    crate::theme::section_header(ui, "Signs");
    ui.horizontal_wrapped(|ui| {
        for gesture in Gesture::ALL {
            let now = news.as_ref().and_then(|n| n.sign);
            sign_tile(ui, gesture, hand.signs.was_read(gesture), now);
        }
    });
    let all = Gesture::ALL.len();
    let words = if read == all {
        "lumap read every sign.".to_string()
    } else {
        format!(
            "{read} of {all} signs read. Open your hand, make the sign and hold it for a moment."
        )
    };
    ui.label(RichText::new(words).weak().small());
}

/// The line about the hand, read aloud when it changes.
fn told(ui: &mut egui::Ui, sight: &HandSight) {
    let words = RichText::new(sight.words()).family(crate::theme::strong_family());
    let line = ui.label(words);
    line.ctx.accesskit_node_builder(line.id, |node| {
        node.set_live(egui::accesskit::Live::Polite);
    });
}

/// Without the hand files there is nothing to try: what is missing, and where to get it.
fn what_is_missing(ui: &mut egui::Ui, editor: &Editor, sight: &HandSight) {
    told(ui, sight);
    super::super::dialogs::help_topics::external_url_button(
        ui,
        "Get the lumap installer",
        crate::update::offer::RELEASES_PAGE,
        editor.show_mode,
        !editor.open_outputs.is_empty(),
    );
}

/// What can be switched here. True when the window is done with.
fn switches(ui: &mut egui::Ui, editor: &mut Editor, camera: &mut CameraForHands) -> bool {
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        let mut follow = editor.hands_enabled();
        let follow_switch = crate::theme::toggle(ui, &mut follow, FOLLOW).on_hover_text(
            "Off: no hand draws, moves a corner or makes a sign, until you turn it on again \
             (zones and Blackout still work)",
        );
        if follow_switch.changed() {
            let clock = editor.sources.time();
            editor.set_hands_enabled(follow, clock);
        }
        let mut ring = editor.project.camera.hand_ring_live;
        let ring_switch = crate::theme::toggle(ui, &mut ring, RING_LIVE).on_hover_text(
            "The ring that marks your hand on the wall. Off, you see it while you make the show \
             and the audience never does",
        );
        if ring_switch.changed() {
            editor.edit_named(RING_LIVE, |p| p.camera.hand_ring_live = ring);
        }
        let mut set = camera.on;
        let set_switch = crate::theme::toggle(ui, &mut set, SET_FOR_HANDS).on_hover_text(
            "While lumap follows your hand, the webcam takes shorter pictures, so that a quick \
             hand is not a smear. The camera's picture can look darker or grainier meanwhile. It \
             gets its own settings back afterwards. This works with webcams on Windows",
        );
        if set_switch.changed() {
            (camera.on, camera.set) = (set, Some(set));
        }
    });
    if let Some(told) = &camera.told {
        ui.add(egui::Label::new(RichText::new(told).weak().small()).wrap());
    }
    let mut done = false;
    ui.horizontal_wrapped(|ui| {
        done = crate::theme::primary_button(ui, DONE)
            .on_hover_text("Closes this. Escape does the same")
            .clicked();
        if editor.can_bring_paint_back()
            && ui
                .button(BRING_BACK)
                .on_hover_text("Undo the last wipe")
                .clicked()
        {
            editor.bring_paint_back();
        }
    });
    done
}

/// Which sign the hand makes, in words, and what the one it `almost` makes lacks.
fn sign_words(sign: Option<SignNow>, almost: Option<AlmostSign>) -> String {
    if let Some(almost) = almost.filter(|_| !sign.is_some_and(|s| s.counts())) {
        let lacks = match almost.lacks {
            Lacks::Raised => "hold your hand up, fingers to the top.",
            Lacks::OpenFirst => "open your hand first, then make the sign.",
            Lacks::CloseFirst => "close your hand first, then open it and hold it up.",
            Lacks::Closed => "close your fingers all the way.",
            Lacks::Turned => "turn your palm or its back to the camera.",
            Lacks::Still => "hold your hand still.",
        };
        return format!("{}: {lacks}", almost.gesture.label());
    }
    match sign {
        None => "It makes no sign now.".into(),
        Some(sign) if sign.counts() => format!("Your sign: {}.", sign.gesture.label()),
        Some(sign) => format!("{}: hold it a moment longer.", sign.gesture.label()),
    }
}

/// The camera's picture with the hand's points on it.
fn picture(ui: &mut egui::Ui, hand: &mut TryHand, news: Option<&HandNews>) {
    let frame = news.and_then(|n| n.frame.as_ref());
    let shape = frame.map_or_else(
        || {
            hand.picture.as_ref().map_or(9.0 / 16.0, |(_, tex)| {
                let s = tex.size_vec2();
                s.y / s.x.max(1.0)
            })
        },
        |f| f.height as f32 / f.width.max(1) as f32,
    );
    let width = ui.available_width();
    // A phone held upright sends a tall picture: it is made to fit.
    let height = (width * shape).min(240.0);
    let size = egui::vec2((height / shape).min(width), height);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "Your hand, as the camera sees it")
    });
    ui.painter().rect_filled(rect, 6.0, crate::theme::INK);
    if let (Some(_news), Some(frame)) = (news, frame) {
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
    }
    let Some((_, texture)) = &hand.picture else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "No picture yet",
            egui::FontId::proportional(13.0),
            crate::theme::MUTED,
        );
        return;
    };
    let mirrored = news.is_some_and(|n| n.mirrored);
    let (left, right) = if mirrored { (1.0, 0.0) } else { (0.0, 1.0) };
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(right, 1.0)),
        egui::Color32::WHITE,
    );
    if let Some(seen) = news.and_then(|n| n.seen.as_ref()) {
        // No fist wipes anything here.
        let marks = hand.marks(seen, mirrored, None);
        paint_hands(&ui.painter_at(rect), rect, seen, &marks);
    }
}
