//! Guided phone-as-webcam setup on Rig's Camera card: visible even with zero webcams,
//! honest Android / iPhone guidance per platform, and live arrival watching.

use super::super::super::super::camera::CameraHub;
use super::super::super::super::Editor;
use super::super::super::dialogs::help_topics::{self, CardHelp};
use eframe::egui::{self, RichText};
use lumap_sources::live_input::os::{host_platform, HostPlatform};
use std::time::{Duration, Instant};

const WATCH_INTERVAL: Duration = Duration::from_secs(3);

/// Which phone kind the user picked in the **Use my phone** guide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneKind {
    /// Android phone (Windows 11 Phone Link or Android 14+ USB Webcam).
    Android,
    /// iPhone (Continuity Camera on macOS; third-party webcam app on Windows/Linux).
    IPhone,
}

/// Inline UI state for **Use my phone** on Setup's Camera card.
#[derive(Debug, Default, Clone)]
pub struct PhoneGuideState {
    /// Selected phone kind (`None` until the user picks Android or iPhone).
    pub kind: Option<PhoneKind>,
    /// Camera device names already present before the user started waiting for a phone.
    pub before: Vec<String>,
    /// Last automatic camera-list refresh timestamp while waiting.
    pub last_refresh: Option<Instant>,
}

/// Renders the collapsible **Use my phone** guide, always available even when no webcam is
/// connected yet.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PhoneGuideState,
    names: &[String],
) {
    let section = ui.collapsing("Use my phone", |ui| {
        ui.label(
            RichText::new("Turn a phone into a camera that sees the wall:")
                .weak()
                .small(),
        );
        ui.horizontal_wrapped(|ui| {
            for (kind, label) in [
                (PhoneKind::Android, "Android"),
                (PhoneKind::IPhone, "iPhone"),
            ] {
                if crate::theme::choice(ui, state.kind == Some(kind), label).clicked() {
                    state.kind = Some(kind);
                    state.before = names.to_vec();
                    state.last_refresh = None;
                }
            }
            help_topics::card_help_button(
                ui,
                "Phone camera help",
                CardHelp::PhoneCamera,
                editor.show_mode,
                !editor.open_outputs.is_empty(),
            );
        });
        let Some(kind) = state.kind else {
            return;
        };
        render_steps(ui, kind, host_platform());
        watch_arrival(ui, editor, hub, state, names);
    });
    crate::editor::panels::with_term_description(section.header_response, "Use my phone");
}

fn render_steps(ui: &mut egui::Ui, kind: PhoneKind, platform: HostPlatform) {
    ui.add_space(4.0);
    match kind {
        PhoneKind::Android => {
            if platform == HostPlatform::Windows {
                ui.label(
                    "On Windows 11, open Settings > Bluetooth & devices > Mobile devices > \
                     Manage devices. Link the phone and turn on Use as connected camera. No \
                     extra app to buy.",
                );
            }
            ui.label(
                "For the steadiest picture and least delay, connect a USB data cable. On \
                 supported Android 14 or newer phones, tap the USB notification and choose \
                 Webcam.",
            );
        }
        PhoneKind::IPhone => {
            if platform == HostPlatform::MacOs {
                ui.label(
                    "With Continuity Camera enabled, lock the iPhone and put it near your Mac \
                     with the rear camera facing the wall.",
                );
            } else {
                ui.label(
                    "Windows has no built-in way to use an iPhone as a webcam, so you need a \
                     webcam app on the phone and its companion on this computer (lumap does not \
                     pick one as best; their free versions differ). Open both, connect the \
                     phone, and allow camera access.",
                );
            }
        }
    }
}

