//! "It looks wrong" troubleshooter: runs camera-free checks first, or lets you pick what you
//! see from six small drawings, compares against the live camera expectation when available,
//! and offers one plain-English sentence, one primary fix button, and "That did not help".

#[path = "looks_wrong_diag.rs"]
mod diag;
#[path = "looks_wrong_draw.rs"]
mod draw;

pub use diag::{
    compare_camera_expectation, diagnose_symptom, CameraExpectationComparison, DiagInput,
    LooksWrongFix, Symptom,
};

use super::shell::Workspace;
use super::steps::controllers::ShowTab;
use super::{Actions, DesignTab, PanelState};
use crate::editor::camera::CameraHub;
use crate::editor::moved::Watch;
use crate::editor::scan::align::Ask;
use crate::editor::scan::{DriftReport, Kind};
use crate::editor::state::{CameraFreeFix, Fix, PlacedReport};
use crate::editor::{scene_for, Editor, MonitorInfo};
use crate::theme::{LIVE, MUTED, PANEL, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, RichText, Stroke};
use lumap_core::params::ParamValue;
use lumap_sources::camera_hub::Reason;
use lumap_vision::Gray;
use std::time::Instant;

/// Persistent UI state for the "It looks wrong" window.
#[derive(Debug, Default)]
pub struct LooksWrongState {
    /// Whether the "It looks wrong" window is open.
    pub open: bool,
    /// Currently selected symptom drawing, if the user picked one.
    pub selected: Option<Symptom>,
    /// True once the user chose "Pick what you see" (or stepped past camera-free checks).
    pub force_picker: bool,
    /// Index of the current ranked diagnosis (`0` = likeliest, bumped by "That did not help").
    pub attempt: usize,
    /// Which symptom already triggered its automatic background check in this visit.
    auto_checked_for: Option<Symptom>,
    /// Cached expected 160x90 projector luma `(egui_time, projector_id, gray)` to avoid
    /// re-rendering on every frame.
    cached_expect: Option<(f64, String, Gray)>,
    /// A two-photo put-back is asked for or under way (told every frame by `put_back.rs`).
    pub putting_back: bool,
    /// The projectors whose last put-back could not tell, each with what it said: *Scan again*
    /// is offered for them (told every frame by `put_back.rs`).
    pub scan_again: Vec<(String, String)>,
}

impl LooksWrongState {
    /// Opens the helper cleanly from the start (camera-free checks first).
    pub fn open_fresh(&mut self) {
        self.open = true;
        self.selected = None;
        self.force_picker = false;
        self.attempt = 0;
        self.auto_checked_for = None;
    }
}

/// Read-only runtime context passed to [`window`] each frame.
pub struct LooksWrongCtx<'a> {
    /// Connected displays.
    pub monitors: &'a [MonitorInfo],
    /// Display hosting the editor window, if known.
    pub editor_monitor: Option<&'a str>,
    /// Frame pace / bottleneck tracker.
    pub pace: &'a crate::editor::pace::Pace,
    /// Camera hub for live camera health and device resolution.
    pub hub: &'a mut CameraHub,
    /// Latest white/black projector position reports.
    pub placed: &'a [PlacedReport],
    /// True while a white/black position check is currently running.
    pub placed_checking: bool,
    /// Latest drift reports, if any.
    pub drift: Option<&'a [DriftReport]>,
    /// Live camera movement watch.
    pub moved: &'a Watch,
}

/// The "It looks wrong" button placed beside the `wall_line` readiness strip.
pub fn trigger_button(ui: &mut egui::Ui, state: &mut PanelState) {
    let r = super::with_term_description(ui.small_button("It looks wrong"), "It looks wrong");
    if r.clicked() {
        state.looks_wrong.open_fresh();
    }
}

