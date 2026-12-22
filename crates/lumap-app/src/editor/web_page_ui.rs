//! A web page on a surface, at the computer: the address line in the *Screen or window*
//! picker, the question a phone's request puts up, the page that is on its way, and the line
//! that says a phone may use a window.

use super::lab::{guard, plugin};
use super::{Editor, LumapApp};
use eframe::egui::{self, RichText};
use lumap_core::web_page::front_and_owner;
use lumap_session::state::window_remote::{AllowedPhone, AskedAbout, WindowAnswer, WindowQuestion};
use lumap_sources::live_input::web_page::ERR_WINDOWS_ONLY;
use std::sync::PoisonError;

/// Label of the address field.
const ADDRESS: &str = "Web page";
/// The most letters of a phone's, a surface's or a window's name that are shown. A site is
/// never cut: its end says whose it is.
const LONGEST_NAME: usize = 32;

pub(super) fn short(name: &str) -> String {
    if name.chars().count() <= LONGEST_NAME {
        return name.to_string();
    }
    let start: String = name.chars().take(LONGEST_NAME - 3).collect();
    format!("{start}...")
}

fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The address line of the picker: a page needs no window to be open already. Returns true
/// once the page is on its way, when the picker can close.
pub(super) fn picker_address(ui: &mut egui::Ui, editor: &mut Editor) -> bool {
    if editor.screens.picker.retarget_source.is_some() {
        return false;
    }
    let mut targets = editor.selected_surfaces();
    if targets.is_empty() {
        targets.clone_from(&editor.screens.picker.target_surfaces);
    }
    let on = match targets.as_slice() {
        [] => "the wall".to_string(),
        [one] => short(one),
        many => format!("{} surfaces", many.len()),
    };
    let ready = editor.page_refusal();
    let mut go = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label(ADDRESS);
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut editor.screens.picker.web_address)
                    .desired_width(260.0)
                    .hint_text("Paste a link, such as a YouTube film"),
            )
            .labelled_by(label.id);
        let refusal = if editor.screens.picker.web_address.trim().is_empty() {
            Some("Paste a link first.".to_string())
        } else if targets.is_empty() {
            Some("Select a surface first.".to_string())
        } else {
            ready.clone().err()
        };
        let button = ui
            .add_enabled(
                refusal.is_none(),
                egui::Button::new(format!("Put web page on {on}")),
            )
            .on_disabled_hover_text(refusal.clone().unwrap_or_default())
            .on_hover_text("Opens the page in a browser window of lumap's own and shows it there");
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        go = refusal.is_none() && (button.clicked() || entered);
    });
    if ready.is_err_and(|why| why == ERR_WINDOWS_ONLY) {
        ui.label(RichText::new(ERR_WINDOWS_ONLY).weak().small());
    }
    if !go {
        return false;
    }
    let address = editor.screens.picker.web_address.clone();
    match editor.open_page_here(&address, &targets) {
        Ok(()) => {
            editor.screens.picker.web_address.clear();
            true
        }
        Err(why) => {
            editor.screens.picker.error = Some(why);
            false
        }
    }
}

/// What `phones` may do between them, and no more than that.
fn may_do(phones: &[AllowedPhone]) -> &'static str {
    let pages = phones.iter().any(|p| p.pages);
    match (pages, phones.iter().any(|p| p.windows)) {
        (true, true) => "can open web pages or use a window",
        (false, true) => "can use a window",
        _ => "can open web pages",
    }
}

