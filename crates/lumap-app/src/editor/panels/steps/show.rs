//! Perform: the cue table on the left. The live look stored as a new cue, and one card per cue
//! that you click to select, drag by its dots to reorder and right-click for more; the hits of
//! a made show fold under their scene. GO and the rest of the transport are in the safety bus
//! (`bus.rs`). While the show is live the same list is drawn locked.

#[path = "storyboard.rs"]
pub mod storyboard;

use super::super::super::canvas::CanvasState;
use super::super::super::state::Transport;
use super::super::super::Editor;
use super::super::{draft_field, Actions, PanelState, PerformTab};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::autoshow::is_made;
use lumap_core::cues::{start_times, Cue};
use lumap_core::soundtrack::clock;
use lumap_core::timeline::reach;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// What a dragged cue card carries: its index.
#[derive(Debug, Clone, Copy)]
pub(super) struct CueDrag(pub(super) usize);

/// Which cue view is shown on Perform (`Storyboard` for visual building, `CueList` for stage
/// operators wanting every row, time, and hit toggle).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PerformView {
    /// Visual Storyboard cards with thumbnails and plain-English presets.
    #[default]
    Storyboard,
    /// Full stage-operator cue table with exact times and hit toggles.
    CueList,
}

#[derive(Debug, Clone, Default)]
struct PerformViewCache {
    last_path: Option<PathBuf>,
    view: PerformView,
}

fn is_legacy_cue_table(cues: &[Cue]) -> bool {
    if cues.is_empty() || cues.iter().any(|c| is_made(&c.id)) {
        return false;
    }
    cues.iter().any(|c| c.wait_for_go)
        || (cues.len() >= 3 && cues.iter().all(|c| c.follow_seconds.is_none()))
}

pub(super) fn active_perform_view(ctx: &egui::Context, editor: &Editor) -> PerformView {
    let key = egui::Id::unique("lumap-perform-view-mode");
    ctx.data_mut(|d| {
        let mut cache = d.get_temp::<PerformViewCache>(key).unwrap_or_default();
        if editor.path.is_some() && cache.last_path != editor.path {
            cache.last_path.clone_from(&editor.path);
            cache.view = if is_legacy_cue_table(&editor.project.cues) {
                PerformView::CueList
            } else {
                PerformView::Storyboard
            };
            d.insert_temp(key, cache.clone());
        } else if cache.last_path.is_some() && editor.path.is_none() {
            cache.last_path = None;
            cache.view = PerformView::Storyboard;
            d.insert_temp(key, cache.clone());
        }
        cache.view
    })
}

fn set_perform_view(ctx: &egui::Context, path: Option<&Path>, view: PerformView) {
    let key = egui::Id::unique("lumap-perform-view-mode");
    ctx.data_mut(|d| {
        d.insert_temp(
            key,
            PerformViewCache {
                last_path: path.map(Path::to_path_buf),
                view,
            },
        );
    });
}

/// A cue's title: its name, or its id when it has none.
pub(super) fn title(cue: &Cue) -> &str {
    if cue.name.is_empty() {
        &cue.id
    } else {
        &cue.name
    }
}

/// True for a hit of a made show, and the fall after it: there is one on every loud bar, so the
/// running order leaves them out unless asked.
fn is_hit(cue: &Cue) -> bool {
    cue.is_hit()
}

/// Where a running show is: `1:23 / 10:31`, or the time alone for a list that never ends.
pub fn run_line(t: &Transport) -> String {
    match t.total {
        Some(total) => format!("{} / {}", clock(t.elapsed), clock(total)),
        None => clock(t.elapsed),
    }
}

/// One row of the running order.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    /// The cue's place in the list.
    i: usize,
    /// It is the live one (or the scene whose folded-away hit is).
    current: bool,
    /// Its time on the show's timeline, when the list runs itself up to it.
    at: Option<f64>,
    /// It is a hit, listed under its scene.
    child: bool,
    /// How many hits follow it: it is a scene of a made show.
    hits: usize,
    /// Those hits are listed under it.
    open: bool,
}

