//! Action camera Wi-Fi, in Camera Setup and the Calibration Studio: the computer's Wi-Fi
//! adapters and the action cameras' networks it can see, the advice on which adapter to use,
//! and a join that happens only on an explicit click.
//!
//! Joining a network changes the computer's connection: with one adapter, joining an action
//! camera drops the network the phone remote and a Wi-Fi webcam are on. So nothing joins by
//! itself; what a join cuts off is said before it is offered (and a second adapter recommended
//! when that is the answer); and nothing joins while a show is live or a projector window is
//! open. Listing and joining run the system's own tools (`lumap_sources::live_input`) on a
//! thread of their own.

use super::super::super::Editor;
use super::camera::CamerasUiState;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraKind, CameraRole, ACTIONCAM_ADDRESS};
use lumap_sources::live_input::actioncam_wifi::{
    self as wifi, ActionCamNetwork, JoinPlan, JoinedCamera, WifiAdapter,
};
use lumap_sources::live_input::camera::actioncam::ACTIONCAM_KEEP;
use std::sync::{Arc, Mutex};

/// What a look for action cameras found: the adapters and the networks.
pub type Found = Result<(Vec<WifiAdapter>, Vec<ActionCamNetwork>), String>;

/// How the computer's Wi-Fi is reached: the system's tools, or literal text in tests.
#[derive(Clone, Copy)]
pub struct WifiTools {
    /// Lists the adapters and the action cameras' networks.
    pub find: fn() -> Found,
    /// Joins `ssid` on `adapter`.
    pub join: fn(&str, &str) -> Result<String, String>,
}

impl std::fmt::Debug for WifiTools {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WifiTools")
    }
}

impl Default for WifiTools {
    fn default() -> Self {
        Self {
            find: || Ok((wifi::list_adapters()?, wifi::list_actioncam_networks()?)),
            join: wifi::join_network,
        }
    }
}

/// An answer from a thread, once it has come.
type Pending<T> = Arc<Mutex<Option<T>>>;

/// The section's state, kept in Setup's camera card state.
#[derive(Debug, Clone, Default)]
pub struct WifiUi {
    /// The tools it uses.
    pub tools: WifiTools,
    /// The last look's answer.
    pub found: Option<Found>,
    looking: Option<Pending<Found>>,
    /// The network a join waits on a yes for, and the adapter it would use.
    pub confirm: Option<(String, String)>,
    joining: Option<Pending<Result<String, String>>>,
    /// The last join's outcome, with the network it was for and the adapter it used.
    pub joined: Option<(String, String, Result<String, String>)>,
}

impl WifiUi {
    /// Takes in what the threads have answered.
    fn take(&mut self) {
        if let Some(found) = self.looking.as_ref().and_then(|p| take(p)) {
            self.found = Some(found);
            self.looking = None;
        }
        if let Some(done) = self.joining.as_ref().and_then(|p| take(p)) {
            let (ssid, adapter) = self.confirm.take().unwrap_or_default();
            self.joined = Some((ssid, adapter, done));
            self.joining = None;
        }
    }

    /// Looks for adapters and action cameras on a thread of its own.
    pub fn look(&mut self) {
        let find = self.tools.find;
        self.looking = Some(spawn(find));
    }

    /// Joins `ssid` on `adapter` on a thread of its own.
    fn join(&mut self, ssid: &str, adapter: &str) {
        let join = self.tools.join;
        let (s, a) = (ssid.to_string(), adapter.to_string());
        self.confirm = Some((s.clone(), a.clone()));
        self.joining = Some(spawn(move || join(&a, &s)));
    }

    /// True while a look or a join is under way.
    pub fn busy(&self) -> bool {
        self.looking.is_some() || self.joining.is_some()
    }
}

fn take<T>(p: &Mutex<Option<T>>) -> Option<T> {
    p.lock().ok().and_then(|mut g| g.take())
}

fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Pending<T> {
    let slot: Pending<T> = Arc::default();
    let out = Arc::clone(&slot);
    let _ = std::thread::Builder::new()
        .name("lumap-actioncam-wifi".into())
        .spawn(move || {
            let answer = work();
            if let Ok(mut g) = out.lock() {
                *g = Some(answer);
            }
        });
    slot
}

/// Why a join cannot be offered right now, if it cannot.
pub fn join_blocked(editor: &Editor) -> Option<&'static str> {
    if editor.show_mode {
        Some("Not while the show is live: joining changes this computer's network.")
    } else if !editor.open_outputs.is_empty() {
        Some("Close the projector windows first: joining changes this computer's network.")
    } else {
        None
    }
}

/// The action camera Wi-Fi section. `place` tells Setup's copy from the Studio's in labels.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, cams: &mut CamerasUiState, place: &str) {
    let w = &mut cams.wifi;
    w.take();
    if w.busy() {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
    }
    egui::CollapsingHeader::new(format!("Action camera Wi-Fi ({place})"))
        .default_open(false)
        .show(ui, |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "A Wi-Fi action camera makes its own network. lumap lists your Wi-Fi \
                         adapters and the cameras in range, and joins one only when you click.",
                    )
                    .weak()
                    .small(),
                )
                .wrap(),
            );
            let label = format!("Look for action cameras ({place})");
            if ui
                .add_enabled(!w.busy(), egui::Button::new(label))
                .on_disabled_hover_text("Already looking")
                .clicked()
            {
                w.look();
            }
            if w.looking.is_some() {
                ui.label(RichText::new("Looking...").weak().small());
            }
            match w.found.clone() {
                None => {}
                Some(Err(why)) => {
                    ui.add(egui::Label::new(RichText::new(why).weak().small()).wrap());
                }
                Some(Ok((adapters, networks))) => {
                    // On a camera's network already, without lumap having joined it just now
                    // (joined in Windows, say): the camera is there to add all the same.
                    found(ui, editor, w, &adapters, &networks);
                    for on in wifi::joined_cameras(&adapters) {
                        let said = matches!(&w.joined, Some((s, _, Ok(_))) if *s == on.ssid);
                        if !said {
                            offer_camera(ui, editor, &on);
                        }
                    }
                }
            }
            joined(ui, editor, w);
        });
}