/// One press ends it: shown the whole time a phone may use a window or open a page. A phone
/// lumap does not know is never in it, because its yes is over with its one page.
pub(super) fn phones_line(ui: &mut egui::Ui, editor: &mut Editor) {
    let phones = editor.window_phones();
    let who = match phones.as_slice() {
        [] => return,
        [one] => capital(&short(&one.name)),
        many => format!("{} phones", many.len()),
    };
    let each: Vec<String> = phones
        .iter()
        .map(|p| {
            let does = may_do(std::slice::from_ref(p));
            format!("{} {does}.", capital(&p.name))
        })
        .collect();
    let stop = ui
        .add(
            egui::Button::new(
                RichText::new(format!("{who} {} here: stop", may_do(&phones)))
                    .small()
                    .color(crate::theme::CANVAS_BG),
            )
            .fill(crate::theme::WARNING),
        )
        .on_hover_text(format!(
            "{} Click to stop it now, also for phones you always allow.",
            each.join(" ")
        ));
    if stop.clicked() {
        editor.stop_window_phones();
    }
}

/// Seconds a new question is up before it takes a yes, so a click that was meant for what was
/// there before, also for the question before it, cannot give one.
const BEFORE_A_YES: f64 = 0.7;

/// How long a yes lasts, said the same way everywhere.
const LASTS: &str = "until lumap closes or another show is opened";

/// What a yes to `q` means, in full.
fn meaning(q: &WindowQuestion) -> String {
    match q.about {
        AskedAbout::Page if q.paired => format!(
            "\"Open it\" lets this phone open other web pages too, {LASTS}. It cannot see them, \
             or tap or type in them. If you also let it work this page, it can see the page and \
             tap and type in it, which includes accounts you signed in to in lumap's browser. \
             \"Always\" lets it open pages without asking, in every show and after lumap is \
             started again, until you stop it."
        ),
        AskedAbout::Page => "This is for this one page only, and nothing is remembered: lumap \
             does not know this phone."
            .into(),
        AskedAbout::OwnPage => format!(
            "It can then see this page and tap and type in it, {LASTS}. That includes accounts \
             you signed in to in lumap's browser. It does not reach your own browser tabs."
        ),
        AskedAbout::Window => format!(
            "This gives the phone the use of your computer, not only this window. It can see it \
             and tap and type in it as if it sat here, {LASTS}."
        ),
    }
}

/// Said under the buttons while a yes could be a phone's own click.
pub(super) const PHONE_HANDS: &str =
    "A phone used this computer a moment ago, so a yes does not count yet. \
     Wait a second, then answer with the computer's own mouse or keyboard.";

/// The same, for a question the owner can also answer on the page of their own phone.
pub(super) const PHONE_HANDS_ASK: &str =
    "A phone used this computer a moment ago, so a yes does not count yet. \
     Wait a second, then answer with the computer's own mouse or keyboard, \
     or answer on the lumap page of your own phone.";

/// The same, on a control that takes a person's press and asks nothing.
pub(super) const PHONE_HANDS_PRESS: &str =
    "A phone used this computer a moment ago, so this does not count yet. \
     Wait a second, then press it with the computer's own mouse or keyboard.";

/// A click or key of this frame can be a phone's.
#[derive(Clone, Copy)]
struct PhoneHand(bool);

/// A phone's click met a control it may not answer.
#[derive(Clone, Copy)]
struct PhoneRefused;

/// True while a click in the editor can be a phone's that has this computer's pointer: it
/// arrives like a person's, so no control that takes a yes counts it.
pub(super) fn is_a_phone(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<PhoneHand>(egui::Id::NULL))
        .is_some_and(|hand| hand.0)
}

/// For a control that takes a yes: true when the lab, or a phone, may have pressed it. That is
/// refused, and said in the lab's answer or on the status line.
pub(super) fn refuse_all_but_a_person(ctx: &egui::Context) -> bool {
    if plugin::refuse_the_lab(ctx) {
        return true;
    }
    let phone = is_a_phone(ctx);
    if phone {
        ctx.data_mut(|d| d.insert_temp(egui::Id::NULL, PhoneRefused));
    }
    phone
}

