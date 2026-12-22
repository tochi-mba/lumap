//! Light on the room's own edges, in the library: the room's photo with every edge outlined,
//! and a switch for each. Pointing at a row or an outline shows the place on the photo, on the
//! canvas and, when nothing else has the wall, on the wall itself.

use super::super::super::canvas::{CanvasState, PressPreview};
use super::super::super::{Editor, Selection};
use super::super::{Actions, PanelState};
use super::content_edges_photo::EdgePhoto;
use crate::editor::scan::Kind;
use crate::editor::state::edge_glow::GlowRule;
use crate::editor::state::room_edges::{EdgeLight, EdgeNote, EdgeRow};
use crate::theme::{HOVER, INK, LINE, MUTED, RAISED, SIGNAL, TEXT};
use eframe::egui::{self, RichText, Sense, Stroke};
use lumap_core::project::EdgeLook;

/// The section's title.
pub const TITLE: &str = "Light on the room's edges";
/// What a search finds the section by, besides the edges' names.
const ABOUT: &str = "edges ledge shelf frame corner room light scanned";
/// The switch drawn on a row.
const SWITCH: egui::Vec2 = egui::vec2(30.0, 16.0);

/// What a row or an outline asked for.
enum Ask {
    Light { row: usize, on: bool },
    Look { row: usize, look: EdgeLook },
    Show { row: usize },
}

/// The edges of the room the scans found, one projector after the other: its photo, a switch
/// for each edge the scan vouches for, and behind one button each the less sure ones and the
/// places better left dark. Returns whether anything was drawn.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    panels: &PanelState,
    query: &str,
    actions: &mut Actions,
) -> bool {
    let matches = |name: &str| super::content::matches_query(query, name, ABOUT);
    let rows: Vec<EdgeRow> = editor
        .room_edges()
        .into_iter()
        .filter(|r| matches(&r.name))
        .collect();
    if (rows.is_empty() && !matches(TITLE)) || editor.project.outputs.is_empty() {
        return false;
    }
    crate::theme::section_header(ui, TITLE);
    let mut projectors: Vec<String> = rows.iter().map(|r| r.projector.clone()).collect();
    projectors.dedup();
    let mut list = List {
        rows: &rows,
        searching: !query.is_empty(),
        ask: None,
        pointed: None,
    };
    if !rows.is_empty() {
        introduce(ui, editor, &rows, &projectors);
        all_at_once(ui, editor, &rows);
    }
    // What is wrong with the edges shown comes before them, a projector without any after.
    let (first, later): (Vec<EdgeNote>, Vec<EdgeNote>) =
        all_notes(editor, panels, !rows.is_empty())
            .into_iter()
            .partition(|n| {
                rows.is_empty() || n.projector.as_ref().is_none_or(|p| projectors.contains(p))
            });
    notes(ui, editor, &first, !rows.is_empty(), actions);
    for projector in &projectors {
        if projectors.len() > 1 {
            ui.add_space(4.0);
            ui.label(RichText::new(format!("Projector {projector}")).strong());
        }
        list.projector(ui, editor, projector);
    }
    let List { ask, pointed, .. } = list;
    notes(ui, editor, &later, true, actions);
    if let Some(i) = pointed {
        let row = &rows[i];
        canvas.preview = Some(PressPreview {
            output: row.projector.clone(),
            outline: row.quad.to_vec(),
            words: row.name.clone(),
        });
        // Only while this window has the person's attention.
        if !editor.show_mode && ui.input(|i| i.focused) {
            editor.glow_at(&row.projector, row.quad);
        }
    }
    if let Some(ask) = ask {
        answer(editor, &rows, &ask);
    }
    ui.add_space(4.0);
    true
}

/// Does what was asked, and says so.
fn answer(editor: &mut Editor, rows: &[EdgeRow], ask: &Ask) {
    let did = match ask {
        Ask::Light { row, on } => {
            editor.switch_room_edge(&rows[*row].projector, &rows[*row].id, *on)
        }
        Ask::Look { row, look } => {
            editor.set_room_edge_look(&rows[*row].projector, &rows[*row].id, *look)
        }
        Ask::Show { row } => {
            if let Some(id) = rows[*row].light.surface() {
                editor.selection = Selection::Surface {
                    id: id.to_string(),
                    mask: None,
                };
                editor.extra_selected.clear();
                editor.status = format!("{id} is selected: it lights {}.", rows[*row].name);
            }
            return;
        }
    };
    if let Err(why) = did {
        editor.problem(why);
    }
}

