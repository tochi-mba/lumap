//! The step that is missing: a control that cannot be used yet keeps its place, and its reason
//! comes with a button that does what is missing ("Scan this projector", "Add a projector").
//!
//! [`waiting`] draws the control, [`row`] the reason and the button under it. When the step
//! takes a while, lumap remembers what the person was about to do and where they were
//! ([`Waiting`]), and [`offer`] offers it again once the step is done. Nothing here ever runs
//! without a press. In a live show the scans and the new projector are not drawn at all; a
//! step that would change the show stays in its place, greyed out, and says so ([`in_show`]).
//!
//! A press is left on the egui context for the app to take after the frame ([`take`]), as
//! the greyed controls sit in menus and panels that are never handed `Actions`. The app's half
//! is `editor/missing_go.rs`.

use super::shell::Workspace;
use super::steps::content::Tile;
use super::steps::map_views::SeenFrom;
use super::steps::surface_shape::{Fit, FIT_ITEMS};
use super::{DesignTab, PanelState, SurfaceTab};
use crate::editor::canvas::{CanvasState, CanvasView};
use crate::editor::canvas_menu;
use crate::editor::scan::ScanData;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, RichText};
use lumap_core::geom::Vec2;
use std::sync::{Arc, Weak};

/// The words on the button that puts an offer away.
pub const NOT_NOW: &str = "Not now";
/// The same button as a screen reader hears it: other places have a "Not now" too.
pub const NOT_NOW_NAME: &str = "Not now, put this offer away";

/// A step lumap can do itself, that something else waits for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// A scan of this projector.
    Scan(String),
    /// A new scan of this projector: the one it has lacks something.
    ScanAgain(String),
    /// A scan of any projector.
    ScanRoom,
    /// A projector in the show.
    AddProjector,
    /// A surface on the projector the canvas shows.
    AddSurface,
    /// This surface, unlocked.
    Unlock(String),
    /// This surface, copied to be pasted.
    CopySurface(String),
    /// This surface, selected.
    SelectSurface(String),
}

impl Step {
    /// What a control that needs a mapped wall waits for: a surface sits on a projector.
    #[must_use]
    pub const fn for_surface(editor: &Editor) -> Self {
        if editor.project.outputs.is_empty() {
            Self::AddProjector
        } else {
            Self::AddSurface
        }
    }

    /// Whether its button keeps its place in a live show, greyed out.
    const fn greyed_live(&self) -> bool {
        matches!(
            self,
            Self::AddSurface | Self::Unlock(_) | Self::CopySurface(_) | Self::SelectSurface(_)
        )
    }

    /// What a control that needs a scan of `projector` (or of any, for `None`) waits for: a
    /// show without a projector has nothing to scan yet.
    #[must_use]
    pub fn for_scan(editor: &Editor, projector: Option<&str>) -> Self {
        if editor.project.outputs.is_empty() {
            return Self::AddProjector;
        }
        projector.map_or(Self::ScanRoom, |p| Self::Scan(p.to_string()))
    }

    /// The projector the step is about; `None` for all of them.
    #[must_use]
    pub fn projector(&self) -> Option<&str> {
        match self {
            Self::Scan(id) | Self::ScanAgain(id) => Some(id),
            _ => None,
        }
    }