/// The running order as rows: every scene, and under a scene the hits that follow it when it
/// is open (`open` holds the ids of the open ones) or when every hit is listed (`all_hits`).
fn rows(cues: &[Cue], all_hits: bool, open: &BTreeSet<String>, live: Option<usize>) -> Vec<Row> {
    let times = start_times(cues);
    let mut out: Vec<Row> = Vec::new();
    let mut scene: Option<usize> = None;
    let mut scene_open = false;
    for (i, cue) in cues.iter().enumerate() {
        let row = Row {
            i,
            current: false,
            at: times.get(i).copied(),
            child: false,
            hits: 0,
            open: false,
        };
        if is_hit(cue) {
            if let Some(s) = scene {
                out[s].hits += 1;
            }
            if all_hits || scene_open {
                out.push(Row {
                    child: scene.is_some(),
                    ..row
                });
            }
        } else {
            scene_open = open.contains(&cue.id);
            scene = Some(out.len());
            out.push(Row {
                open: all_hits || scene_open,
                ..row
            });
        }
    }
    // With its hit folded away, the scene it belongs to is the one that is live.
    if let Some(live) = live {
        if let Some(row) = out.iter_mut().rev().find(|r| r.i <= live) {
            row.current = true;
        }
    }
    out
}

/// The longest one cue can wait for the next, in seconds.
const LONGEST_WAIT: f64 = 3600.0;

/// The height kept for the running order under the recording card, in points.
const RUNNING_ORDER: f32 = 200.0;

/// The left panel on Show (Perform): switchable between Storyboard, Cue list, and Layers.
/// While the show is live the active cue view is drawn locked.
pub fn cue_list(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    now: f64,
) {
    let vp = ui.ctx().content_rect();
    let locked = editor.show_mode;
    let mut view = active_perform_view(ui.ctx(), editor);
    egui::Panel::left("lumap-cues")
        .default_size((vp.width() * 0.22).clamp(165.0, 300.0))
        .size_range(155.0..=(vp.width() * 0.38).max(190.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.42).clamp(76.0, 140.0);
            if !locked {
                ui.horizontal_wrapped(|ui| {
                    let story_active =
                        state.perform_tab == PerformTab::Cues && view == PerformView::Storyboard;
                    if crate::theme::choice(ui, story_active, "Storyboard").clicked() {
                        state.perform_tab = PerformTab::Cues;
                        view = PerformView::Storyboard;
                        set_perform_view(ui.ctx(), editor.path.as_deref(), view);
                    }
                    let list_active =
                        state.perform_tab == PerformTab::Cues && view == PerformView::CueList;
                    if crate::theme::choice(ui, list_active, "Cue list").clicked() {
                        state.perform_tab = PerformTab::Cues;
                        view = PerformView::CueList;
                        set_perform_view(ui.ctx(), editor.path.as_deref(), view);
                    }
                    let layers_active = state.perform_tab == PerformTab::Layers;
                    if crate::theme::choice(ui, layers_active, "Layers").clicked() {
                        state.perform_tab = PerformTab::Layers;
                    }
                });
                proof_controls(ui, editor, state, actions);
                ui.separator();
                if state.perform_tab == PerformTab::Layers {
                    super::outliner::scene_outliner(ui, editor, canvas, state, 28.0);
                    return;
                }
            }
            if view == PerformView::Storyboard {
                storyboard::panel(ui, editor, state, actions, now, locked);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.heading("Cues");
                let n = editor.project.cues.len();
                if n > 0 {
                    ui.label(RichText::new(format!("{n}")).weak());
                }
            });
            if locked {
                ui.label(
                    RichText::new(
                        "Locked while live: GO a cue here. Storing and editing wait for the \
                         unlock.",
                    )
                    .weak()
                    .small(),
                );
            } else {
                store_row(ui, editor, state);
                countdown_settings(ui, editor);
                // The takes and the beat cut unfold to more than the window is high: they scroll,
                // so their last button is never below it and the cues always have their place.
                egui::ScrollArea::vertical()
                    .id_salt("lumap-recording-scroll")
                    .max_height((ui.available_height() - RUNNING_ORDER).max(120.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        super::record::card(ui, editor, state, actions);
                        super::record_cut::section(ui, editor, state, actions);
                    });
            }
            running_order(ui, editor, state, now, locked);
        });
}

