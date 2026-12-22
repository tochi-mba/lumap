//! Place by light: aiming a new extra camera at what the main camera cannot see
//! (`multicam-place-by-light`). The projector really lights every pixel the main camera's scan
//! did not reach in the signal colour; the new camera's live picture shows how much of that it
//! sees; and "Done placing" runs a quick check (the coarse stripes, read by every camera) whose
//! real result says what the new camera adds.

use super::super::super::camera::CameraHub;
use super::super::super::scan::placement;
use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::missing::{self, Step, Want};
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraRole, CameraSlot};
use lumap_sources::camera_hub::NightVision;
use lumap_vision::merge::PlacementReport;
use std::sync::Arc;
use std::time::Instant;

/// Live wizard state for positioning a newly added secondary camera.
#[derive(Debug, Clone, Default)]
pub struct PlaceByLightState {
    /// Whether the projectors are actively lighting Main's blind spots in signal colour.
    pub active: bool,
    /// Slot id of the camera currently being positioned.
    pub target_slot: Option<String>,
    /// Last coarse evaluation result after clicking `"Done placing"`.
    pub last_report: Option<PlacementReport>,
    /// Fraction of the new camera's live picture that shows the signal light (`0..=1`).
    pub lit_confirmation: f32,
    /// The projector lighting the blind spots, and whether its window was opened for it.
    pub projecting: Option<(String, bool)>,
    /// When the quick check was asked for, and for which projector: its result is judged when
    /// it lands.
    pub check: Option<(Instant, String)>,
    /// Why the patches could not be lit, when they could not.
    pub problem: Option<String>,
}

/// Puts the projector back: the signal patches off, and its window closed if it was opened for
/// them.
fn stop(editor: &mut Editor, st: &mut PlaceByLightState) {
    st.active = false;
    if let Some((id, opened)) = st.projecting.take() {
        if editor.scan_pattern.as_ref().is_some_and(|(p, _)| *p == id) {
            editor.scan_pattern = None;
        }
        if opened {
            editor.open_outputs.retain(|o| *o != id);
        }
    }
}

/// Why nothing can be lit while no projector has a scan.
const NEEDS_SCAN: &str = "Scan with the main camera first so lumap knows which areas are dark.";

/// The camera that is placed by light: the first that looks from a second place.
fn placed_camera(editor: &Editor) -> Option<CameraSlot> {
    let mut views = editor.project.camera.views.iter();
    let second =
        |s: &&CameraSlot| matches!(s.role, CameraRole::SecondView | CameraRole::AudienceView);
    views.find(second).cloned()
}

/// Turns Place by light on, as its button does.
pub fn begin(editor: &mut Editor, st: &mut PlaceByLightState) {
    if let Some(slot) = placed_camera(editor) {
        st.target_slot = Some(slot.id);
        st.active = true;
        start(editor, st);
    }
}

/// Lights the main camera's blind spots on the first scanned projector.
fn start(editor: &mut Editor, st: &mut PlaceByLightState) {
    st.problem = None;
    if editor.show_mode {
        st.problem = Some("Not while the show is live.".into());
        st.active = false;
        return;
    }
    editor.exit_tool_stage();
    if editor.scan_pattern.is_some() {
        st.problem = Some("The projector is busy with a scan: wait for it to finish.".into());
        st.active = false;
        return;
    }
    let Some(scan) = editor.scans.ready().into_iter().next() else {
        st.problem = Some(NEEDS_SCAN.into());
        st.active = false;
        return;
    };
    let id = scan.projector.clone();
    let frame = placement::signal_frame(&scan.corr);
    let opened = !editor.open_outputs.contains(&id);
    if opened {
        editor.open_outputs.push(id.clone());
    }
    editor.scan_pattern = Some((id.clone(), Arc::new(frame)));
    st.projecting = Some((id, opened));
}

/// The `"Place by light"` row in Setup's Camera card, shown when a `SecondView` or
/// `AudienceView` camera is configured.
pub fn row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let Some(slot) = placed_camera(editor) else {
        if state.place_by_light.projecting.is_some() {
            stop(editor, &mut state.place_by_light);
        }
        return;
    };
    judge_check(editor, &mut state.place_by_light, &slot);
    let st = &mut state.place_by_light;
    if editor.show_mode && st.projecting.is_some() {
        stop(editor, st);
    }
    ui.horizontal_wrapped(|ui| {
        let was = st.active;
        if ui
            .toggle_value(&mut st.active, "Place by light")
            .on_hover_text(
                "Lights every projector pixel the main camera cannot see in the signal colour, \
                 to aim another camera at them.",
            )
            .clicked()
        {
            st.target_slot = Some(slot.id.clone());
            if st.active && !was {
                start(editor, st);
            } else if !st.active {
                stop(editor, st);
            }
        }
        if let Some(report) = &st.last_report {
            ui.label(RichText::new(&report.summary).weak().small());
        } else if st.check.is_some() {
            ui.label(
                RichText::new("Checking the new camera's view...")
                    .weak()
                    .small(),
            );
        }
    });
    if let Some(why) = &st.problem {
        ui.label(RichText::new(why).weak().small());
        if why == NEEDS_SCAN && editor.scans.ready().is_empty() {
            let step = Step::for_scan(editor, None);
            let wants = vec![Want::PlaceByLight];
            missing::row_button(ui, editor, step, "place the camera by light", wants);
        }
    }
    if !st.active {
        return;
    }
    ui.group(|ui| watch(ui, editor, hub, state, actions, &slot));
}