    /// The words on the button.
    #[must_use]
    pub const fn words(&self) -> &'static str {
        match self {
            Self::Scan(_) => "Scan this projector",
            Self::ScanAgain(_) => "Scan this projector again",
            Self::ScanRoom => "Scan the room",
            Self::AddProjector => "Add a projector",
            Self::AddSurface => "Add a surface",
            Self::Unlock(_) => "Unlock this surface",
            Self::CopySurface(_) => "Copy the selected surface",
            Self::SelectSurface(_) => "Select the surface",
        }
    }

    /// The reason beside the button.
    #[must_use]
    pub const fn says(&self) -> &'static str {
        match self {
            Self::Scan(_) => "Needs a scan of this projector.",
            Self::ScanAgain(_) => "Needs a new scan of this projector.",
            Self::ScanRoom => "Needs a scan of the room.",
            Self::AddProjector => "Needs a projector.",
            Self::AddSurface => "Needs a surface on the wall.",
            Self::Unlock(_) => "This surface is locked.",
            Self::CopySurface(_) => "Nothing is copied yet.",
            Self::SelectSurface(_) => "Needs a selected surface.",
        }
    }

    /// What a press does, for the tooltip.
    #[must_use]
    pub const fn does(&self) -> &'static str {
        match self {
            Self::Scan(_) | Self::ScanAgain(_) | Self::ScanRoom => {
                "Starts the scan with your camera. When it is done, lumap offers what you wanted \
                 here again."
            }
            Self::AddProjector => {
                "Adds a projector to the show and keeps you here. Undo takes it out again."
            }
            Self::AddSurface => {
                "Adds a surface as large as the projector's picture and keeps you here. Fit its \
                 corners to the wall in Design. Undo takes it out again."
            }
            Self::Unlock(_) => "Its corners can be moved again. Undo locks it again.",
            Self::CopySurface(_) => "Keeps a copy of it, as Copy surface does.",
            Self::SelectSurface(_) => "Selects the only surface on this projector.",
        }
    }

    /// The news once the step is done.
    #[must_use]
    pub const fn done(&self) -> &'static str {
        match self {
            Self::Scan(_) | Self::ScanAgain(_) | Self::ScanRoom => "The scan is done.",
            Self::AddProjector => "The projector is added.",
            Self::AddSurface => "The surface is added.",
            Self::Unlock(_) => "The surface is unlocked.",
            Self::CopySurface(_) => "The surface is copied.",
            Self::SelectSurface(_) => "The surface is selected.",
        }
    }

    /// The end of an offered button's name, which tells it from the same words elsewhere.
    const fn since(&self) -> &'static str {
        match self {
            Self::Scan(_) | Self::ScanAgain(_) | Self::ScanRoom => "now the scan is done",
            Self::AddProjector => "now there is a projector",
            Self::AddSurface => "now there is a surface",
            Self::Unlock(_) => "now it is unlocked",
            Self::CopySurface(_) => "now it is copied",
            Self::SelectSurface(_) => "now one is selected",
        }
    }

    /// Whether the show still has what the step is about.
    fn holds(&self, editor: &Editor) -> bool {
        match self {
            Self::Scan(id) | Self::ScanAgain(id) => editor.project.output(id).is_some(),
            Self::ScanRoom | Self::AddProjector | Self::AddSurface => {
                !editor.project.outputs.is_empty()
            }
            Self::Unlock(id) | Self::CopySurface(id) | Self::SelectSurface(id) => {
                editor.project.surface(id).is_some()
            }
        }
    }
}