/// What the list is, and what pointing does now.
fn introduce(ui: &mut egui::Ui, editor: &mut Editor, rows: &[EdgeRow], projectors: &[String]) {
    let good = rows.iter().filter(|r| r.sure && !r.keep_dark).count();
    let what = match good {
        0 => "No edge here is a sure one.".to_string(),
        1 => "1 edge in your room looks good lit.".to_string(),
        n => format!("{n} edges in your room look good lit."),
    };
    let open = projectors.iter().any(|p| editor.open_outputs.contains(p));
    let rule = editor.edge_glow_rule();
    let on_wall = open
        && match rule {
            GlowRule::Free => true,
            GlowRule::AskFirst => editor.edge_glow_over_ambient(),
            GlowRule::Busy => false,
        };
    let place = if on_wall {
        "on the photo and on the wall"
    } else {
        "on the photo"
    };
    let said = format!(
        "{what} Point at one to see where it is {place}. Click to light it, click again to turn \
         it off."
    );
    ui.label(RichText::new(said).weak().small());
    if open && rule == GlowRule::AskFirst {
        let mut on = editor.edge_glow_over_ambient();
        if ui
            .toggle_value(&mut on, "Show on the wall")
            .on_hover_text("The ambient scene is on the wall: the edge you point at glows over it")
            .changed()
        {
            editor.set_edge_glow_over_ambient(on);
        }
    }
}

/// All on and all off, once there are two to switch.
fn all_at_once(ui: &mut egui::Ui, editor: &mut Editor, rows: &[EdgeRow]) {
    let good = rows.iter().filter(|r| r.sure && !r.keep_dark);
    let off = good.clone().filter(|r| !r.light.is_on()).count();
    let on = rows
        .iter()
        .filter(|r| matches!(r.light, EdgeLight::On { .. }))
        .count();
    if good.count() < 2 && on < 2 {
        return;
    }
    let mut want = None;
    ui.horizontal_wrapped(|ui| {
        let all_on = ui
            .add_enabled(off > 0, egui::Button::new("All on").small())
            .on_disabled_hover_text("Every edge lumap is sure of is lit");
        all_on.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, off > 0, "All on: light every edge")
        });
        let all_off = ui
            .add_enabled(on > 0, egui::Button::new("All off").small())
            .on_disabled_hover_text("No edge is lit");
        all_off.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, on > 0, "All off: no light on the edges")
        });
        if all_on.clicked() {
            want = Some(true);
        } else if all_off.clicked() {
            want = Some(false);
        }
        if on > 0 {
            ui.label(RichText::new(format!("{on} lit")).weak().small());
        }
    });
    if let Some(on) = want {
        if let Err(why) = editor.switch_all_room_edges(on) {
            editor.problem(why);
        }
    }
}

/// Why the list may be empty or wrong.
fn all_notes(editor: &Editor, panels: &PanelState, any: bool) -> Vec<EdgeNote> {
    let mut notes = editor.room_edge_notes();
    if any && panels.moved_alert.is_some() {
        notes.push(EdgeNote {
            projector: None,
            said: "A projector or the camera has moved since the scan: light may miss the edges."
                .into(),
            scan: true,
        });
    }
    notes
}

/// Says `notes`, each with the one thing that puts it right.
fn notes(ui: &mut egui::Ui, editor: &Editor, notes: &[EdgeNote], any: bool, actions: &mut Actions) {
    for note in notes {
        ui.label(RichText::new(&note.said).weak().small());
        if !note.scan {
            continue;
        }
        let text = match &note.projector {
            None if any => "Scan the room again".to_string(),
            None => "Scan the room".to_string(),
            Some(p) if editor.scans.get(p).is_some() || editor.scans.error(p).is_some() => {
                format!("Scan {p} again")
            }
            Some(p) => format!("Scan {p}"),
        };
        let r = ui.small_button(&text);
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{text} for its edges"))
        });
        if r.clicked() {
            actions.scan = Some((Kind::Full, note.projector.clone()));
        }
    }
}

