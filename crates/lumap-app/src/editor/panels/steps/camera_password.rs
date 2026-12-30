//! A network camera's password where it is typed, on the camera's row and once its camera is off
//! the show: *Remember it on this computer*, *Forget password*, and the box to type it again when
//! the camera did not take it. The rules are `lumap_session::state::private_here`'s.
//!
//! What lumap has is never put back in a box. Only a person at this computer remembers, forgets
//! or shows one: the lab's click and a phone's are refused, and the tree they read holds no
//! password ([`crate::theme::secret`]).

use super::camera_light;
use crate::editor::camera::CameraHub;
use crate::editor::lab::plugin::is_the_lab;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use crate::editor::Editor;
use crate::theme;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraKind, CameraSlot};
use lumap_sources::camera_hub::Reason;
use lumap_sources::live_input::camera::{
    clear_camera_cert_warning, pending_cert_warning, redact_url, trust_pending_camera_cert_anyway,
    CameraCredentials, CertDecision, CERT_STOP, CERT_USE_ANYWAY, REDIRECT_REFUSED_MSG,
    STORE_TIMEOUT_MSG,
};
use std::collections::BTreeMap;

/// Keeps the password in this computer's own password store.
pub const REMEMBER: &str = "Remember it on this computer";
/// Takes it out of there, and out of memory.
pub const FORGET: &str = "Forget password";
/// Gives the camera what was typed after it refused what lumap had.
pub const USE: &str = "Use this password";
/// Sends the camera what lumap has once more.
pub const AGAIN: &str = "Try it again";
/// Shows the redirect target when a camera sent lumap elsewhere.
pub const SHOW_ADDRESS: &str = "Show the address";
/// Hides the redirect target again.
pub const HIDE_ADDRESS: &str = "Hide the address";

const LIVE: &str = "You can change this when the show is over.";
const TYPE_FIRST: &str = "Type the password first.";
const WHAT_IT_DOES: &str = "Keeps it in this computer's own password store, so this camera opens \
                            by itself the next time lumap starts. It is sent to this camera's \
                            address only, and it is never in the show. Cameras at the same \
                            address share it. Unticked, lumap has it until it closes.";

/// What is being typed for the cameras that wait for a password, by slot id.
pub type Drafts = BTreeMap<String, Draft>;

/// A username and password being typed. Off at first, because this computer may not be the
/// person's own; on where one was remembered before.
#[derive(Clone, Default)]
pub struct Draft {
    /// The username.
    pub username: String,
    /// The password.
    pub password: String,
    /// It is shown as it is typed.
    pub show: bool,
    /// It is to be remembered.
    pub remember: bool,
}

impl std::fmt::Debug for Draft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Draft")
            .field("remember", &self.remember)
            .finish_non_exhaustive()
    }
}

/// The box a password is typed in, and the button beside it that shows it. `what` is what the
/// two are called by ear: "camera password".
pub fn password_box(
    ui: &mut egui::Ui,
    password: &mut String,
    show: &mut bool,
    (caption, hint, what): (&str, &str, &str),
) -> egui::Response {
    // Hidden again the moment something other than a person works lumap.
    *show &= !is_the_lab(ui.ctx());
    let label = ui.label("Password");
    let field = ui
        .add(
            egui::TextEdit::singleline(password)
                .password(!*show)
                .desired_width(110.0)
                .hint_text(hint),
        )
        .labelled_by(label.id);
    let field = theme::named(theme::secret(field), caption);
    let text = if *show { "Hide" } else { "Show" };
    let eye = ui.add(egui::Button::new(text).min_size(egui::vec2(0.0, theme::TARGET)));
    if theme::named(eye, &format!("{text} {what}")).clicked() && !refuse_all_but_a_person(ui.ctx())
    {
        *show = !*show;
    }
    field
}

/// *Remember it on this computer*, once there is a password to remember (`typed`). `name` is
/// what it is called by ear.
pub fn remember_tick(ui: &mut egui::Ui, on: &mut bool, typed: bool, name: &str) {
    let mut ticked = *on;
    let tick = ui
        .add_enabled(typed, egui::Checkbox::new(&mut ticked, REMEMBER))
        .on_hover_text(WHAT_IT_DOES)
        .on_disabled_hover_text(TYPE_FIRST);
    if theme::named(tick, name).changed() && !refuse_all_but_a_person(ui.ctx()) {
        *on = ticked;
    }
}