/// What somebody was about to do when the step was missing.
#[derive(Debug, Clone, PartialEq)]
pub enum Want {
    /// Look closer at this surface with the camera.
    LookCloser(String),
    /// Check this surface's alignment on the wall.
    CheckOnWall(String),
    /// Snap a point of a surface to the room's edge.
    SnapPoint {
        /// The surface.
        surface: String,
        /// Which of its points.
        point: usize,
    },
    /// Pick the thing at this spot of the wall photo.
    PickHere {
        /// The projector.
        output: String,
        /// Where (normalised output space).
        at: Vec2,
    },
    /// See the whole room through the camera.
    SeeRoom,
    /// Add a surface on the projector.
    AddSurface,
    /// Add a straight screen.
    StraightScreen {
        /// The projector.
        output: String,
        /// Only where the wall is clear.
        clear: bool,
    },
    /// Show the surfaces the scan found.
    FindSurfaces,
    /// Pick a thing in the photo.
    PickTool,
    /// Pin a point on the selected surface.
    PinPoint,
    /// Even out bright and pale surfaces.
    EvenOut,
    /// Show how sharp the picture is across the room.
    FocusMap,
    /// Measure this projector's colour from the scan's white photo.
    MeasureWhite(String),
    /// Lay this content over the camera's view of the room.
    LayOverRoom(String),
    /// Send the pet of this source along the longest ledge.
    SnapLedge(String),
    /// Fit these surfaces to the scan.
    Fit(Vec<String>, Fit),
    /// Move the companion to the clearest spot.
    CompanionSpot,
    /// Light what the main camera cannot see.
    PlaceByLight,
    /// Go over the scan with Co-Pilot.
    ReviewWithCopilot,
    /// Scan the room, once there is a projector.
    ScanRoom,
    /// Put this library tile on the wall.
    Tile(Tile),
    /// Bend this flat surface into a curve, or make a curved one flat again.
    Bend {
        /// The surface.
        surface: String,
        /// Whether it is curved now.
        curved: bool,
    },
    /// Give this surface its content's own shape.
    MatchAspect(String),
    /// Paste the copied surface at this spot.
    Paste {
        /// The projector.
        output: String,
        /// Where (normalised output space).
        at: Vec2,
    },
    /// Add a cut-out to this surface.
    CutOut(String),
    /// Save the room spot, with the scans.
    SaveSpot,
}

impl Want {
    /// The words on its button.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::LookCloser(_) => "Look closer",
            Self::CheckOnWall(_) => "Check on the wall",
            Self::SnapPoint { .. } => "Snap to the room edge",
            Self::PickHere { .. } => "Pick what I pointed at",
            Self::SeeRoom => "See the whole room",
            Self::AddSurface => "Add a surface",
            Self::StraightScreen { clear: false, .. } => "Add a straight screen",
            Self::StraightScreen { clear: true, .. } => "Straight screen on clear wall",
            Self::FindSurfaces => "Show what it found",
            Self::PickTool => "Pick a thing in the photo",
            Self::PinPoint => "Pin a point",
            Self::EvenOut => "Even out bright and pale",
            Self::FocusMap => "Show the focus map",
            Self::MeasureWhite(_) => "Measure from white photo",
            Self::LayOverRoom(_) => "Put it over the room",
            Self::SnapLedge(_) => "Walk on a ledge",
            Self::Fit(_, fit) => FIT_ITEMS
                .iter()
                .find(|(f, _, _)| f == fit)
                .map_or("Fit to scan", |(_, label, _)| *label),
            Self::CompanionSpot => "Move to clearest spot",
            Self::PlaceByLight => "Place by light",
            Self::ReviewWithCopilot => "Review it with Co-Pilot",
            Self::ScanRoom => "Scan the room",
            Self::Tile(_) => "Put it on the wall",
            Self::Bend { curved: false, .. } => canvas_menu::BEND,
            Self::Bend { curved: true, .. } => canvas_menu::FLATTEN,
            Self::MatchAspect(_) => canvas_menu::MATCH_ASPECT,
            Self::Paste { .. } => canvas_menu::PASTE_HERE,
            Self::CutOut(_) => "Add cut-out",
            Self::SaveSpot => "Save the room spot",
        }
    }

    /// Whether it takes a scan: a projector alone does not make it possible.
    const fn needs_scan(&self) -> bool {
        !matches!(
            self,
            Self::AddSurface
                | Self::ScanRoom
                | Self::Tile(_)
                | Self::Bend { .. }
                | Self::MatchAspect(_)
                | Self::Paste { .. }
                | Self::CutOut(_)
        )
    }

    /// Whether the show still has what it is about.
    #[must_use]
    pub fn holds(&self, editor: &Editor) -> bool {
        let project = &editor.project;
        match self {
            Self::LookCloser(id)
            | Self::CheckOnWall(id)
            | Self::SnapPoint { surface: id, .. }
            | Self::Bend { surface: id, .. }
            | Self::MatchAspect(id)
            | Self::CutOut(id) => project.surface(id).is_some(),
            Self::PickHere { output, .. }
            | Self::Paste { output, .. }
            | Self::StraightScreen { output, .. }
            | Self::MeasureWhite(output) => project.output(output).is_some(),
            Self::SnapLedge(source) => project.source(source).is_some(),
            Self::Fit(surfaces, _) => surfaces.iter().any(|id| project.surface(id).is_some()),
            Self::CompanionSpot => project.companion.enabled,
            _ => true,
        }
    }
}