/// Says to the controls that take a yes whether a phone's hands are on this computer, before any
/// of them looks at this frame's clicks.
pub(super) fn say_whose_hands(ctx: &egui::Context, editor: &mut Editor) {
    editor.look_for_phone_hands();
    let (moved, pressed) = ctx.input(|i| {
        let any = |f: fn(&egui::Event) -> bool| i.events.iter().any(f);
        (
            any(|e| matches!(e, egui::Event::PointerMoved(_))),
            any(|e| matches!(e, egui::Event::PointerButton { pressed: true, .. })),
        )
    });
    editor.pointer_used_here(moved, pressed);
    let phone = editor.phone_hands_on();
    let refused = ctx.data_mut(|d| {
        d.insert_temp(egui::Id::NULL, PhoneHand(phone));
        let refused = d.get_temp::<PhoneRefused>(egui::Id::NULL).is_some();
        d.remove::<PhoneRefused>(egui::Id::NULL);
        refused
    });
    if refused {
        editor.status = PHONE_HANDS.into();
    }
    if phone {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

/// The small print of opening a page.
const PAGE_CAN: &str = "A web page can reach devices on your network, and lumap does not block \
     its downloads or pop-ups. If lumap stops unexpectedly, the browser window stays open.";

/// The whole name of a site, wrapped and never cut, its end standing out: anybody can put
/// `youtube.com.` in front of a name of their own.
fn site(ui: &mut egui::Ui, name: &str) {
    let (front, owner) = front_and_owner(name);
    let font = egui::FontId::proportional(18.0);
    let mut job = egui::text::LayoutJob::default();
    for (part, color) in [
        (front, ui.visuals().weak_text_color()),
        (owner, crate::theme::SIGNAL),
    ] {
        if !part.is_empty() {
            job.append(part, 0.0, egui::TextFormat::simple(font.clone(), color));
        }
    }
    ui.add(egui::Label::new(job).wrap());
}

/// Shows `q`. It takes a yes once it has been `read`, and only while no phone's hands are on
/// the computer (`phone_hands`).
fn question(
    ctx: &egui::Context,
    q: &WindowQuestion,
    read: bool,
    phone_hands: bool,
) -> Option<WindowAnswer> {
    let mut answer = None;
    let phone = capital(&short(&q.phone));
    egui::Window::new("A phone asks")
        .id(egui::Id::unique("lumap-window-question"))
        .anchor(egui::Align2::CENTER_TOP, [0.0, 72.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(440.0);
            if q.about == AskedAbout::Page {
                let asks = format!("{phone} wants to open this web page on the wall:");
                ui.label(RichText::new(asks).strong());
                site(ui, &q.what);
            } else {
                let asks = format!("{phone} wants to use the window {}.", short(&q.what));
                ui.label(RichText::new(asks).strong());
            }
            ui.label(meaning(q));
            if q.about == AskedAbout::Page {
                ui.label(RichText::new(PAGE_CAN).weak().small());
            }
            ui.add_space(6.0);
            // A button of this question is not the same button in the next one.
            ui.push_id(q.serial, |ui| {
                ui.horizontal_wrapped(|ui| {
                    // The safe answer first, and none of them on a key: a person typing in
                    // lumap when it comes up must not say yes by accident.
                    if ui.button("No, not now").clicked() {
                        answer = Some(WindowAnswer::No);
                    }
                    for (text, yes) in yeses(q) {
                        let ready = read && !phone_hands;
                        if ui
                            .add_enabled(ready, egui::Button::new(text))
                            .on_disabled_hover_text(if phone_hands {
                                PHONE_HANDS
                            } else {
                                "A moment, so that the question can be read first."
                            })
                            .clicked()
                        {
                            answer = Some(yes);
                        }
                    }
                });
            });
            // Below them, so that no button moves under a pointer.
            if phone_hands {
                ui.label(PHONE_HANDS);
            }
        });
    answer
}

/// The ways to say yes to `q`, the smallest first.
fn yeses(q: &WindowQuestion) -> Vec<(&'static str, WindowAnswer)> {
    match q.about {
        AskedAbout::Page if q.paired => vec![
            ("Open it", WindowAnswer::Yes),
            (
                "Open it and let this phone work it",
                WindowAnswer::YesAndWork,
            ),
            ("Always let this phone open web pages", WindowAnswer::Always),
        ],
        AskedAbout::Page => vec![("Open it", WindowAnswer::Yes)],
        AskedAbout::OwnPage | AskedAbout::Window => {
            vec![("Allow this phone", WindowAnswer::Yes)]
        }
    }
}

/// The page on its way, or why it did not come.
fn page_window(ctx: &egui::Context, editor: &mut Editor) {
    let opening = editor.page_opening().map(str::to_string);
    let failed = editor.failed_page().map(|f| f.why.clone());
    if opening.is_none() && failed.is_none() {
        return;
    }
    egui::Window::new("Web page on the wall")
        .id(egui::Id::unique("lumap-web-page-opening"))
        .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -72.0])
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.set_max_width(420.0);
            if let Some(site) = opening {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Opening {site}. This can take half a minute."));
                });
                if ui.button("Stop opening it").clicked() {
                    editor.cancel_page_opening();
                }
                return;
            }
            ui.label(failed.unwrap_or_default());
            ui.label(
                RichText::new(
                    "Its link can go on the wall as a QR code, for people to open on their \
                     own phone.",
                )
                .weak(),
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("Show the link as a QR code").clicked() {
                    if let Err(why) = editor.failed_page_as_qr() {
                        editor.problem(why);
                    }
                }
                if ui.button("Leave it").clicked() {
                    editor.dismiss_failed_page();
                }
            });
        });
}