/// Renders the "It looks wrong" helper window while `state.looks_wrong.open` is true.
#[allow(clippy::too_many_lines)]
pub fn window(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    lctx: &mut LooksWrongCtx<'_>,
    actions: &mut Actions,
) {
    if !state.looks_wrong.open {
        return;
    }
    let free_issues =
        editor.camera_free_issues(lctx.monitors, Some(lctx.pace.fps()), lctx.pace.is_busy());
    let mut open = state.looks_wrong.open;
    let mut close_now = false;
    let mut fix_to_apply: Option<LooksWrongFix> = None;
    let mut scan_again = false;

    let vp = ctx.content_rect();
    let width = (vp.width() - 32.0).clamp(200.0, 560.0);
    let max_scroll_h = (vp.height() - 140.0).clamp(120.0, 560.0);
    egui::Window::new("It looks wrong")
        .open(&mut open)
        .default_width(width)
        .max_width(width)
        .resizable(false)
        .collapsible(false)
        .show(ctx, |ui| {
            let mut show_close = false;
            egui::ScrollArea::vertical()
                .id_salt("lumap-looks-wrong-scroll")
                .auto_shrink([false, true])
                .max_height(max_scroll_h)
                .show(ui, |ui| {
                    if state.looks_wrong.putting_back {
                        ui.label(crate::editor::put_back::PUT_BACK_BUSY);
                        return;
                    }
                    scan_again = scan_again_card(ui, &state.looks_wrong.scan_again);
                    let show_free = !free_issues.is_empty()
                        && !state.looks_wrong.force_picker
                        && state.looks_wrong.selected.is_none();
                    if show_free {
                        let idx = state.looks_wrong.attempt.min(free_issues.len() - 1);
                        let issue = &free_issues[idx];
                        let fix = LooksWrongFix::Free(issue.fix.clone());
                        let more_free = idx + 1 < free_issues.len();
                        let outcome = diagnosis_card(
                            ui,
                            None,
                            &issue.sentence,
                            &fix.label(),
                            true,
                            Some("Pick what you see"),
                        );
                        if outcome.primary_clicked {
                            fix_to_apply = Some(fix);
                        }
                        if outcome.did_not_help_clicked {
                            if more_free {
                                state.looks_wrong.attempt += 1;
                            } else {
                                state.looks_wrong.force_picker = true;
                                state.looks_wrong.attempt = 0;
                            }
                        }
                        if outcome.secondary_clicked {
                            state.looks_wrong.force_picker = true;
                            state.looks_wrong.attempt = 0;
                        }
                        return;
                    }

                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Pick what you see")
                                .family(crate::theme::strong_family())
                                .color(TEXT),
                        );
                        if !free_issues.is_empty() && ui.small_button("Show quick check").clicked()
                        {
                            state.looks_wrong.force_picker = false;
                            state.looks_wrong.selected = None;
                            state.looks_wrong.attempt = 0;
                        }
                    });
                    ui.add_space(4.0);

                    if let Some(sym) = draw::six_cards_grid(ui, state.looks_wrong.selected) {
                        state.looks_wrong.selected = Some(sym);
                        state.looks_wrong.attempt = 0;
                        maybe_start_matching_check(editor, state, lctx, sym, actions);
                    }

                    let Some(sym) = state.looks_wrong.selected else {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Click the picture that looks closest to your wall; the other drawings stay here if you want to try another.",
                            )
                            .weak()
                            .small(),
                        );
                        show_close = true;
                        return;
                    };

                    state.want_camera = true;
                    let cam_dev = resolved_camera(editor, lctx.hub);
                    let cam_health = cam_dev.as_deref().map(|d| lctx.hub.health(d));
                    let cam_cmp = live_expectation_comparison(ui, editor, state);
                    let input = DiagInput {
                        editor,
                        free_issues: &free_issues,
                        placed_reports: lctx.placed,
                        drift: lctx.drift,
                        moved: lctx.moved,
                        glare_reports: &state.glare_reports,
                        camera_device: cam_dev.as_deref(),
                        camera_health: cam_health.as_ref(),
                        cam_cmp: cam_cmp.as_ref(),
                    };
                    let candidates = diagnose_symptom(&input, sym);
                    if candidates.is_empty() {
                        return;
                    }
                    let idx = state.looks_wrong.attempt.min(candidates.len() - 1);
                    let cand = &candidates[idx];
                    let status_note = if lctx.placed_checking {
                        Some("Checking projector position through the camera...")
                    } else if cam_cmp.is_some() {
                        Some("Checked against the live camera view.")
                    } else {
                        None
                    };

                    ui.add_space(8.0);
                    let outcome = diagnosis_card(
                        ui,
                        status_note,
                        &cand.sentence,
                        &cand.fix.label(),
                        idx + 1 < candidates.len(),
                        None,
                    );
                    if outcome.primary_clicked {
                        fix_to_apply = Some(cand.fix.clone());
                    }
                    if outcome.did_not_help_clicked && idx + 1 < candidates.len() {
                        state.looks_wrong.attempt += 1;
                    }
                });
            if show_close {
                ui.add_space(4.0);
                if ui.button("Close").clicked() {
                    close_now = true;
                }
            }
        });

    if !open || close_now {
        state.looks_wrong.open = false;
    }
    if let Some(fix) = fix_to_apply {
        apply_fix(fix, editor, state, lctx, actions);
    }
    if scan_again {
        // A scan is of one projector or of every scanned one.
        let projector = match state.looks_wrong.scan_again.as_slice() {
            [(only, _)] => Some(only.clone()),
            _ => None,
        };
        actions.scan = Some((Kind::Realign, projector));
        state.looks_wrong.open = false;
    }
}