/// Where somebody was when they pressed the step's button.
#[derive(Debug, Clone)]
struct Place {
    workspace: Workspace,
    design_tab: DesignTab,
    surface_tab: SurfaceTab,
    selection: Selection,
    extra: Vec<String>,
    view: CanvasView,
    seen_from: SeenFrom,
    output: Option<String>,
}

/// A step under way, and what is offered when it is done.
#[derive(Debug, Clone)]
pub struct Waiting {
    step: Step,
    wants: Vec<Want>,
    place: Place,
    /// The scan there was before, to tell a new one from it.
    before: Option<Weak<ScanData>>,
    /// The step is done and nothing has the projectors: the offer shows. The app keeps it.
    pub(in crate::editor) ready: bool,
}

impl Waiting {
    /// Remembers `wants` and where the person is, before `step` is begun. What a new projector
    /// alone does not make possible is left out: its control asks for the scan next.
    #[must_use]
    pub fn new(
        step: Step,
        mut wants: Vec<Want>,
        editor: &Editor,
        canvas: &CanvasState,
        state: &PanelState,
    ) -> Self {
        let before = step
            .projector()
            .and_then(|id| editor.scans.get(id))
            .map(|scan| Arc::downgrade(&scan));
        if step == Step::AddProjector {
            wants.retain(|want| !want.needs_scan());
        }
        Self {
            step,
            wants,
            place: Place {
                workspace: state.workspace,
                design_tab: state.design_tab,
                surface_tab: state.surface_tab,
                selection: editor.selection.clone(),
                extra: editor.extra_selected.clone(),
                view: canvas.view,
                seen_from: canvas.seen_from.clone(),
                output: canvas.output.clone(),
            },
            before,
            ready: false,
        }
    }

    /// Whether the step has been done.
    #[must_use]
    pub fn done(&self, editor: &Editor) -> bool {
        let fresh = |id: &str| {
            editor.scans.get(id).is_some_and(|scan| {
                let old = self.before.as_ref();
                !old.is_some_and(|old| Weak::ptr_eq(old, &Arc::downgrade(&scan)))
            })
        };
        match &self.step {
            Step::Scan(id) | Step::ScanAgain(id) => fresh(id),
            Step::ScanRoom => editor.project.outputs.iter().any(|o| fresh(&o.id)),
            Step::AddProjector => !editor.project.outputs.is_empty(),
            Step::AddSurface => !editor.project.surfaces.is_empty(),
            Step::Unlock(id) => !editor.is_locked(id),
            // The copy is made at once, and stays.
            Step::CopySurface(_) => true,
            Step::SelectSurface(id) => {
                matches!(&editor.selection, Selection::Surface { id: now, .. } if now == id)
            }
        }
    }

    /// Drops what the show no longer has. `false` when nothing is left to offer.
    pub fn still_holds(&mut self, editor: &Editor) -> bool {
        self.wants.retain(|want| want.holds(editor));
        !self.wants.is_empty() && self.step.holds(editor)
    }

    /// Whether anything is to be offered after the step.
    #[must_use]
    pub const fn offers(&self) -> bool {
        !self.wants.is_empty()
    }

    /// The `i`th thing on offer.
    #[must_use]
    pub fn want(&self, i: usize) -> Option<&Want> {
        self.wants.get(i)
    }

