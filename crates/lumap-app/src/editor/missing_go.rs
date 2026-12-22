//! The app's half of the missing step (`panels/missing.rs`): it begins the scan or adds the
//! projector somebody asked for, notices when that is done, and, on a press, puts them back
//! where they were and does what they wanted. Nothing here runs without a press.

use super::canvas::{CanvasView, Tool};
use super::panels::missing::{self, Press, Step, Waiting, Want};
use super::panels::scan::{place_by_light, StudioTab};
use super::panels::steps::map_views::{apply_choice, SeenFrom};
use super::panels::steps::surface_shape::Fit;
use super::panels::steps::{content, map, pet_ledge, roomview};
use super::panels::{Actions, DesignTab};
use super::scan::{align, Kind};
use super::{canvas_menu, levels, AlignOp, LumapApp};
use eframe::egui;
use lumap_core::companion::CompanionCommand;

impl LumapApp {
    /// Takes the press the panels left, if any, and gives back the frame's `actions` with what
    /// it asks for filled in.
    pub(super) fn missing_step(&mut self, mut actions: Actions, ctx: &egui::Context) -> Actions {
        self.watch_missing_step(ctx);
        let Some(press) = missing::take(ctx) else {
            return actions;
        };
        if self.editor.show_mode {
            return actions;
        }
        match press {
            Press::Do { step, wants } => self.do_missing_step(&step, wants, &mut actions),
            Press::Go(i) => self.go_back_and_do(i, &mut actions),
            Press::NotNow => self.panels.missing = None,
        }
        // What the press changed is drawn at once, not at the next move of the pointer.
        ctx.request_repaint();
        actions
    }

    /// Notices that the step is done, and forgets it when nobody can want it any more: the scan
    /// was called off, what it was for is gone, or a show began.
    fn watch_missing_step(&mut self, ctx: &egui::Context) {
        let Some(mut waiting) = self.panels.missing.take() else {
            return;
        };
        let done = waiting.done(&self.editor);
        if self.editor.show_mode
            || !waiting.still_holds(&self.editor)
            || !(done || self.scan_under_way())
        {
            return;
        }
        let ready = done && !self.optical_scan_active();
        if ready != waiting.ready {
            waiting.ready = ready;
            ctx.request_repaint();
        }
        self.panels.missing = Some(waiting);
    }

    /// Whether a scan runs, is about to, or still has its sheet open.
    fn scan_under_way(&self) -> bool {
        self.panels.scan_sheet
            || self.scan.is_some()
            || self.live.sight.waits()
            || self.panels.sees.ask.is_some()
    }

    fn do_missing_step(&mut self, step: &Step, wants: Vec<Want>, actions: &mut Actions) {
        let waiting = Waiting::new(
            step.clone(),
            wants,
            &self.editor,
            &self.canvas,
            &self.panels,
        );
        match step {
            Step::AddSurface => self.surface_for_whoever_asked(),
            Step::Unlock(id) => self.editor.set_locked(id, false),
            Step::CopySurface(id) => {
                self.canvas.menu.clipboard = self.editor.project.surface(id).cloned();
                self.canvas.menu.copied_with.clear();
            }
            Step::SelectSurface(id) => self.editor.select_surface(id, false),
            Step::AddProjector => {
                let was = self.editor.selection.clone();
                self.editor.add_output();
                // Whoever asked is in the middle of something else: Rig shows the new one.
                self.editor.selection = was;
                self.editor.status =
                    "Added a projector. Pick its display in Rig when you want it on the wall."
                        .into();
            }
            Step::Scan(_) | Step::ScanAgain(_) | Step::ScanRoom => {
                let running = self.scan.as_ref().is_some_and(|s| !s.finished());
                if running {
                    self.panels.scan_sheet = true;
                    self.editor.status = "A scan is running: this waits until it is done.".into();
                } else if self.camera_device().is_none() {
                    // The studio says what is missing and scans once it is there.
                    actions.open_calibration_studio = Some(StudioTab::QuickScan);
                } else {
                    let projector = step.projector().map(str::to_string);
                    actions.scan = Some((Kind::Full, projector));
                }
            }
        }
        // A step with nothing to come after it leaves an earlier offer where it is.
        if waiting.offers() {
            self.panels.missing = Some(waiting);
        }
    }

    /// Adds a surface on the projector the canvas shows, or the first one, and leaves the
    /// person in the middle of what they are doing.
    fn surface_for_whoever_asked(&mut self) {
        let editor = &mut self.editor;
        let shown = self.canvas.output.clone();
        let Some(output) = shown
            .filter(|id| editor.project.output(id).is_some())
            .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
        else {
            return;
        };
        let was = (editor.selection.clone(), editor.extra_selected.clone());
        match editor.add_surface_named(&output, None, None, false) {
            Ok(id) => {
                (editor.selection, editor.extra_selected) = was;
                editor.status = format!("Added {id}. Fit its corners to the wall in Design.");
            }
            Err(why) => editor.problem(why),
        }
    }