/// What the two photos could not tell, and *Scan again* (the go-live check's words). True when
/// it is pressed: nothing else starts that scan.
fn scan_again_card(ui: &mut egui::Ui, said: &[(String, String)]) -> bool {
    if said.is_empty() {
        return false;
    }
    for (_, say) in said {
        ui.add(egui::Label::new(RichText::new(say).color(TEXT)).wrap());
    }
    ui.add(
        egui::Label::new(
            RichText::new(
                "Scan again puts bright patterns on the wall: step out of the light first.",
            )
            .color(MUTED)
            .small(),
        )
        .wrap(),
    );
    let pressed = crate::theme::primary_button(ui, Fix::Rescan.label()).clicked();
    ui.separator();
    pressed
}

struct CardOutcome {
    primary_clicked: bool,
    did_not_help_clicked: bool,
    secondary_clicked: bool,
}

fn diagnosis_card(
    ui: &mut egui::Ui,
    status_note: Option<&str>,
    sentence: &str,
    primary_label: &str,
    can_advance: bool,
    secondary_label: Option<&str>,
) -> CardOutcome {
    let mut out = CardOutcome {
        primary_clicked: false,
        did_not_help_clicked: false,
        secondary_clicked: false,
    };
    egui::Frame::new()
        .fill(RAISED)
        .stroke(Stroke::new(1.0, LINE_OR_SIGNAL(true)))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if let Some(note) = status_note {
                ui.label(RichText::new(note).color(MUTED).small());
                ui.add_space(2.0);
            }
            ui.add(egui::Label::new(RichText::new(sentence).color(TEXT)).wrap());
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if crate::theme::primary_button(ui, primary_label).clicked() {
                    out.primary_clicked = true;
                }
                let next_btn = ui
                    .add_enabled(can_advance, egui::Button::new("That did not help"))
                    .on_hover_text("Try the next most likely explanation")
                    .on_disabled_hover_text(
                        "No more causes for this picture; pick another drawing above.",
                    );
                if next_btn.clicked() {
                    out.did_not_help_clicked = true;
                }
                if let Some(sec) = secondary_label {
                    if ui
                        .button(sec)
                        .on_hover_text("Choose from the six visual symptom drawings instead")
                        .clicked()
                    {
                        out.secondary_clicked = true;
                    }
                }
            });
        });
    let _ = (PANEL, LIVE);
    out
}

#[allow(non_snake_case)]
fn LINE_OR_SIGNAL(active: bool) -> egui::Color32 {
    if active {
        SIGNAL.gamma_multiply(0.55)
    } else {
        crate::theme::LINE
    }
}

fn resolved_camera(editor: &Editor, hub: &mut CameraHub) -> Option<String> {
    let chosen = editor.project.camera.main_camera();
    hub.resolve(&chosen)
        .or_else(|| hub.devices().first().map(|d| d.name.clone()))
}