    /// Puts the person back where they were, as far as the show still has it.
    pub fn go_back(&self, editor: &mut Editor, canvas: &mut CanvasState, state: &mut PanelState) {
        let p = &self.place;
        state.workspace = p.workspace;
        state.design_tab = p.design_tab;
        state.surface_tab = p.surface_tab;
        canvas.view = p.view;
        canvas.seen_from = p.seen_from.clone();
        if let Some(out) = &p.output {
            if editor.project.output(out).is_some() {
                canvas.output = Some(out.clone());
            }
        }
        let there = match &p.selection {
            Selection::None => false,
            Selection::Output(id) => editor.project.output(id).is_some(),
            Selection::Surface { id, .. } => editor.project.surface(id).is_some(),
            Selection::Source(id) => editor.project.source(id).is_some(),
        };
        if there {
            editor.selection = p.selection.clone();
            editor.extra_selected.clone_from(&p.extra);
        }
    }
}

/// A press on one of these buttons.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Press {
    /// Do the step, and offer these when it is done.
    Do {
        /// The step.
        step: Step,
        /// What to offer after it, in order.
        wants: Vec<Want>,
    },
    /// Do the `n`th thing on offer.
    Go(usize),
    /// Put the offer away.
    #[default]
    NotNow,
}

fn mailbox() -> egui::Id {
    egui::Id::unique("lumap-missing-step-press")
}

/// Leaves a press for the app.
pub fn post(ctx: &egui::Context, press: Press) {
    ctx.data_mut(|d| d.insert_temp(mailbox(), press));
}

/// The press since the last call.
#[must_use]
pub fn take(ctx: &egui::Context) -> Option<Press> {
    ctx.data_mut(|d| d.remove_temp(mailbox()))
}

/// A control that is greyed out until it is `ready`. The reason `why` shows on hover, and a
/// screen reader hears it, which has no hover.
pub fn waiting(
    ui: &mut egui::Ui,
    ready: bool,
    control: impl egui::Widget,
    why: &str,
) -> egui::Response {
    let r = ui.add_enabled(ready, control).on_disabled_hover_text(why);
    if !ready {
        describe(&r, why);
    }
    r
}

fn describe(r: &egui::Response, words: &str) {
    r.ctx
        .accesskit_node_builder(r.id, |node| node.set_description(words));
}

/// The reason in small words and, under it, the button that does something about it. `aim`
/// finishes the button's name for a screen reader: "`words`, to `aim`". True when pressed;
/// nothing is drawn while a show is `live`.
pub fn fix(
    ui: &mut egui::Ui,
    live: bool,
    (says, words, does): (&str, &str, &str),
    aim: &str,
) -> bool {
    if live {
        return false;
    }
    fix_unless(ui, None, (says, words, does), aim)
}

/// Why a step that would change the show waits, during a live one.
pub const IN_SHOW: &str = "The show is live. Leave show mode to do this.";

/// [`IN_SHOW`] while the show is live, for [`fix_unless`].
#[must_use]
pub fn in_show(editor: &Editor) -> Option<&'static str> {
    editor.show_mode.then_some(IN_SHOW)
}

/// As [`fix`], but the button keeps its place and is greyed out while something has `refused`
/// the step, and says what.
pub fn fix_unless(
    ui: &mut egui::Ui,
    refused: Option<&str>,
    (says, words, does): (&str, &str, &str),
    aim: &str,
) -> bool {
    ui.label(RichText::new(says).weak().small());
    button(ui, refused, (says, words, does), aim)
}

const VIBRATION: (&str, &str, &str) = (
    "Vibration is off.",
    "Turn on Vibration",
    "Ticks Vibration on the controller's card. Undo turns it off again.",
);
const BLACKOUT: (&str, &str, &str) = (
    "Blackout is on.",
    "End blackout",
    "The picture comes back on every projector, as with End blackout at the top. B makes it \
     black again.",
);

/// While Vibration is off: the button that ticks it.
pub fn vibration(ui: &mut egui::Ui, editor: &mut Editor, aim: &str) {
    if !editor.project.game.vibration && fix_unless(ui, in_show(editor), VIBRATION, aim) {
        editor.game_settings(|g| g.vibration = true);
    }
}