/// What to say of the share of its picture in which camera `name` sees the patches, which are
/// known by their colour.
fn watch_words(name: &str, seen: Option<f32>, sight: NightVision) -> String {
    match seen {
        Some(share) if share > 0.002 => format!(
            "{name} sees the lit patches over {:.0}% of its picture.",
            share * 100.0
        ),
        Some(_) if sight != NightVision::No => format!(
            "{name}'s picture is black and white just now, so lumap cannot tell the lit patches \
             in it. Aim by eye and press Done placing: the check needs no colour."
        ),
        Some(_) => format!("{name} does not see the lit patches yet."),
        None => format!("Waiting for {name}'s picture..."),
    }
}

/// While the patches are lit: what the new camera sees of them, and Done / Cancel.
fn watch(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
    slot: &CameraSlot,
) {
    ui.strong(format!("Point {} at the lit patches", slot.name));
    let key = slot.hub_key();
    let latest = hub.ensure(&key, Instant::now()).and_then(|s| s.latest());
    let seen = latest.as_ref().map(|f| placement::signal_share(f));
    let st = &mut state.place_by_light;
    st.lit_confirmation = seen.unwrap_or(0.0);
    let text = watch_words(&slot.name, seen, hub.night_vision(&key));
    let label_resp = ui.label(RichText::new(&text).small());
    let ann = text.clone();
    label_resp
        .ctx
        .accesskit_node_builder(label_resp.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_label(ann);
        });
    if let Some(frame) = latest.filter(|f| f.width > 0 && f.height > 0) {
        let tex_id = egui::Id::unique(("lumap-place-by-light-tex", &slot.id));
        let image =
            crate::editor::thumbs::downscale_rgba(&frame.rgba, frame.width, frame.height, 320);
        let cached = ui.ctx().data(|d| d.get_temp::<egui::TextureHandle>(tex_id));
        let tex = if let Some(mut tex) = cached {
            tex.set(image, egui::TextureOptions::LINEAR);
            tex
        } else {
            let tex = ui.ctx().load_texture(
                "place-by-light-preview",
                image,
                egui::TextureOptions::LINEAR,
            );
            ui.ctx().data_mut(|d| d.insert_temp(tex_id, tex.clone()));
            tex
        };
        let sz = tex.size_vec2();
        let w = ui.available_width().min(240.0);
        let h = w * sz.y / sz.x.max(1.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::hover());
        let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        ui.painter().image(tex.id(), rect, uv, egui::Color32::WHITE);
        let border = if st.lit_confirmation > 0.002 {
            crate::theme::SIGNAL
        } else {
            crate::theme::LINE
        };
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(2.0, border),
            egui::StrokeKind::Inside,
        );
    }
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(200));
    ui.horizontal(|ui| {
        if ui
            .button("Done placing")
            .on_hover_text("Turns the patches off and runs a quick check with every camera")
            .clicked()
        {
            let projector = st.projecting.as_ref().map(|(p, _)| p.clone());
            stop(editor, st);
            if let Some(p) = projector {
                st.last_report = None;
                st.check = Some((Instant::now(), p));
                actions.scan = Some((Kind::Drift, None));
            }
        }
        if ui.small_button("Cancel placing").clicked() {
            stop(editor, st);
        }
    });
}

/// Judges the quick check once it has landed.
fn judge_check(editor: &Editor, st: &mut PlaceByLightState, slot: &CameraSlot) {
    let Some((asked, projector)) = st.check.clone() else {
        return;
    };
    let Some(main) = editor.scans.get(&projector) else {
        return;
    };
    let check = editor.scans.coarse(&projector);
    if let Some(report) = placement::judge(&main.corr, check.as_ref(), &slot.id, &slot.name, asked)
    {
        st.last_report = Some(report);
        st.check = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_camera_without_colour_is_not_said_to_miss_the_patches() {
        let says = |share, sight| watch_words("Side", Some(share), sight);
        let misses = "Side does not see the lit patches yet.";
        assert_eq!(says(0.0, NightVision::No), misses);
        for sight in [NightVision::NotSure, NightVision::Yes] {
            let words = says(0.0, sight);
            assert!(words.contains("black and white"), "{words}");
            // Patches it does see are no less seen.
            assert!(says(0.5, sight).contains("over 50%"));
        }
    }
}