fn maybe_start_matching_check(
    editor: &Editor,
    state: &mut PanelState,
    lctx: &mut LooksWrongCtx<'_>,
    symptom: Symptom,
    actions: &mut Actions,
) {
    if state.looks_wrong.auto_checked_for == Some(symptom) {
        return;
    }
    state.looks_wrong.auto_checked_for = Some(symptom);
    let ready_scans = editor.scans.ready();
    let Some(first_proj) = ready_scans.first().map(|s| s.projector.clone()) else {
        return;
    };
    let cam_ok = resolved_camera(editor, lctx.hub)
        .is_some_and(|d| lctx.hub.health(&d).reason == Reason::Good);
    if !cam_ok {
        return;
    }
    match symptom {
        Symptom::NothingThere | Symptom::SlidOff => {
            if lctx.placed.is_empty() && !lctx.placed_checking && lctx.moved.moved.is_none() {
                actions.check_placed = true;
            }
        }
        Symptom::BrightSpot => {
            if state.glare_reports.is_empty() {
                actions.glare_check = Some(first_proj);
            }
        }
        Symptom::TooDark | Symptom::Blurred | Symptom::Frozen => {}
    }
}

fn live_expectation_comparison(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
) -> Option<CameraExpectationComparison> {
    let frame = state.camera_frame.clone()?;
    let scan = editor.scans.ready().into_iter().next()?;
    let now_t = ui.input(|i| i.time);
    let refresh = state
        .looks_wrong
        .cached_expect
        .as_ref()
        .is_none_or(|(t, p, _)| *p != scan.projector || (now_t - *t).abs() >= 0.5);
    if refresh {
        let expected = scene_for(editor, &scan.projector)
            .map(|scene| crate::editor::room::expectation(&scene, &[], (160, 90)).steady);
        if let Some(gray) = expected {
            state.looks_wrong.cached_expect = Some((now_t, scan.projector.clone(), gray));
        } else {
            state.looks_wrong.cached_expect = None;
        }
    }
    let exp_ref = state
        .looks_wrong
        .cached_expect
        .as_ref()
        .filter(|(_, p, _)| *p == scan.projector)
        .map(|(_, _, g)| g);
    compare_camera_expectation(&frame, &scan, exp_ref)
}

#[allow(clippy::too_many_lines)]
fn apply_fix(
    fix: LooksWrongFix,
    editor: &mut Editor,
    state: &mut PanelState,
    lctx: &mut LooksWrongCtx<'_>,
    actions: &mut Actions,
) {
    match fix {
        LooksWrongFix::Free(free) => apply_free_fix(free, editor, state, lctx, actions),
        LooksWrongFix::TurnUpMaster => {
            editor.set_param("/show/master", ParamValue::Number(1.0));
            editor.commit();
        }
        LooksWrongFix::TurnOffWindDown => super::shell_chrome::turn_off_wind_down(editor),
        LooksWrongFix::IdentifyProjectors => editor.identify(Instant::now()),
        LooksWrongFix::CheckPosition => actions.check_placed = true,
        LooksWrongFix::CheckDrift => {
            actions.scan = Some((Kind::Drift, None));
            state.looks_wrong.open = false;
        }
        LooksWrongFix::FollowCamera((dx, dy)) => actions.follow_camera = Some((dx, dy)),
        LooksWrongFix::Realign => {
            // The window stays: what the photos said comes in it.
            actions.realign = true;
        }
        LooksWrongFix::CheckAlignment => {
            actions.align = Some(Ask::Start {
                surfaces: Vec::new(),
                auto: false,
            });
            state.looks_wrong.open = false;
        }
        LooksWrongFix::Rescan => {
            actions.scan = Some((Kind::Full, None));
            state.looks_wrong.open = false;
        }
        LooksWrongFix::ScanCareful => {
            actions.scan_careful = true;
            actions.scan = Some((Kind::Full, None));
            state.looks_wrong.open = false;
        }
        LooksWrongFix::CheckGlare(proj) => actions.glare_check = Some(proj),
        LooksWrongFix::DimSurface(sid) => actions.glare_dim = Some(sid),
        LooksWrongFix::MaskGlare((proj, sid, norm)) => {
            actions.glare_mask = Some((proj, sid, norm));
        }
        LooksWrongFix::SharpenUnsure => {
            actions.closer_unsure = true;
            state.looks_wrong.open = false;
        }
        LooksWrongFix::RetryCamera(dev) => {
            let target = if dev.is_empty() {
                resolved_camera(editor, lctx.hub).unwrap_or_default()
            } else {
                dev
            };
            if !target.is_empty() {
                super::steps::camera_light::again(lctx.hub, &target);
            }
            lctx.hub.refresh();
        }
        LooksWrongFix::OpenRig => {
            state.workspace = Workspace::Rig;
            state.looks_wrong.open = false;
        }
        LooksWrongFix::OpenDesign => {
            state.workspace = Workspace::Design;
            state.design_tab = DesignTab::Surfaces;
            state.looks_wrong.open = false;
        }
        LooksWrongFix::OpenAmbient => {
            state.workspace = Workspace::Ambient;
            state.looks_wrong.open = false;
        }
        LooksWrongFix::OpenPerform => {
            state.workspace = Workspace::Perform;
            state.looks_wrong.open = false;
        }
        LooksWrongFix::OpenSettings => {
            state.settings_open = true;
            state.looks_wrong.open = false;
        }
    }
}