/// True when the row of `slot` asks for its password, so nothing else need say so.
pub fn wants_one(editor: &Editor, hub: &CameraHub, slot: &CameraSlot) -> bool {
    if !matches!(slot.kind, CameraKind::WifiCam { .. }) {
        return false;
    }
    let key = slot.hub_key();
    match hub.health(&key).reason {
        Reason::WantsPassword => true,
        // One that gives its picture took it.
        Reason::Good => false,
        _ => editor.camera_password(&key).refused,
    }
}

/// On a network camera's row: how its password is kept, or the box to type it in when the
/// camera wants one. `editing` says that the row's own fields are open, which have a box.
pub fn row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    drafts: &mut Drafts,
    (slot, editing): (&CameraSlot, bool),
) {
    if !matches!(slot.kind, CameraKind::WifiCam { .. }) {
        return;
    }
    let key = slot.hub_key();
    let health = hub.health(&key);
    if health.detail.contains(REDIRECT_REFUSED_MSG) {
        redirect_warning(ui, slot, &health.detail);
    } else if health.detail.contains(STORE_TIMEOUT_MSG) {
        ui.add(
            egui::Label::new(
                RichText::new(STORE_TIMEOUT_MSG)
                    .color(theme::WARNING)
                    .small(),
            )
            .wrap(),
        );
    }
    if let CameraKind::WifiCam { url, .. } = &slot.kind {
        cert_warning(ui, editor.cameras.scope(), url, &slot.name);
    }
    if wants_one(editor, hub, slot) {
        asks(ui, editor, hub, drafts, (slot, editing));
        return;
    }
    drafts.remove(&slot.id);
    let key = slot.hub_key();
    let password = editor.camera_password(&key);
    if password.remembered {
        ui.horizontal_wrapped(|ui| {
            small(ui, "This computer remembers its password.");
            forget_button(ui, editor, slot);
        });
    } else if editor.camera_password_is_for_now(&key) {
        ui.horizontal_wrapped(|ui| {
            small(ui, "lumap has its password until it closes.");
            let button = ui
                .add_enabled(!editor.show_mode, egui::Button::new(REMEMBER).small())
                .on_hover_text(WHAT_IT_DOES)
                .on_disabled_hover_text(LIVE);
            if theme::named(button, &format!("{REMEMBER}: {}", slot.name)).clicked()
                && !refuse_all_but_a_person(ui.ctx())
            {
                editor.remember_camera_password(&key, &slot.name);
            }
        });
    }
}

/// The camera wants a password, or did not take the one lumap has: that, once, and the box.
fn asks(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    drafts: &mut Drafts,
    (slot, editing): (&CameraSlot, bool),
) {
    let key = slot.hub_key();
    let password = editor.camera_password(&key);
    let says = if password.refused {
        "The camera did not take the username and password lumap has for it. lumap does not try \
         them again by itself, because many cameras lock after a few wrong ones."
    } else {
        "The camera asks for a username and password."
    };
    ui.add(egui::Label::new(RichText::new(says).color(theme::WARNING).small()).wrap());
    if editing {
        small(
            ui,
            "Type them in the fields below, then press Save changes.",
        );
    } else {
        let draft = drafts.entry(slot.id.clone()).or_insert_with(|| Draft {
            username: username_of(slot),
            remember: password.remembered,
            ..Draft::default()
        });
        if fields(ui, draft, &slot.name) && !refuse_all_but_a_person(ui.ctx()) {
            let creds = CameraCredentials {
                username: draft.username.trim().to_string(),
                password: std::mem::take(&mut draft.password),
            };
            let remember = draft.remember;
            drafts.remove(&slot.id);
            editor.type_camera_password(&key, &slot.name, creds, remember);
            camera_light::again(hub, &key);
            return;
        }
    }
    if !password.refused {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let again = ui
            .small_button(AGAIN)
            .on_hover_text("Sends the camera the same username and password once more");
        if theme::named(again, &format!("{AGAIN}: {}", slot.name)).clicked()
            && !refuse_all_but_a_person(ui.ctx())
        {
            editor.try_camera_password_again(&key);
            camera_light::again(hub, &key);
        }
        forget_button(ui, editor, slot);
    });
}

/// The username, the password, the tick and the button. True when they are to be used: by the
/// button, or by Enter in the password.
fn fields(ui: &mut egui::Ui, draft: &mut Draft, name: &str) -> bool {
    let mut entered = false;
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Username");
        let field = ui
            .add(
                egui::TextEdit::singleline(&mut draft.username)
                    .desired_width(110.0)
                    .hint_text("Optional"),
            )
            .labelled_by(label.id);
        theme::named(field, &format!("Username for {name}"));
        let field = password_box(
            ui,
            &mut draft.password,
            &mut draft.show,
            (
                &format!("Password for {name}"),
                "",
                &format!("password for {name}"),
            ),
        );
        entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    });
    let typed = !draft.password.is_empty();
    let caption = format!("{REMEMBER}: {name}");
    remember_tick(ui, &mut draft.remember, typed, &caption);
    let pressed = theme::primary_button_enabled(ui, typed, USE, TYPE_FIRST);
    typed && (theme::named(pressed, &format!("{USE}: {name}")).clicked() || entered)
}