/// The list while it is drawn, and what was pointed at and asked for in it.
struct List<'a> {
    rows: &'a [EdgeRow],
    /// A search shows every match, with nothing folded away.
    searching: bool,
    ask: Option<Ask>,
    pointed: Option<usize>,
}

/// Whether the part of the list behind a button is open.
fn opened(ui: &egui::Ui, projector: &str, part: &str) -> (egui::Id, bool) {
    let id = egui::Id::NULL.with(("lumap-room-edges", projector, part));
    (id, ui.data(|d| d.get_temp(id).unwrap_or(false)))
}

impl List<'_> {
    /// One projector's photo and rows.
    fn projector(&mut self, ui: &mut egui::Ui, editor: &Editor, projector: &str) {
        let rows = self.rows;
        let pick = |want: fn(&EdgeRow) -> bool| -> Vec<usize> {
            (0..rows.len())
                .filter(|&i| rows[i].projector == projector && want(&rows[i]))
                .collect()
        };
        let sure = pick(|r| r.sure && !r.keep_dark);
        let unsure = pick(|r| !r.sure && !r.keep_dark);
        let dark = pick(|r| r.keep_dark);
        let (unsure_id, unsure_open) = opened(ui, projector, "unsure");
        let (dark_id, dark_open) = opened(ui, projector, "dark");
        let (unsure_open, dark_open) = (unsure_open || self.searching, dark_open || self.searching);
        // The photo shows what the list shows, and every light that is on.
        let listed: Vec<usize> = pick(|_| true)
            .into_iter()
            .filter(|&i| match &rows[i] {
                r if r.light.is_on() => true,
                r if r.keep_dark => dark_open,
                r => r.sure || unsure_open,
            })
            .collect();
        let on_photo: Vec<&EdgeRow> = listed.iter().map(|&i| &rows[i]).collect();
        let photo = editor
            .scans
            .get(projector)
            .map(|scan| EdgePhoto::show(ui, &scan, &on_photo));
        let from_photo = photo.as_ref().and_then(|p| p.pointed).map(|k| listed[k]);
        if photo.as_ref().is_some_and(|p| p.clicked) {
            self.ask = from_photo.map(|i| press(i, &rows[i]));
        }
        let before = self.pointed.take();
        self.pointed = from_photo;
        ui.add_space(2.0);
        self.part(ui, &sure, from_photo);
        if !unsure.is_empty() {
            let what = match unsure.len() {
                1 => "1 more lumap is less sure of".to_string(),
                n => format!("{n} more lumap is less sure of"),
            };
            self.fold(ui, &what, unsure_id, unsure_open, &unsure);
            if unsure_open {
                self.part(ui, &unsure, from_photo);
            }
        }
        if !dark.is_empty() {
            let what = match dark.len() {
                1 => "1 place better left dark".to_string(),
                n => format!("{n} places better left dark"),
            };
            self.fold(ui, &what, dark_id, dark_open, &dark);
            if dark_open {
                let why = "Cables or clutter: light looks messy here. You can light it anyway.";
                ui.label(RichText::new(why).weak().small());
                self.part(ui, &dark, from_photo);
            }
        }
        if let Some(photo) = photo {
            let k = self
                .pointed
                .and_then(|i| listed.iter().position(|&l| l == i));
            photo.outline(&on_photo, k);
        }
        self.pointed = self.pointed.or(before);
    }

    /// Some of the rows, one under the other.
    fn part(&mut self, ui: &mut egui::Ui, part: &[usize], from_photo: Option<usize>) {
        for &i in part {
            if one_row(ui, i, &self.rows[i], from_photo == Some(i), &mut self.ask) {
                self.pointed = Some(i);
            }
        }
    }

    /// The button that shows or hides a part of the list.
    fn fold(&self, ui: &mut egui::Ui, what: &str, id: egui::Id, open: bool, part: &[usize]) {
        if self.searching {
            return;
        }
        let on = |i: &&usize| self.rows[**i].light.is_on();
        let mut text = format!("{} {what}", if open { "Hide" } else { "Show" });
        match part.iter().filter(on).count() {
            lit if lit > 0 && !open => text = format!("{text} ({lit} lit)"),
            _ => {}
        }
        let projector = part
            .first()
            .map_or("", |&i| self.rows[i].projector.as_str());
        let r = ui.add(egui::Button::new(RichText::new(&text).small()).wrap());
        r.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{text}, {projector}"))
        });
        if r.clicked() {
            ui.data_mut(|d| d.insert_temp(id, !open));
        }
    }
}