/// The cue table: one card per scene, the hits of a made show folded under their scene.
fn running_order(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    now: f64,
    locked: bool,
) {
    crate::theme::section_header(ui, "Running order");
    if editor.project.cues.is_empty() {
        let empty = ui.scope(|ui| {
            crate::theme::empty_state(
                ui,
                "No cues yet",
                "Set up a look, then Keep this look as a new cue. Change something, keep it again. GO (or \
                 Space) fades from one to the next.",
            );
        });
        if !locked {
            empty
                .response
                .container_context_menu(|ui| super::cue_menu::empty(ui, editor, state));
        }
        return;
    }
    let (list, hidden) = {
        let cues = &editor.project.cues;
        let list = rows(
            cues,
            state.show_hits,
            &state.open_scenes,
            editor.cues.current,
        );
        let hits = cues.iter().filter(|c| is_hit(c)).count();
        let listed = list.iter().filter(|r| is_hit(&cues[r.i])).count();
        (list, (hits > 0).then_some(hits - listed))
    };
    if let Some(hidden) = hidden {
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut state.show_hits, "List hits too")
                .on_hover_text("A made show hits every loud bar with light: one cue each");
            if hidden > 0 {
                ui.label(RichText::new(format!("{hidden} hidden")).weak().small())
                    .on_hover_text("They still run. Open a scene to see its own.");
            }
        });
    }
    egui::ScrollArea::vertical()
        .id_salt("lumap-cues-scroll")
        .max_height((ui.available_height() - 8.0).max(120.0))
        .show(ui, |ui| {
            for row in list {
                card(ui, editor, state, row, locked, now);
                ui.add_space(4.0);
            }
            if !locked {
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Drag the dots to reorder. Right-click a cue for more.")
                        .weak()
                        .small(),
                );
            }
        });
}

/// The countdown the first GO starts on the wall: on or off, how long, and what it says.
pub(super) fn countdown_settings(ui: &mut egui::Ui, editor: &mut Editor) {
    let mut cd = editor.project.countdown.clone();
    let mut cd_changed = false;
    ui.horizontal_wrapped(|ui| {
        cd_changed |= ui
            .checkbox(&mut cd.enabled, "Countdown")
            .on_hover_text("Show a countdown on projector outputs before the first GO fires")
            .changed();
        if cd.enabled {
            let lasting = ui.label("lasting");
            cd_changed |= ui
                .add(
                    egui::DragValue::new(&mut cd.seconds)
                        .range(1.0..=120.0)
                        .speed(0.5)
                        .suffix(" s"),
                )
                .labelled_by(lasting.id)
                .changed();
            let saying = ui.label("saying");
            cd_changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut cd.message)
                        .desired_width(110.0)
                        .hint_text("Show starting"),
                )
                .labelled_by(saying.id)
                .changed();
        }
    });
    if cd_changed {
        editor.edit_named("Edit countdown", move |p| p.countdown = cd);
    }
}

/// Name and fade for the next cue, and the button that stores the live look.
fn store_row(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    crate::theme::section_header(ui, "New cue");
    ui.horizontal_wrapped(|ui| {
        let label = ui.label("Cue name");
        let w = (ui.available_width() - 120.0).clamp(72.0, 120.0);
        ui.add(
            egui::TextEdit::singleline(&mut state.cue_name)
                .desired_width(w)
                .hint_text("optional"),
        )
        .labelled_by(label.id);
        let label = ui.label("Fade");
        ui.add(
            egui::DragValue::new(&mut state.cue_fade)
                .range(0.0..=600.0)
                .speed(0.1)
                .suffix(" s"),
        )
        .labelled_by(label.id)
        .on_hover_text("How long GO takes to fade into this cue");
    });
    if ui
        .button("Keep this look as a new cue")
        .on_hover_text(
            "Keep every live setting as a new cue: where the show is while it plays or is paused, \
             else after the selected cue. In a show that runs itself every other cue keeps its \
             time.",
        )
        .clicked()
    {
        editor.store_cue(&state.cue_name.clone(), state.cue_fade);
        state.cue_name.clear();
    }
}