    fn go_back_and_do(&mut self, i: usize, actions: &mut Actions) {
        let Some(waiting) = self.panels.missing.take_if(|w| w.ready) else {
            return;
        };
        let Some(want) = waiting.want(i).cloned() else {
            return;
        };
        self.close_scan();
        waiting.go_back(&mut self.editor, &mut self.canvas, &mut self.panels);
        let scanned = self.editor.scans.ready().into_iter().next();
        let scanned = scanned.map(|scan| scan.projector.clone());
        if let Some(want) = ask_the_app(want, scanned, actions) {
            self.do_wanted(want);
        }
    }

    /// Does what needs no more than the editor and the canvas.
    fn do_wanted(&mut self, want: Want) {
        let editor = &mut self.editor;
        let canvas = &mut self.canvas;
        match want {
            Want::SnapPoint { surface, point } => {
                let width = canvas.last_rect.map_or(1000.0, |r| r.width());
                canvas_menu::snap_point(editor, &surface, point, width);
            }
            Want::PickHere { output, at } => {
                if let Some(scan) = editor.scans.get(&output) {
                    canvas_menu::pick_here(editor, canvas, &scan, at);
                }
            }
            Want::SeeRoom => apply_choice(canvas, SeenFrom::MainCamera),
            Want::AddSurface => {
                if let Some(out) = editor.project.outputs.last().map(|o| o.id.clone()) {
                    canvas.output = Some(out.clone());
                    editor.add_surface(&out);
                }
            }
            Want::StraightScreen { output, clear } => {
                map::straight_screen(editor, &output, clear);
            }
            Want::FindSurfaces => {
                canvas.show_projector();
                canvas.show_found = true;
            }
            Want::PickTool => {
                canvas.show_projector();
                canvas.tool = Tool::Pick;
                canvas.picked = None;
            }
            Want::PinPoint => {
                canvas.show_projector();
                canvas.tool = Tool::Pin;
            }
            Want::EvenOut => {
                if let Err(e) = levels::balance(editor) {
                    editor.problem(e);
                }
            }
            Want::FocusMap => {
                canvas.focus.map = true;
                if canvas.view == CanvasView::Stage {
                    canvas.show_projector();
                }
            }
            Want::MeasureWhite(id) => {
                if let Err(e) = editor.measure_output_color_gain(&id) {
                    editor.problem(e);
                }
            }
            Want::LayOverRoom(pick) => roomview::lay(editor, &pick),
            Want::SnapLedge(source) => pet_ledge::walk_longest(editor, &source),
            Want::Fit(surfaces, fit) => {
                // One surface says what became of each of its sides.
                let done = match surfaces.as_slice() {
                    [one] if fit == Fit::SnapToEdges => {
                        editor.snap_surface_to_edges(one, None).map(|_| ())
                    }
                    _ => editor.fit_surfaces(&surfaces, fit).map(|_| ()),
                };
                if let Err(e) = done {
                    editor.problem(e);
                }
            }
            Want::CompanionSpot => self.companion_to_clearest_spot(),
            Want::PlaceByLight => place_by_light::begin(editor, &mut self.panels.place_by_light),
            Want::Tile(tile) => {
                self.panels.design_tab = DesignTab::Library;
                content::press_tile(editor, canvas, &mut self.panels.library, tile);
            }
            Want::Bend { surface, .. } => canvas_menu::bend(editor, &surface),
            Want::MatchAspect(id) => {
                editor.align(&id, AlignOp::MatchSourceAspect);
            }
            Want::Paste { output, at } => {
                if let Some(clip) = canvas.menu.clipboard.clone() {
                    canvas_menu::paste_here(editor, &clip, &output, at);
                }
            }
            Want::CutOut(id) => editor.add_mask(&id),
            Want::SaveSpot => {
                let name = editor.project.name.clone();
                self.panels.open_save_mapping(&name);
            }
            // `ask_the_app` took these.
            Want::LookCloser(_)
            | Want::CheckOnWall(_)
            | Want::ReviewWithCopilot
            | Want::ScanRoom => {}
        }
    }

    /// The clear spots are looked for each frame: right after a scan there may be none yet.
    fn companion_to_clearest_spot(&mut self) {
        let Some(spot) = self.editor.companion.safe_spots.first().cloned() else {
            self.editor
                .problem("No clear spot found yet: map a surface, or widen what it avoids.");
            return;
        };
        self.editor.apply_companion_command(CompanionCommand::Move {
            x: Some(spot.x),
            y: Some(spot.y),
            surface: spot.surface,
            size: None,
            instant: false,
        });
    }
}

/// Asks for what the app does after the frame, as the control itself would; gives back a want
/// that is none of these. `scanned` is a projector with a scan.
fn ask_the_app(want: Want, scanned: Option<String>, actions: &mut Actions) -> Option<Want> {
    match want {
        Want::LookCloser(id) => actions.scan_closer = Some(id),
        Want::CheckOnWall(id) => {
            actions.align = Some(align::Ask::Start {
                surfaces: vec![id],
                auto: false,
            });
        }
        Want::ReviewWithCopilot => actions.fix_scan_with_claude = scanned,
        Want::ScanRoom => actions.scan = Some((Kind::Full, None)),
        other => return Some(other),
    }
    None
}