/// While Blackout is on: the button that ends it.
pub fn blackout(ui: &mut egui::Ui, editor: &mut Editor, aim: &str) {
    if editor.project.blackout && fix_unless(ui, in_show(editor), BLACKOUT, aim) {
        let now = editor.sources.time();
        editor.toggle_blackout(now);
    }
}

/// As [`fix`], where the reason already stands above in words of its own.
pub fn fix_button(ui: &mut egui::Ui, live: bool, words: (&str, &str, &str), aim: &str) -> bool {
    !live && button(ui, None, words, aim)
}

fn button(
    ui: &mut egui::Ui,
    refused: Option<&str>,
    (says, words, does): (&str, &str, &str),
    aim: &str,
) -> bool {
    let height = egui::vec2(0.0, crate::theme::TARGET);
    let r = ui
        .add_enabled(refused.is_none(), egui::Button::new(words).min_size(height))
        .on_hover_text(does)
        .on_disabled_hover_text(refused.unwrap_or_default());
    describe(&r, &format!("{says} {}", refused.unwrap_or(does)));
    crate::theme::named(r, &format!("{words}, to {aim}")).clicked()
}

/// Under a control that waits for `step`: the reason, and the button that does the step and
/// remembers `wants`. True when it was pressed, for a menu to close itself.
pub fn row(ui: &mut egui::Ui, editor: &Editor, step: Step, aim: &str, wants: Vec<Want>) -> bool {
    let words = (step.says(), step.words(), step.does());
    let pressed = if step.greyed_live() {
        fix_unless(ui, in_show(editor), words, aim)
    } else {
        fix(ui, editor.show_mode, words, aim)
    };
    if pressed {
        post(ui.ctx(), Press::Do { step, wants });
    }
    pressed
}

/// As [`row`], where the reason already stands above in words of its own.
pub fn row_button(
    ui: &mut egui::Ui,
    editor: &Editor,
    step: Step,
    aim: &str,
    wants: Vec<Want>,
) -> bool {
    let words = (step.says(), step.words(), step.does());
    let pressed = fix_button(ui, editor.show_mode, words, aim);
    if pressed {
        post(ui.ctx(), Press::Do { step, wants });
    }
    pressed
}