/// One cue: grip, number, title, when it goes (or its fade), its own GO; the selected one
/// opens to edit. A scene of a made show has a button that lists its hits under it. While the
/// show is live the card is locked: its GO works, nothing on it edits.
#[allow(clippy::too_many_lines)]
fn card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    row: Row,
    locked: bool,
    now: f64,
) {
    let Row { i, current, at, .. } = row;
    let wait = editor.cue_wait(i).filter(|_| editor.cue_goes_on(i));
    let Some((cue_id, name, fade_seconds, lamp_rgb)) = editor.project.cues.get(i).map(|cue| {
        (
            cue.id.clone(),
            title(cue).to_string(),
            cue.fade_seconds,
            cue_lamp_rgb(cue),
        )
    }) else {
        return;
    };
    let selected = editor.selected_cue == Some(i);
    let frame = egui::Frame::new()
        .fill(if current {
            crate::theme::SELECTED
        } else if selected {
            crate::theme::RAISED
        } else {
            crate::theme::PANEL
        })
        .stroke(Stroke::new(
            1.0,
            if current {
                crate::theme::SIGNAL
            } else {
                crate::theme::LINE
            },
        ))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if row.child {
                    ui.add_space(14.0);
                }
                if !locked {
                    grip(ui, i);
                }
                ui.label(
                    RichText::new(format!("{}", i + 1))
                        .family(crate::theme::strong_family())
                        .color(if current {
                            crate::theme::SIGNAL
                        } else {
                            crate::theme::MUTED
                        }),
                );
                let text = if current {
                    RichText::new(&name)
                        .size(15.0)
                        .family(crate::theme::strong_family())
                        .color(crate::theme::SIGNAL)
                } else {
                    RichText::new(&name)
                };
                let r = ui.selectable_label(selected, text).on_hover_text(format!(
                    "Cue {}, id {} (OSC /cue/{}/go)",
                    i + 1,
                    cue_id,
                    cue_id
                ));
                if r.clicked() {
                    editor.selected_cue = Some(i);
                }
                if !locked {
                    r.context_menu(|ui| super::cue_menu::cue(ui, editor, i, now));
                    super::cue_menu::move_keys(ui, editor, &r, i);
                }
                if row.hits > 0 && !state.show_hits {
                    hits_toggle(ui, state, row, &cue_id, &name);
                }
                if let Some(mut rgb) = lamp_rgb.filter(|_| !locked) {
                    let color_label = format!("Lamp colour for {name}");
                    let sw_r = ui.color_edit_button_srgb(&mut rgb).on_hover_text(format!(
                        "Lamp colour #{:02X}{:02X}{:02X} · click to edit",
                        rgb[0], rgb[1], rgb[2]
                    ));
                    sw_r.widget_info(move || {
                        egui::WidgetInfo::labeled(egui::Role::ColorWell, true, color_label.clone())
                    });
                    if sw_r.changed() {
                        editor.edit_named("Edit cue lamp colour", move |p| {
                            if let Some(c) = p.cues.get_mut(i) {
                                c.values.insert(
                                    "/lightbar/r".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[0]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/g".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[1]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/b".into(),
                                    lumap_core::params::ParamValue::Number(
                                        f64::from(rgb[2]) / 255.0,
                                    ),
                                );
                                c.values.insert(
                                    "/lightbar/brightness".into(),
                                    lumap_core::params::ParamValue::Number(1.0),
                                );
                            }
                        });
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.push_id(("cue-go", i, &cue_id), |ui| {
                        let go_btn = ui
                            .small_button("GO")
                            .on_hover_text(format!("Fade to {name} now"));
                        let accessible = format!("GO {name}");
                        go_btn.widget_info(move || {
                            egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone())
                        });
                        if go_btn.clicked() {
                            editor.cue_go(i, now);
                        }
                    });
                    // On the cue in hand, as in the list of surfaces.
                    if selected && !locked {
                        crate::theme::more(ui, &name, |ui| {
                            super::cue_menu::cue(ui, editor, i, now);
                        });
                    }
                    if current {
                        crate::theme::pill_tone(ui, "live", crate::theme::PillTone::Signal);
                    }
                    let fade = format!("Fades in over {fade_seconds:.1} s");
                    let (text, hover) = match (at, wait) {
                        (Some(at), Some(wait)) => (
                            clock(at),
                            format!("{fade}; the show goes on {wait:.1} s after this one"),
                        ),
                        (Some(at), None) => (clock(at), format!("{fade}; then waits for GO")),
                        (None, _) => (format!("{fade_seconds:.1} s"), fade),
                    };
                    ui.label(RichText::new(text).weak().small())
                        .on_hover_text(hover);
                });
            });
            if selected && !locked {
                edit_row(ui, editor, state, i);
            }
        });
    // The list follows a show that runs itself, once per cue: scrolling away stays possible.
    if current && state.cue_scrolled != Some(i) {
        if editor.cues.is_running(&editor.project.cues) {
            frame.response.scroll_to_me(Some(egui::Align::Center));
        }
        state.cue_scrolled = Some(i);
    }
    if locked {
        return;
    }
    // Dropping a card here moves it to this card's place.
    let rect = frame.response.rect;
    let target = ui.interact(rect, ui.scope_id().with(("cue", i)), Sense::hover());
    if let Some(dragged) = target.dnd_hover_payload::<CueDrag>() {
        if dragged.0 != i {
            let y = if dragged.0 < i {
                rect.bottom()
            } else {
                rect.top()
            };
            ui.painter()
                .hline(rect.x_range(), y, Stroke::new(2.0, crate::theme::SIGNAL));
        }
    }
    if let Some(dragged) = target.dnd_release_payload::<CueDrag>() {
        editor.move_cue_to(dragged.0, i);
    }
}