/// What a click on the row or the outline of edge `i` asks for.
fn press(i: usize, row: &EdgeRow) -> Ask {
    match row.light {
        EdgeLight::Covered { .. } => Ask::Show { row: i },
        EdgeLight::On { .. } => Ask::Light { row: i, on: false },
        EdgeLight::Off | EdgeLight::Kept { .. } => Ask::Light { row: i, on: true },
    }
}

/// The second line of a row, when it is not the light's look.
fn second_line(row: &EdgeRow) -> String {
    match &row.light {
        EdgeLight::Covered { surface } => format!("Already lit by {surface}, which you made"),
        EdgeLight::Kept { surface } => {
            format!("{surface} is kept in Layers: on shows it again")
        }
        _ => row.why.trim_end_matches('.').to_string(),
    }
}

/// One edge: its name, what is on it, and a switch. The whole row is the switch, so it is easy
/// to hit and reached with Tab. Returns whether it is pointed at, by pointer or keyboard.
fn one_row(
    ui: &mut egui::Ui,
    i: usize,
    row: &EdgeRow,
    from_photo: bool,
    ask: &mut Option<Ask>,
) -> bool {
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::TextStyle::Small.resolve(ui.style());
    let round = crate::theme::TOKENS.radius_sm;
    let lit = row.light.is_on();
    let yours = matches!(row.light, EdgeLight::Covered { .. });
    let word = match (yours, lit) {
        (true, _) => "Yours",
        (_, true) => "On",
        _ => "Off",
    };
    let pad = egui::vec2(8.0, 5.0);
    let width = ui.available_width();
    let (word_w, line) = ui.fonts_mut(|f| {
        let yours = f.layout_no_wrap("Yours".into(), small.clone(), TEXT);
        (yours.size().x, f.row_height(&small))
    });
    let text_w = (width - 2.0 * pad.x - SWITCH.x - word_w - 14.0).max(70.0);
    let (name, under) = ui.fonts_mut(|f| {
        (
            f.layout(row.name.clone(), body, TEXT, text_w),
            f.layout(second_line(row), small.clone(), MUTED, text_w),
        )
    });
    let look = match &row.light {
        EdgeLight::On { look, changed, .. } => Some((*look, *changed)),
        _ => None,
    };
    // A lit row is as tall as it was dark, so nothing moves under the pointer.
    let low = under.size().y.max(line + 4.0);
    let height = pad.y * 2.0 + name.size().y + 2.0 + low;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let pointing = ui.rect_contains_pointer(rect) || r.has_focus();
    let painter = ui.painter_at(rect.expand(1.0));
    if pointing || from_photo {
        painter.rect_filled(rect, round, HOVER);
    } else if lit {
        painter.rect_filled(rect, round, RAISED);
    }
    if r.has_focus() {
        let ring = Stroke::new(1.5, SIGNAL);
        painter.rect_stroke(rect, round, ring, egui::StrokeKind::Inside);
    }
    let at = rect.min + pad;
    let below = at.y + name.size().y + 2.0;
    painter.galley(at, name, TEXT);
    if look.is_none() {
        painter.galley(egui::pos2(at.x, below), under, MUTED);
    }
    let middle = rect.center().y;
    let mut word_at = rect.right() - pad.x;
    if !yours {
        let centre = egui::pos2(word_at - SWITCH.x / 2.0, middle);
        paint_switch(&painter, egui::Rect::from_center_size(centre, SWITCH), lit);
        word_at -= SWITCH.x + 6.0;
    }
    painter.text(
        egui::pos2(word_at, middle),
        egui::Align2::RIGHT_CENTER,
        word,
        small,
        if lit { SIGNAL } else { MUTED },
    );
    r.widget_info(|| {
        if let EdgeLight::Covered { surface } = &row.light {
            let name = format!("Select {surface}, which lights {}", row.name);
            egui::WidgetInfo::labeled(egui::Role::Button, true, name)
        } else {
            let name = format!("Light on {}", row.name);
            egui::WidgetInfo::selected(egui::Role::Switch, true, lit, name)
        }
    });
    if r.clicked() {
        *ask = Some(press(i, row));
    }
    if let Some((look, changed)) = look {
        let place = egui::Rect::from_min_size(egui::pos2(at.x, below), egui::vec2(text_w, low));
        if let Some(look) = look_menu(ui, place, row, look) {
            *ask = Some(Ask::Look { row: i, look });
        }
        if changed {
            r.on_hover_text("You changed this light. Off hides it in Layers; nothing is deleted.");
        }
    }
    pointing
}