/// The adapters, the advice, and each network with its join.
fn found(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    adapters: &[WifiAdapter],
    networks: &[ActionCamNetwork],
) {
    for a in adapters {
        let on = a
            .ssid
            .as_deref()
            .map_or_else(|| a.state.clone(), |s| format!("on {s}"));
        ui.label(RichText::new(format!("Adapter {}: {on}", a.name)).small());
    }
    let claimed = claimed_adapters(editor);
    let plan = wifi::plan_join(adapters, &claimed);
    ui.add(egui::Label::new(RichText::new(&plan.advice).small()).wrap());
    if plan.second_adapter {
        ui.label(
            RichText::new("Recommended: a second (USB) Wi-Fi adapter for the action camera.")
                .color(crate::theme::WARNING)
                .small(),
        );
    }
    if plan.joined.is_some() {
        ui.add(
            egui::Label::new(
                RichText::new(ACTIONCAM_KEEP)
                    .color(crate::theme::WARNING)
                    .small(),
            )
            .wrap(),
        );
    }
    if networks.is_empty() {
        ui.label(
            RichText::new("No action camera network in range. Turn the camera's Wi-Fi on.")
                .weak()
                .small(),
        );
    }
    for net in networks {
        network_row(ui, editor, w, net, &plan);
    }
}

/// Adapters already given to an action camera of this show.
fn claimed_adapters(editor: &Editor) -> Vec<String> {
    editor
        .project
        .camera
        .views
        .iter()
        .filter_map(|s| match &s.kind {
            CameraKind::ActionCam { adapter, .. } => adapter.clone(),
            CameraKind::Device { .. } => None,
        })
        .collect()
}

/// One network: its signal, and its join (with the cost said first when it cuts anything off).
fn network_row(
    ui: &mut egui::Ui,
    editor: &Editor,
    w: &mut WifiUi,
    net: &ActionCamNetwork,
    plan: &JoinPlan,
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("{} ({}% signal)", net.ssid, net.signal_percent));
        if plan.joined.as_deref() == Some(net.ssid.as_str()) {
            ui.label(RichText::new("joined").weak().small());
        }
        let Some(adapter) = plan.adapter.clone() else {
            return;
        };
        let blocked = join_blocked(editor);
        let waiting = w.confirm.as_ref().is_some_and(|(s, _)| *s == net.ssid);
        if !waiting {
            let join = ui
                .add_enabled(
                    blocked.is_none() && !w.busy(),
                    egui::Button::new(format!("Join {}", net.ssid)),
                )
                .on_hover_text(format!("Joins it on adapter {adapter}"))
                .on_disabled_hover_text(blocked.unwrap_or("Busy"));
            if join.clicked() {
                if plan.cuts_off.is_some() {
                    w.confirm = Some((net.ssid.clone(), adapter));
                } else {
                    w.join(&net.ssid, &adapter);
                }
            }
            return;
        }
        if w.joining.is_some() {
            ui.label(RichText::new("Joining...").weak().small());
            return;
        }
        if let Some(cut) = &plan.cuts_off {
            ui.label(RichText::new(cut).color(crate::theme::LIVE).small());
        }
        let yes = ui
            .add_enabled(
                blocked.is_none(),
                egui::Button::new(format!("Yes, join {}", net.ssid)),
            )
            .on_disabled_hover_text(blocked.unwrap_or("Busy"));
        if yes.clicked() {
            w.join(&net.ssid, &adapter);
        }
        if ui.small_button("Keep my connection").clicked() {
            w.confirm = None;
        }
    });
}

/// The last join's outcome, and the camera to add once it worked.
fn joined(ui: &mut egui::Ui, editor: &mut Editor, w: &mut WifiUi) {
    let Some((ssid, adapter, outcome)) = w.joined.clone() else {
        return;
    };
    match outcome {
        Err(why) => {
            ui.add(egui::Label::new(RichText::new(why).color(crate::theme::LIVE).small()).wrap());
        }
        Ok(said) => {
            ui.label(RichText::new(said).small());
            let on = JoinedCamera {
                ssid,
                adapter,
                refused: None,
            };
            if offer_camera(ui, editor, &on) {
                w.joined = None;
            }
        }
    }
}

/// Offers the action camera this computer is on the network of as a camera of the show, unless
/// the show has it. It keeps the adapter it is reached by: every action camera has the same
/// address, so two of them differ in nothing else. True once it was added.
fn offer_camera(ui: &mut egui::Ui, editor: &mut Editor, on: &JoinedCamera) -> bool {
    let ssid = on.ssid.as_str();
    let known = editor
        .project
        .camera
        .views
        .iter()
        .any(|s| s.name == ssid && s.is_actioncam());
    if known {
        return false;
    }
    if let Some(why) = &on.refused {
        ui.add(egui::Label::new(RichText::new(why).color(crate::theme::LIVE).small()).wrap());
        return false;
    }
    if !ui.button(format!("Add {ssid} as a camera")).clicked() {
        return false;
    }
    super::camera_slots::add_slot(
        editor,
        ssid,
        CameraKind::ActionCam {
            address: ACTIONCAM_ADDRESS.into(),
            adapter: Some(on.adapter.clone()),
            exposure: None,
        },
        CameraRole::SecondView,
    );
    true
}