/// The button on a scene that lists its hits under it, or folds them away again.
fn hits_toggle(ui: &mut egui::Ui, state: &mut PanelState, row: Row, cue_id: &str, name: &str) {
    let (sign, verb) = if row.open {
        ("-", "Hide")
    } else {
        ("+", "Show")
    };
    let toggle = ui
        .small_button(format!("{sign} {}", row.hits))
        .on_hover_text(format!(
            "{verb} this scene's hits: a made show puts one cue on every loud bar"
        ));
    let noun = if row.hits == 1 { "hit" } else { "hits" };
    let accessible = format!("{verb} {} {noun} of {name}", row.hits);
    toggle.widget_info(move || {
        egui::WidgetInfo::labeled(egui::Role::Button, true, accessible.clone())
    });
    if toggle.clicked() && !state.open_scenes.remove(cue_id) {
        state.open_scenes.insert(cue_id.to_string());
    }
}

/// The six dots a cue card is dragged by.
fn grip(ui: &mut egui::Ui, i: usize) {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(12.0, 20.0), Sense::drag());
    for (dx, dy) in [
        (3.0, 5.0),
        (8.0, 5.0),
        (3.0, 10.0),
        (8.0, 10.0),
        (3.0, 15.0),
        (8.0, 15.0),
    ] {
        ui.painter()
            .circle_filled(rect.min + egui::vec2(dx, dy), 1.3, crate::theme::MUTED);
    }
    response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .dnd_set_drag_payload(CueDrag(i));
}