/// A switch, drawn: the knob to the right on the signal colour while it is on.
fn paint_switch(painter: &egui::Painter, rect: egui::Rect, on: bool) {
    let round = rect.height() / 2.0;
    let (track, edge, knob, x) = if on {
        (SIGNAL, SIGNAL, INK, rect.right() - round)
    } else {
        (INK, LINE, MUTED, rect.left() + round)
    };
    let line = Stroke::new(1.0, edge);
    painter.rect(rect, round, track, line, egui::StrokeKind::Inside);
    painter.circle_filled(egui::pos2(x, rect.center().y), round - 3.5, knob);
}

/// The look the light has, in the row's second line, with the others behind it.
fn look_menu(
    ui: &mut egui::Ui,
    place: egui::Rect,
    row: &EdgeRow,
    look: Option<EdgeLook>,
) -> Option<EdgeLook> {
    let mut picked = None;
    let mut inside = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("room-edge-look", &row.projector, &row.id))
            .max_rect(place)
            .layout(egui::Layout::left_to_right(egui::Align::Min)),
    );
    inside.spacing_mut().button_padding = egui::vec2(4.0, 1.0);
    inside.spacing_mut().interact_size.y = 0.0;
    let text = look.map_or("Your own content", EdgeLook::label);
    let button = egui::Button::new(RichText::new(text).small()).truncate();
    let (r, _) = egui::containers::menu::MenuButton::from_button(button).ui(&mut inside, |ui| {
        for l in EdgeLook::ALL {
            if ui.selectable_label(look == Some(l), l.label()).clicked() {
                picked = Some(l);
                ui.close();
            }
        }
    });
    r.widget_info(|| {
        let name = format!("Look of the light on {}: {text}", row.name);
        egui::WidgetInfo::labeled(egui::Role::Button, true, name)
    });
    picked.filter(|l| look != Some(*l))
}

/// What of a surface decides whether text reads on it: when this is the same, so is the answer.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct SurfaceShown {
    id: String,
    output: String,
    source: String,
    visible: bool,
    warp: lumap_core::warp::WarpKind,
    masks: Vec<lumap_core::mask::Mask>,
}

impl SurfaceShown {
    pub(super) fn of(s: &lumap_core::project::Surface) -> Self {
        Self {
            id: s.id.clone(),
            output: s.output.clone(),
            source: s.source.clone(),
            visible: s.visible,
            warp: s.warp.clone(),
            masks: s.masks.clone(),
        }
    }
}