impl LumapApp {
    /// Keeps the phones that are always allowed in the settings. At the end of every frame,
    /// whichever page is up and the last one too: *stop* is in show mode as well.
    pub(super) fn keep_window_phones(&mut self) {
        if !self.settings_applied {
            return;
        }
        if !self.editor.window_remote.always_known {
            self.editor.always_allow_pages(&self.settings.window_phones);
        }
        let always = &self.editor.window_remote.always;
        if !always.iter().eq(self.settings.window_phones.iter()) {
            self.settings.window_phones = always.iter().cloned().collect();
            self.settings.save();
        }
    }

    /// The question and the page on its way.
    pub(super) fn web_pages(&mut self, ctx: &egui::Context) {
        // After everything of this frame that can cover the screens or start a show.
        self.editor.window_brakes();
        let asked = self.editor.window_question().cloned();
        {
            let lab = self.lab.plugin_handle();
            let mut lab = lab.lock().unwrap_or_else(PoisonError::into_inner);
            self.editor.window_remote.lab_hands = guard::lab_was_last(&lab);
            if asked.is_some() {
                plugin::let_go(&mut lab);
            }
        }
        if let Some(q) = asked {
            self.ask_person(ctx, &q);
        }
        page_window(ctx, &mut self.editor);
    }

    /// Shows `q` and passes the answer on. A question takes a yes only once it has itself been
    /// up for a moment, however soon it follows another.
    fn ask_person(&mut self, ctx: &egui::Context, q: &WindowQuestion) {
        let seen = egui::Id::unique("lumap-window-question-seen");
        let now = ctx.input(|i| i.time);
        let last = ctx.data(|d| d.get_temp::<(u64, f64)>(seen));
        let since = last
            .filter(|(serial, _)| *serial == q.serial)
            .map(|(_, at)| at);
        if since.is_none() {
            ctx.data_mut(|d| d.insert_temp(seen, (q.serial, now)));
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(
                egui::UserAttentionType::Informational,
            ));
        }
        let read = since.is_some_and(|at| now - at >= BEFORE_A_YES);
        let phone_hands = self.editor.phone_hands_on();
        if !read || phone_hands {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if let Some(answer) = question(ctx, q, read, phone_hands) {
            self.editor.answer_window_question(q.serial, answer);
        }
    }
}