fn forget_button(ui: &mut egui::Ui, editor: &mut Editor, slot: &CameraSlot) {
    let button = ui
        .add_enabled(!editor.show_mode, egui::Button::new(FORGET).small())
        .on_hover_text(
            "lumap forgets it here and in this computer's password store. A picture that runs \
             goes on until the camera is opened again.",
        )
        .on_disabled_hover_text(LIVE);
    if theme::named(button, &format!("{FORGET}: {}", slot.name)).clicked()
        && !refuse_all_but_a_person(ui.ctx())
    {
        editor.forget_camera_password(&slot.hub_key(), &slot.name);
    }
}

/// Under the list of cameras: the passwords this computer remembers that no row of the list can
/// forget, each with the button that forgets it. Nothing when there are none.
pub fn elsewhere(ui: &mut egui::Ui, editor: &mut Editor) {
    let places = editor.camera_passwords_elsewhere();
    if places.is_empty() {
        return;
    }
    let title = format!("Remembered for other cameras ({})", places.len());
    egui::CollapsingHeader::new(title)
        .id_salt("lumap-camera-passwords-elsewhere")
        .show(ui, |ui| {
            small(
                ui,
                "This computer remembers a password for each of these addresses. No camera on \
                 the list above has it.",
            );
            for place in places {
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(&place).small());
                    let button = ui
                        .add_enabled(!editor.show_mode, egui::Button::new(FORGET).small())
                        .on_disabled_hover_text(LIVE);
                    if theme::named(button, &format!("{FORGET}: {place}")).clicked()
                        && !refuse_all_but_a_person(ui.ctx())
                    {
                        editor.forget_camera_password_at(&place);
                    }
                });
            }
        });
}

fn username_of(slot: &CameraSlot) -> String {
    match &slot.kind {
        CameraKind::WifiCam { username, .. } => username.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

fn small(ui: &mut egui::Ui, text: &str) {
    ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
}

/// Extracts a redacted redirect destination from `detail`, if present.
fn redirect_target(detail: &str) -> Option<String> {
    let after = detail.split_once("-> ")?.1;
    let end = after.find(')').unwrap_or(after.len());
    let target = after[..end].trim();
    (!target.is_empty()).then(|| redact_url(target))
}

fn redirect_warning(ui: &mut egui::Ui, slot: &CameraSlot, detail: &str) {
    ui.add(
        egui::Label::new(
            RichText::new(REDIRECT_REFUSED_MSG)
                .color(theme::WARNING)
                .small(),
        )
        .wrap(),
    );
    let id = egui::Id::unique("lumap-camera-redirect-show").with(&slot.id);
    let mut showing = ui.data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));
    let label = if showing { HIDE_ADDRESS } else { SHOW_ADDRESS };
    let button = ui.small_button(label);
    if theme::named(button, &format!("{label}: {}", slot.name)).clicked() {
        showing = !showing;
        ui.data_mut(|d| d.insert_temp(id, showing));
    }
    if showing {
        let addr = redirect_target(detail).unwrap_or_else(|| match &slot.kind {
            CameraKind::WifiCam { url, .. } => redact_url(url),
            _ => String::new(),
        });
        if !addr.is_empty() {
            small(ui, &addr);
        }
    }
}

fn cert_warning(ui: &mut egui::Ui, scope: u64, url: &str, name: &str) {
    let Some(CertDecision::Changed { message, .. }) = pending_cert_warning(scope, url) else {
        return;
    };
    ui.add(egui::Label::new(RichText::new(message).color(theme::WARNING).small()).wrap());
    ui.horizontal_wrapped(|ui| {
        let accept = ui.small_button(CERT_USE_ANYWAY);
        if theme::named(accept, &format!("{CERT_USE_ANYWAY}: {name}")).clicked()
            && !refuse_all_but_a_person(ui.ctx())
        {
            let _ = trust_pending_camera_cert_anyway(scope, url);
        }
        let stop = ui.small_button(CERT_STOP);
        if theme::named(stop, &format!("{CERT_STOP}: {name}")).clicked()
            && !refuse_all_but_a_person(ui.ctx())
        {
            clear_camera_cert_warning(scope, url);
        }
    });
}