/// Cached Step 3 hint highlighting the cleanest scanned surface for text or a clock widget.
pub(super) fn best_text_hint(ui: &mut egui::Ui, editor: &mut Editor) {
    #[derive(Clone)]
    struct CachedBest {
        scan_ptrs: Vec<(String, usize)>,
        surface_sig: Vec<SurfaceShown>,
        best: Option<crate::editor::scan::surface::TextRank>,
    }

    if editor.project.surfaces.is_empty() {
        return;
    }
    let scan_ptrs: Vec<(String, usize)> = editor
        .scans
        .ready()
        .into_iter()
        .map(|s| (s.projector.clone(), std::sync::Arc::as_ptr(&s) as usize))
        .collect();
    if scan_ptrs.is_empty() {
        return;
    }
    let surface_sig: Vec<_> = editor
        .project
        .surfaces
        .iter()
        .map(SurfaceShown::of)
        .collect();
    let cache_id = egui::Id::NULL.with("lumap-best-text-rank-cache");
    let cached = ui.ctx().data(|d| d.get_temp::<CachedBest>(cache_id));
    let best = match cached {
        Some(hit) if hit.scan_ptrs == scan_ptrs && hit.surface_sig == surface_sig => hit.best,
        // A corner is being dragged: the answer waits until it is let go.
        Some(hit) if ui.input(|i| i.pointer.any_down()) => hit.best,
        _ => {
            let ranked = crate::editor::scan::surface::rank_surfaces_for_text(
                &editor.scans,
                &editor.project.surfaces,
            );
            let best = ranked
                .into_iter()
                .find(|r| r.fits && !r.washed && r.score >= 0.45);
            ui.ctx().data_mut(|d| {
                d.insert_temp(
                    cache_id,
                    CachedBest {
                        scan_ptrs,
                        surface_sig,
                        best: best.clone(),
                    },
                );
            });
            best
        }
    };
    let Some(best) = best else {
        return;
    };
    let selected_already = matches!(
        &editor.selection,
        Selection::Surface { id, .. } if id == &best.surface_id
    );
    let label = format!("Best for clock/text: {}", best.surface_id);
    let color = if selected_already { SIGNAL } else { MUTED };
    if ui
        .add_sized(
            [ui.available_width(), crate::theme::TARGET],
            egui::Button::new(RichText::new(label).color(color).small())
                .truncate()
                .frame(false),
        )
        .on_hover_text(format!(
            "{}: {}. Click to select it for a clock, lyrics or labels.",
            best.surface_id, best.reason
        ))
        .clicked()
    {
        editor.selection = Selection::Surface {
            id: best.surface_id,
            mask: None,
        };
        editor.extra_selected.clear();
    }
}

pub(super) fn warning_for_cached(
    ctx: &egui::Context,
    editor: &Editor,
    id: &str,
) -> Option<(String, String)> {
    #[derive(Clone)]
    struct CachedWarn {
        scan_ptr: usize,
        output: String,
        warp: lumap_core::warp::WarpKind,
        value: Option<(String, String)>,
    }
    let surface = editor.project.surface(id)?;
    let scan = editor.scans.get(&surface.output)?;
    let scan_ptr = std::sync::Arc::as_ptr(&scan) as usize;
    let cache_id = egui::Id::NULL.with(("lumap-content-warn-cache", id));
    if let Some(hit) = ctx.data(|d| d.get_temp::<CachedWarn>(cache_id)) {
        if hit.scan_ptr == scan_ptr && hit.output == surface.output && hit.warp == surface.warp {
            return hit.value;
        }
    }
    let value = crate::editor::scan::surface::seen(&scan, surface).and_then(|seen| {
        let text = seen.warning(id)?;
        let more = seen
            .say(id)
            .or_else(|| seen.troubles.first().map(|t| t.text.clone()))
            .unwrap_or_default();
        Some((text, more))
    });
    ctx.data_mut(|d| {
        d.insert_temp(
            cache_id,
            CachedWarn {
                scan_ptr,
                output: surface.output.clone(),
                warp: surface.warp.clone(),
                value: value.clone(),
            },
        )
    });
    value
}

fn warn_button(ui: &mut egui::Ui, id: &str, text: &str, more: &str) -> bool {
    ui.add(egui::Button::new(RichText::new(text).color(crate::theme::LIVE).small()).frame(false))
        .on_hover_text(format!("{more}\n\nClick to select {id}"))
        .clicked()
}

pub(super) fn warnings_summary(ui: &mut egui::Ui, editor: &mut Editor, ids: &[String]) {
    let warnings: Vec<(String, String, String)> = ids
        .iter()
        .filter_map(|id| warning_for_cached(ui.ctx(), editor, id).map(|(t, m)| (id.clone(), t, m)))
        .collect();
    let mut select = None;
    if warnings.len() == 1 {
        let (id, text, more) = &warnings[0];
        if warn_button(ui, id, text, more) {
            select = Some(id.clone());
        }
    } else if warnings.len() > 1 {
        let hdr = RichText::new(format!("{} surface scan warnings", warnings.len()))
            .color(crate::theme::LIVE)
            .small();
        egui::CollapsingHeader::new(hdr)
            .id_salt("content-scan-warnings")
            .default_open(false)
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("content-scan-warnings-scroll")
                    .max_height(130.0)
                    .show(ui, |ui| {
                        for (id, text, more) in &warnings {
                            if warn_button(ui, id, text, more) {
                                select = Some(id.clone());
                            }
                        }
                    });
            });
    }
    if let Some(id) = select {
        editor.selection = Selection::Surface { id, mask: None };
        editor.extra_selected.clear();
    }
}