/// Compact lamp colour stored inside `cue.values`, if lit.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn cue_lamp_rgb(cue: &Cue) -> Option<[u8; 3]> {
    let ch = |addr: &str| {
        cue.values
            .get(addr)
            .and_then(lumap_core::params::ParamValue::as_f64)
            .map(|v| v.clamp(0.0, 1.0))
    };
    let k = ch("/lightbar/brightness").unwrap_or(1.0);
    if k <= 0.01 {
        return None;
    }
    let to_u8 = |v: f64| (v * k * 255.0).round().clamp(0.0, 255.0) as u8;
    let rgb = [
        to_u8(ch("/lightbar/r")?),
        to_u8(ch("/lightbar/g")?),
        to_u8(ch("/lightbar/b")?),
    ];
    (rgb != [0, 0, 0]).then_some(rgb)
}

/// The name of the time a selected cue goes at, which can be dragged.
const GOES_AT: &str = "Goes at";

/// Name, fade, time and the buttons of the selected cue.
fn edit_row(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, i: usize) {
    let Some((cue_id, cue_name, cue_fade)) = editor
        .project
        .cues
        .get(i)
        .map(|c| (c.id.clone(), c.name.clone(), c.fade_seconds))
    else {
        return;
    };
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let label = ui.label("Rename");
        let key = format!("cue:{cue_id}");
        let (r, done) = draft_field(ui, &mut state.draft, &key, &cue_name, 120.0, &cue_id);
        r.labelled_by(label.id);
        if let Some(text) = done {
            editor.rename_cue(i, &text);
        }
        let mut fade = cue_fade;
        let label = ui.label("Cue fade");
        if ui
            .add(
                egui::DragValue::new(&mut fade)
                    .range(0.0..=600.0)
                    .speed(0.1)
                    .suffix(" s"),
            )
            .labelled_by(label.id)
            .changed()
        {
            editor.set_cue_fade(i, fade);
        }
    });
    // Dragged past a hit the cue changes places with it: its field has to stay the same one.
    let same =
        egui::UiBuilder::new().scope_id(egui::Id::unique(("lumap-cue-time", cue_id.as_str())));
    ui.scope_builder(same, |ui| {
        when_row(ui, editor, &cue_id, i);
    });
    ui.horizontal(|ui| {
        let changes = lumap_session::plain_words::cue_changes(editor, i);
        if ui
            .add_enabled(
                !changes.is_empty(),
                egui::Button::new(format!(
                    "Save what is on now into {}",
                    if cue_name.is_empty() {
                        &cue_id
                    } else {
                        &cue_name
                    }
                )),
            )
            .on_hover_text(update_hint(&changes))
            .on_disabled_hover_text(NOTHING_NEW)
            .clicked()
        {
            editor.update_cue(i);
        }
        if crate::theme::danger_button(ui, "Delete cue").clicked() {
            editor.delete_cue(i);
        }
    });
    super::cue_keeps::fold(ui, editor, i);
}

/// Why *Save what is on now into this cue* is greyed out.
pub const NOTHING_NEW: &str = "This cue already holds what is on now.";

/// What *Save what is on now into this cue* would change, line by line: the first eight, and how many more.
pub fn update_hint(changes: &[String]) -> String {
    const MOST: usize = 8;
    let mut lines = vec!["Saves what is on now into this cue:".to_string()];
    lines.extend(changes.iter().take(MOST).map(|line| format!("- {line}")));
    if changes.len() > MOST {
        lines.push(format!("... and {} more", changes.len() - MOST));
    }
    lines.join("\n")
}