fn apply_free_fix(
    fix: CameraFreeFix,
    editor: &mut Editor,
    state: &mut PanelState,
    lctx: &LooksWrongCtx<'_>,
    actions: &mut Actions,
) {
    match fix {
        CameraFreeFix::Readiness(Fix::BlackoutOff) => {
            editor.set_param("/show/blackout", ParamValue::Bool(false));
            editor.commit();
        }
        CameraFreeFix::Readiness(Fix::MasterFull) => {
            editor.set_param("/show/master", ParamValue::Number(1.0));
            editor.commit();
        }
        CameraFreeFix::Readiness(Fix::Place) => {
            editor.place_on_free_displays_excluding(lctx.monitors, lctx.editor_monitor);
        }
        CameraFreeFix::Readiness(Fix::Setup) => {
            state.workspace = Workspace::Rig;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Map) | CameraFreeFix::LightenContent => {
            state.workspace = Workspace::Design;
            state.design_tab = DesignTab::Surfaces;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Content) => {
            state.workspace = Workspace::Design;
            state.design_tab = DesignTab::Library;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Music) => {
            state.workspace = Workspace::Perform;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Ambient) => {
            state.workspace = Workspace::Ambient;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Settings) => {
            state.settings_open = true;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::AnswerNow) => {
            editor.ask_here_now();
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Save) => actions.save = true,
        CameraFreeFix::Readiness(Fix::StoreCue) => {
            editor.store_cue("", state.cue_fade);
        }
        CameraFreeFix::Readiness(Fix::CheckDrift) => {
            actions.scan = Some((Kind::Drift, None));
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::Realign) => {
            actions.realign = true;
        }
        CameraFreeFix::Readiness(Fix::Rescan) => {
            actions.scan = Some((Kind::Full, None));
            state.looks_wrong.open = false;
        }
        CameraFreeFix::Readiness(Fix::CutBars) => {
            editor.cut_bars_again();
        }
        CameraFreeFix::Readiness(Fix::CheckPosition) => actions.check_placed = true,
        CameraFreeFix::Readiness(Fix::Control) => {
            state.show_tab = ShowTab::Control;
            state.workspace = Workspace::Perform;
            state.looks_wrong.open = false;
        }
        CameraFreeFix::OpenProjectors => actions.open_placed_outputs = true,
        CameraFreeFix::ResumeWall => editor.set_wall_held(false),
        CameraFreeFix::TakeOffPatterns => {
            editor.fix_wall(crate::editor::state::wall_says::WallFix::TakeOffPatterns);
        }
        CameraFreeFix::TakeOffTool => {
            editor.exit_tool_stage();
        }
        CameraFreeFix::RelinkSource(sid) => {
            actions.relink_source = Some(sid);
            state.looks_wrong.open = false;
        }
        CameraFreeFix::OpenPracticeWall => {
            actions.open_wall_sim = Some(true);
            state.looks_wrong.open = false;
        }
    }
}