fn watch_arrival(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PhoneGuideState,
    names: &[String],
) {
    ui.add_space(4.0);
    if let Some(found) = names.iter().find(|n| !state.before.contains(n)) {
        ui.label(
            RichText::new(format!(
                "Found a new camera: {found}. Choose it in Camera below."
            ))
            .color(crate::theme::SIGNAL),
        );
        if ui.small_button("Use this phone camera").clicked() {
            let chosen = found.clone();
            state.before.push(chosen.clone());
            editor.edit(move |p| p.camera.choose_main_camera(chosen));
            editor.commit();
        }
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(
                "Waiting for a camera. If your phone is already listed, choose it below.",
            )
            .weak()
            .small(),
        );
        if ui
            .small_button("Check for phone camera")
            .on_hover_text("Look for newly connected phone webcams now")
            .clicked()
            && !hub.looking()
        {
            hub.refresh();
            state.last_refresh = Some(Instant::now());
        }
    });
    if !hub.looking()
        && state
            .last_refresh
            .is_none_or(|t| t.elapsed() >= WATCH_INTERVAL)
    {
        hub.refresh();
        state.last_refresh = Some(Instant::now());
    }
    ui.ctx().request_repaint_after(WATCH_INTERVAL);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::editor::camera::fakes::{eventually, listed};
    use crate::editor::camera::CameraHub;
    use crate::editor::panels::shell::Workspace;
    use crate::editor::ui_tests::{app, click};
    use crate::editor::Editor;
    use eframe::egui;
    use egui_kittest::kittest::{NodeT, Queryable};
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::camera::{
        CameraBackend, CameraInfo, CameraStream, CaptureSettings, FakeCamera,
    };
    use lumap_sources::SourceError;
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    struct DynamicFakeRig {
        scope: u64,
        cameras: Mutex<Vec<Arc<FakeCamera>>>,
    }

    impl DynamicFakeRig {
        fn new(initial: Vec<Arc<FakeCamera>>) -> Self {
            static NEXT_SCOPE: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(7000);
            Self {
                scope: NEXT_SCOPE.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
                cameras: Mutex::new(initial),
            }
        }

        fn push(&self, cam: Arc<FakeCamera>) {
            self.cameras
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(cam);
        }
    }

    impl CameraBackend for DynamicFakeRig {
        fn scope(&self) -> u64 {
            self.scope
        }

        fn list(&self) -> Vec<CameraInfo> {
            self.cameras
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .flat_map(|c| c.list())
                .collect()
        }

        fn open(
            &self,
            device: &str,
            settings: &CaptureSettings,
        ) -> Result<Arc<dyn CameraStream>, SourceError> {
            let cams = self
                .cameras
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone();
            if device.is_empty() {
                if let Some(first) = cams.first() {
                    return first.open("", settings);
                }
            }
            for cam in cams {
                if cam.list().iter().any(|info| info.name == device) {
                    return cam.open(device, settings);
                }
            }
            Err(SourceError::Unavailable(device.to_string(), "camera"))
        }
    }

    #[test]
    fn use_my_phone_is_visible_with_zero_webcams_and_guides_android_and_iphone() {
        let rig = Arc::new(DynamicFakeRig::new(vec![]));
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(
                |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
        h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
        h.run_steps(3);
        h.state_mut().panels.workspace = Workspace::Rig;
        h.run_steps(3);

        assert!(h.query_by_label_contains("No camera found.").is_some());
        assert!(h.query_by_label("Use my phone").is_some());

        h.get_by_label("Use my phone").click();
        h.run_steps(2);
        assert!(h.query_by_label("Android").is_some());
        assert!(h.query_by_label("iPhone").is_some());
        assert!(h.query_by_label("Phone camera help").is_some());

        h.get_by_label("Android").click();
        h.run_steps(2);
        assert!(h.query_by_label_contains("Webcam").is_some());
        assert!(h.query_by_label("Check for phone camera").is_some());

        h.get_by_label("iPhone").click();
        h.run_steps(2);
        assert!(
            h.query_by_label_contains("Continuity Camera").is_some()
                || h.query_by_label_contains("their free versions differ")
                    .is_some()
        );
    }

    #[test]
    fn phone_watcher_detects_newly_arrived_camera_and_selects_it() {
        let laptop = Arc::new(FakeCamera::solid(
            "Laptop webcam (phone ui test)",
            64,
            36,
            [20, 20, 20, 255],
        ));
        let rig = Arc::new(DynamicFakeRig::new(vec![laptop]));
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::Vec2::new(1400.0, 900.0))
            .build_ui_state(
                |ui, app: &mut crate::editor::LumapApp| app.frame(ui),
                app(Editor::new(demo_project(), None)),
            );
        crate::theme::apply(&h.ctx);
        h.state_mut().editor.cameras = Arc::clone(&rig) as Arc<_>;
        h.state_mut().camera = listed(CameraHub::new(Arc::clone(&rig) as Arc<_>));
        h.run_steps(3);
        h.state_mut().panels.workspace = Workspace::Rig;
        h.run_steps(3);

        // The camera's card stands under the projectors: each control is scrolled to first.
        click(&mut h, "Use my phone");
        click(&mut h, "Android");
        assert!(h.query_by_label_contains("Waiting for a camera.").is_some());

        // The guide also looks by itself, and a phone it finds takes the button's place. Its
        // first look is over before the phone comes and its next is an hour away, so the look
        // that finds the phone is the button's.
        assert!(eventually(|| {
            h.run_steps(1);
            !h.state().camera.looking()
        }));
        h.state_mut().panels.cameras_ui.phone_guide.last_refresh =
            Some(Instant::now() + Duration::from_hours(1));

        // Phone arrives as a new OS camera device.
        let phone_name = "Phone Link Virtual Camera (phone ui test)";
        rig.push(Arc::new(FakeCamera::solid(
            phone_name,
            64,
            36,
            [180, 180, 180, 255],
        )));
        click(&mut h, "Check for phone camera");
        assert!(eventually(|| {
            h.run_steps(1);
            h.query_by_label_contains("Found a new camera: Phone Link Virtual Camera")
                .is_some()
        }));

        let use_it = "Use this phone camera";
        assert!(!h.get_by_label(use_it).accesskit_node().is_disabled());
        click(&mut h, use_it);
        assert_eq!(h.state().editor.project.camera.main_camera(), phone_name);
    }
}