/// When the selected cue goes, and what comes after it. On a timeline both move one cue and
/// leave the others where they are in the music.
fn when_row(ui: &mut egui::Ui, editor: &mut Editor, cue_id: &str, i: usize) {
    if let Some((from, to)) = reach(&editor.project.cues, i) {
        let mut at = start_times(&editor.project.cues)[i];
        ui.horizontal(|ui| {
            let label = ui.label(GOES_AT);
            let field = egui::DragValue::new(&mut at)
                .range(from..=to.min(from + LONGEST_WAIT))
                .speed(0.1)
                .suffix(" s");
            if ui
                .add(field)
                .labelled_by(label.id)
                .on_hover_text(
                    "Seconds from the start of the show. Only this cue moves, as far as the \
                     scenes before and after it: the rest stays in time",
                )
                .changed()
            {
                editor.set_cue_time(i, at);
            }
        });
    }
    // Its place in the list may have changed with its time.
    let Some(i) = editor.project.cues.iter().position(|c| c.id == cue_id) else {
        return;
    };
    ui.horizontal(|ui| {
        let mut follows = editor.cue_goes_on(i);
        if ui
            .checkbox(&mut follows, "Then go on by itself")
            .on_hover_text(
                "The next cue goes without GO. Unticked, the show waits for GO here, and its \
                 music with it",
            )
            .changed()
        {
            editor.set_cue_goes_on(i, follows);
        }
        if let (true, Some(mut wait)) = (follows, editor.cue_wait(i)) {
            let label = ui.label("Follow after");
            if ui
                .add(
                    egui::DragValue::new(&mut wait)
                        .range(0.0..=LONGEST_WAIT)
                        .speed(0.1)
                        .suffix(" s"),
                )
                .labelled_by(label.id)
                .on_hover_text("How long after this one the show goes on")
                .changed()
            {
                editor.set_cue_wait(i, wait);
            }
        }
    });
}