/// The step is done: what the person wanted before it, one press away. Draws nothing while
/// there is nothing to offer, or a show is `live`.
pub fn offer(ui: &mut egui::Ui, waiting: Option<&Waiting>, live: bool) {
    let Some(w) = waiting.filter(|w| w.ready && !live) else {
        return;
    };
    ui.horizontal_wrapped(|ui| {
        ui.add_space(8.0);
        let news = ui.label(RichText::new(w.step.done()).strong());
        ui.ctx().accesskit_node_builder(news.id, |node| {
            node.set_role(egui::accesskit::Role::Status);
            node.set_live(egui::accesskit::Live::Polite);
            node.set_label(w.step.done());
        });
        for (i, want) in w.wants.iter().enumerate() {
            let label = want.label();
            let r = if w.wants.len() == 1 {
                crate::theme::primary_button(ui, label)
            } else {
                ui.add(egui::Button::new(label).min_size(egui::vec2(0.0, crate::theme::TARGET)))
            };
            let r = r.on_hover_text("Takes you back to where you were and does it.");
            let name = format!("{label}, {}", w.step.since());
            if crate::theme::named(r, &name).clicked() {
                post(ui.ctx(), Press::Go(i));
            }
        }
        let away = ui
            .add(egui::Button::new(NOT_NOW).min_size(egui::vec2(0.0, crate::theme::TARGET)))
            .on_hover_text("Puts this line away. The control is where you left it.");
        if crate::theme::named(away, NOT_NOW_NAME).clicked() {
            post(ui.ctx(), Press::NotNow);
        }
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};
    use lumap_core::project::{demo_project, Project};

    /// A greyed control with its button under it, in a show that is `live` or not.
    fn greyed(live: bool) -> egui_kittest::Harness<'static> {
        let mut editor = Editor::new(demo_project(), None);
        editor.show_mode = live;
        let mut h = egui_kittest::Harness::new_ui(move |ui| {
            if ui.ctx().cumulative_frame_nr() == 0 {
                crate::theme::apply(ui.ctx());
                ui.ctx().request_repaint();
                return;
            }
            let _ = waiting(ui, false, egui::Button::new("Look"), "It needs a scan.");
            let step = Step::Scan("left".into());
            row(ui, &editor, step, "look", vec![Want::SeeRoom]);
        });
        h.run_steps(3);
        h
    }

    #[test]
    fn the_button_is_there_without_a_pointer_and_says_what_it_does() {
        let mut h = greyed(false);
        let look = h.get_by_label("Look");
        assert_eq!(
            look.accesskit_node().description().as_deref(),
            Some("It needs a scan."),
            "a screen reader hears the reason"
        );
        let fix = h.get_by_label("Scan this projector, to look");
        assert!(
            fix.rect().height() >= crate::theme::TARGET,
            "a finger's size"
        );
        // By the keyboard alone.
        fix.focus();
        h.run_steps(1);
        assert_eq!(take(&h.ctx), None, "nothing without a press");
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        let wants = vec![Want::SeeRoom];
        let step = Step::Scan("left".into());
        assert_eq!(take(&h.ctx), Some(Press::Do { step, wants }));
        assert_eq!(take(&h.ctx), None, "one press, once");
    }

    #[test]
    fn a_live_show_draws_no_button_and_no_offer() {
        let h = greyed(true);
        assert!(h.query_by_label("Look").is_some());
        assert!(h.query_by_label("Scan this projector, to look").is_none());

        let editor = Editor::new(demo_project(), None);
        let mut w = waiting_for(Step::ScanRoom, vec![Want::SeeRoom], &editor);
        w.ready = true;
        let mut h = egui_kittest::Harness::new_ui(move |ui| offer(ui, Some(&w), true));
        h.run_steps(2);
        assert!(h.query_by_label(NOT_NOW_NAME).is_none());
    }

    fn waiting_for(step: Step, wants: Vec<Want>, editor: &Editor) -> Waiting {
        let (canvas, state) = (CanvasState::default(), PanelState::default());
        Waiting::new(step, wants, editor, &canvas, &state)
    }

    #[test]
    fn a_show_without_a_projector_needs_one_before_a_scan() {
        let empty = Editor::new(Project::default(), None);
        assert_eq!(Step::for_scan(&empty, None), Step::AddProjector);
        let demo = Editor::new(demo_project(), None);
        assert_eq!(Step::for_scan(&demo, None), Step::ScanRoom);
        assert_eq!(
            Step::for_scan(&demo, Some("left")),
            Step::Scan("left".into())
        );
    }

    #[test]
    fn only_a_new_scan_counts_as_scanned_again() {
        let mut editor = Editor::new(demo_project(), None);
        editor
            .scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        let w = waiting_for(
            Step::ScanAgain("left".into()),
            vec![Want::FocusMap],
            &editor,
        );
        assert!(!w.done(&editor), "the old scan is still the old scan");
        editor
            .scans
            .put(crate::editor::wall::tests::leaning_scan("left"));
        assert!(w.done(&editor));
    }

    #[test]
    fn what_the_show_no_longer_has_is_not_offered() {
        let mut editor = Editor::new(demo_project(), None);
        let wants = vec![Want::LookCloser("wall-left".into()), Want::SeeRoom];
        let mut w = waiting_for(Step::Scan("left".into()), wants, &editor);
        assert!(w.still_holds(&editor));
        editor.edit(|p| p.surfaces.retain(|s| s.id != "wall-left"));
        assert!(w.still_holds(&editor));
        assert_eq!(w.want(0), Some(&Want::SeeRoom));
        editor.edit(|p| {
            p.surfaces.retain(|s| s.output != "left");
            p.outputs.retain(|o| o.id != "left");
        });
        assert!(!w.still_holds(&editor), "its projector is gone");
    }
}