/// Renders the library category filter pills.
pub(super) fn filters(ui: &mut egui::Ui, filter: &mut super::content::Filter) {
    use super::content::Filter;
    ui.horizontal_wrapped(|ui| {
        for (which, text) in [
            (Filter::All, "All"),
            (Filter::Looks, "Looks"),
            (Filter::Widgets, "Widgets"),
            (Filter::RoomEffects, "Room FX"),
            (Filter::Creatures3d, "Creatures & 3D"),
            (Filter::Media, "Project Media"),
            (Filter::Light, "Light"),
            (Filter::SetUp, "Set up"),
        ] {
            if crate::theme::choice(ui, *filter == which, text).clicked() {
                *filter = which;
            }
        }
    });
}

/// Renders the All view's `"More looks"` / `"Fewer looks"` toggle button.
pub(super) fn more_looks_toggle(ui: &mut egui::Ui, more: &mut bool, n: usize, names: &str) {
    let (label, hint) = if *more {
        (
            super::content::FEWER_LOOKS,
            "Only the first category, as the library opens".to_string(),
        )
    } else {
        (
            super::content::MORE_LOOKS,
            format!("{n} more looks: {names}"),
        )
    };
    if ui.button(label).on_hover_text(hint).clicked() {
        *more = !*more;
    }
    ui.add_space(6.0);
}

/// Renders the small `"one surface"` or `"whole projector"` scope tag on a library tile.
pub(super) fn draw_scope_tag(ui: &egui::Ui, r: &egui::Response, tag: &str) {
    if !ui.is_rect_visible(r.rect) {
        return;
    }
    let painter = ui.painter_at(r.rect);
    let font = egui::FontId::proportional(9.5);
    let galley = painter.layout_no_wrap(tag.to_string(), font, MUTED);
    let pad = egui::vec2(5.0, 2.0);
    let pill =
        egui::Rect::from_min_size(r.rect.min + egui::vec2(6.0, 6.0), galley.size() + pad * 2.0);
    painter.rect_filled(
        pill,
        egui::CornerRadius::same(4),
        egui::Color32::from_black_alpha(195),
    );
    painter.galley(pill.min + pad, galley, MUTED);
}

/// Paints the drawing webcam preview, dimming and reporting frame age when stale/frozen.
pub(super) fn paint_camera_preview_with_stale_age(
    ui: &mut egui::Ui,
    texture: &egui::TextureHandle,
    stale_secs: Option<u64>,
    desk_seen: Option<&lumap_session::vision::Seen>,
) {
    let size = texture.size_vec2();
    let width = ui.available_width().min(300.0);
    let height = width * size.y / size.x.max(1.0);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
    let tint = stale_secs.map_or(egui::Color32::WHITE, |_| egui::Color32::from_gray(70));
    ui.painter().image(
        texture.id(),
        rect,
        egui::Rect::from_min_max(egui::pos2(1.0, 0.0), egui::pos2(0.0, 1.0)),
        tint,
    );
    if let Some(secs) = stale_secs {
        let msg = format!("This picture is {secs} s old");
        let font = egui::TextStyle::Body.resolve(ui.style());
        let text_w = (rect.width() - 12.0).max(1.0);
        let galley = ui.painter().layout(msg.clone(), font, TEXT, text_w);
        let at = rect.center() - galley.size() / 2.0;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(at, galley.size()).expand(6.0),
            4.0,
            INK.gamma_multiply(0.85),
        );
        ui.painter().galley(at, galley, TEXT);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &msg));
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_description("Drawing webcam preview, not live");
        });
        return;
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Image, true, "Drawing webcam preview")
    });
    if let Some(seen) = desk_seen {
        let (cw, ch) = (f64::from(seen.size.0.max(1)), f64::from(seen.size.1.max(1)));
        for hand in &seen.hands {
            let p = lumap_vision::gestures::pinch_point(hand);
            let at = egui::pos2(
                rect.right() - (p.x / cw) as f32 * rect.width(),
                rect.top() + (p.y / ch) as f32 * rect.height(),
            );
            ui.painter().circle_filled(at, 7.0, SIGNAL);
            ui.painter()
                .circle_stroke(at, 10.0, Stroke::new(2.0, egui::Color32::WHITE));
        }
    }
}