/// Minimal Perform proof-sheet trigger ("Show me how it looks") and worst-first summary card.
fn proof_controls(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let has_open_output = !editor.open_outputs.is_empty();
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!state.lab.busy, egui::Button::new("Show me how it looks"))
            .on_hover_text(
                "Step through cues, wait out fades, photograph the wall, and score every surface worst-first.",
            )
            .on_disabled_hover_text("A lab check is already running")
            .clicked()
        {
            actions.proof_sheet = true;
        }
        if !has_open_output {
            ui.label(RichText::new("open a projector first").weak().small());
        }
    });
    let Some(summary) = state.proof_summary.clone() else {
        return;
    };
    ui.add_space(4.0);
    crate::theme::card_frame().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.strong("Proof sheet");
            ui.label(RichText::new(&summary.mode).weak().small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Dismiss").clicked() {
                    actions.proof_dismiss = true;
                }
            });
        });
        if summary.sheet_image.width > 0 && summary.sheet_image.height > 0 {
            let needs_upload = state
                .proof_tex
                .as_ref()
                .is_none_or(|(p, _)| *p != summary.sheet_path);
            if needs_upload {
                let img = egui::ColorImage::from_rgba_unmultiplied(
                    [
                        summary.sheet_image.width as usize,
                        summary.sheet_image.height as usize,
                    ],
                    &summary.sheet_image.data,
                );
                let tex =
                    ui.ctx()
                        .load_texture("lumap-proof-sheet", img, egui::TextureOptions::LINEAR);
                state.proof_tex = Some((summary.sheet_path.clone(), tex));
            }
            if let Some((_, tex)) = &state.proof_tex {
                let max_w = ui.available_width().clamp(120.0, 260.0);
                let aspect =
                    summary.sheet_image.height as f32 / summary.sheet_image.width.max(1) as f32;
                ui.add(egui::Image::new((
                    tex.id(),
                    egui::vec2(max_w, (max_w * aspect).max(48.0)),
                )));
            }
        }
        for warn in &summary.warnings {
            ui.label(RichText::new(warn).small().color(crate::theme::WARNING));
        }
        for mark in summary.marks.iter().take(5) {
            ui.horizontal_wrapped(|ui| {
                let col = if mark.mark == crate::editor::lab::proof::ProofMarkKind::Ok {
                    crate::theme::SIGNAL
                } else {
                    crate::theme::LIVE
                };
                ui.label(
                    RichText::new(format!("{}: {}", mark.surface, mark.summary))
                        .small()
                        .color(col),
                );
                if let Some(fix) = &mark.fix {
                    if ui
                        .small_button("Apply fix")
                        .on_hover_text("Run this fix action now")
                        .clicked()
                    {
                        actions.proof_apply_fix = Some(fix.clone());
                    }
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(id: &str, name: &str) -> Cue {
        Cue {
            role: None,
            wait_for_go: false,
            id: id.into(),
            name: name.into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            values: std::collections::BTreeMap::new(),
        }
    }

    /// Two scenes of a made show, the first with a hit and its fall, the second with a hit,
    /// then a cue of the user's own that only happens to be called Hit.
    fn made() -> Vec<Cue> {
        vec![
            cue("show-a", "Dawn"),
            cue("show-a-hit", "Hit"),
            cue("show-a-fall", "Fall"),
            cue("show-b", "Noon"),
            cue("show-b-hit", "Hit"),
            cue("mine", "Hit"),
        ]
    }

    fn listed(rows: &[Row]) -> Vec<usize> {
        rows.iter().map(|r| r.i).collect()
    }

    #[test]
    fn hits_fold_under_their_scene_and_open_one_scene_at_a_time() {
        let cues = made();
        let folded = rows(&cues, false, &BTreeSet::new(), None);
        assert_eq!(listed(&folded), [0, 3, 5], "scenes only");
        assert_eq!(
            folded.iter().map(|r| r.hits).collect::<Vec<_>>(),
            [2, 1, 0],
            "each scene counts its own hits; a cue of the user's own is no hit"
        );
        assert!(folded.iter().all(|r| !r.open && !r.child && !r.current));

        let open: BTreeSet<String> = ["show-a".to_string()].into();
        let one = rows(&cues, false, &open, None);
        assert_eq!(listed(&one), [0, 1, 2, 3, 5], "only the open scene's hits");
        assert!(one[0].open && !one[3].open);
        assert!(one[1].child && one[2].child && !one[3].child);

        let all = rows(&cues, true, &BTreeSet::new(), None);
        assert_eq!(listed(&all), [0, 1, 2, 3, 4, 5]);
        assert!(all[0].open && all[3].open);
        assert!(all[4].child && !all[5].child);
    }

    #[test]
    fn the_scene_of_a_folded_hit_is_the_live_row() {
        let cues = made();
        let current = |rows: &[Row]| -> Vec<usize> {
            rows.iter().filter(|r| r.current).map(|r| r.i).collect()
        };
        let none = BTreeSet::new();
        assert_eq!(current(&rows(&cues, false, &none, Some(2))), [0]);
        assert_eq!(current(&rows(&cues, false, &none, Some(4))), [3]);
        assert_eq!(current(&rows(&cues, false, &none, Some(5))), [5]);
        // Listed, the hit itself is the live row.
        assert_eq!(current(&rows(&cues, true, &none, Some(2))), [2]);
        let open: BTreeSet<String> = ["show-a".to_string()].into();
        assert_eq!(current(&rows(&cues, false, &open, Some(1))), [1]);
    }

    #[test]
    fn a_hit_with_no_scene_before_it_is_listed_only_with_every_hit() {
        let cues = vec![cue("show-x-hit", "Hit"), cue("show-a", "Dawn")];
        let none = BTreeSet::new();
        let folded = rows(&cues, false, &none, Some(0));
        assert_eq!(listed(&folded), [1]);
        assert_eq!(folded[0].hits, 0);
        assert!(
            !folded[0].current,
            "the live hit is before every listed row"
        );
        let all = rows(&cues, true, &none, Some(0));
        assert_eq!(listed(&all), [0, 1]);
        assert!(!all[0].child && all[0].current);
    }

    #[test]
    fn a_cue_is_called_by_its_name_or_else_its_id() {
        assert_eq!(title(&cue("cue-2", "Finale")), "Finale");
        assert_eq!(title(&cue("cue-2", "")), "cue-2");
        assert!(is_hit(&cue("show-a-hit", "Fall")));
        assert!(!is_hit(&cue("show-a", "Dawn")));
        assert!(!is_hit(&cue("mine", "Hit")));
    }
}
