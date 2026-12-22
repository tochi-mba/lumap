//! Guided 1-camera walkaround controls and live interactive 3D room preview UI (`one-camera-walkaround`).

use super::super::super::camera::CameraHub;
use super::super::super::scan::room3d::{self, Room3d, RoomJob};
use super::super::super::scan::walkaround::{
    detect_spot_change, NextPoseSuggestion, SpotChange, WalkaroundSpot, WalkaroundState,
};
use super::super::super::scan::{walkaround_store, Kind, ScanData};
use super::super::super::Editor;
use super::super::shell::Workspace;
use super::super::{missing, Actions, PanelState};
use eframe::egui::{self, Color32, RichText, Stroke};
use lumap_vision::next_place;
use lumap_vision::stereo_pose::StereoRoom;
use lumap_vision::walkaround::Verdict;
use lumap_vision::walkaround_sample::{self, ScanView, SpotSample, Unplaced};
use lumap_vision::Gray;
use std::sync::Arc;

/// What the camera sees from where it stands now, and the wall's map from there when its
/// picture matches a scan's own photo (see [`walkaround_sample`]). A spot is never handed
/// another place's map or a made-up one: a camera that has moved gets its photo and no map.
fn active_camera(editor: &Editor, hub: &mut CameraHub) -> Option<String> {
    let chosen = editor.project.camera.main_camera();
    if chosen.is_empty() {
        hub.devices().first().map(|d| d.name.clone())
    } else {
        Some(chosen)
    }
}

fn sample_spot_frames(editor: &Editor, hub: &mut CameraHub) -> SpotSample {
    let device = active_camera(editor, hub);
    let live = device
        .and_then(|dev| hub.latest(&dev, std::time::Instant::now()))
        .map(|frame| Gray::from_rgba(&super::super::super::camera::to_rgba(&frame)));
    let scans = editor.scans.ready();
    // The scan the camera stands in, if any: the first whose photo the picture matches.
    let mut unplaced = None;
    for scan in &scans {
        let view = ScanView {
            white: &scan.white,
            black: &scan.black,
            corr: &scan.corr,
        };
        let spot = walkaround_sample::sample(live.as_ref(), Some(view));
        if spot.unplaced.is_none() {
            return spot;
        }
        if unplaced.is_none() {
            unplaced = Some(spot);
        }
    }
    unplaced.unwrap_or_else(|| walkaround_sample::sample(live.as_ref(), None))
}

/// Button label for saving the camera's current spot.
const TAKE_PHOTO: &str = "Take photo from here";
/// The button that ends a test of the spot the camera stands in.
const STOP_TEST: &str = "Stop the test";

/// Renders an accessible status line readable by screen readers.
fn status_line(ui: &mut egui::Ui, text: &str) {
    let resp = ui.add(egui::Label::new(RichText::new(text).weak().small()).wrap());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
}

/// Renders the Walkaround controls and the top-down room map inside Setup.
pub fn section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    hub: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let from = ui.separator();
    if std::mem::take(&mut state.walk_depth.bring) {
        // Sent here by the scan's results: it is far down the card.
        from.scroll_to_me(Some(egui::Align::Min));
    }
    egui::CollapsingHeader::new("Walk around the room (one camera)")
        .default_open(true)
        .show(ui, |ui| {
            let wk = &mut state.walkaround;
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "One look is often enough, and the scan says when it was not. Turn this on \
                         to add looks from other places in the room with the same camera.",
                    )
                    .weak()
                    .small(),
                )
                .wrap(),
            );
            ui.checkbox(&mut wk.enabled, "Use walkaround")
                .on_hover_text(
                    "Turn on to photograph the wall from several places with the same camera.",
                );
            if !wk.enabled {
                return;
            }
            if let Some(dev) = active_camera(editor, hub) {
                let _ = hub.ensure(&dev, std::time::Instant::now());
            }
            open_spots(editor, wk, &mut state.walk_depth);
            if !spot_list_rows(ui, editor, wk, &mut state.walk_depth) {
                return;
            }
            capture_row(ui, editor, hub, wk, actions);
            scan_here_row(ui, wk, actions);
            if !wk.status.is_empty() {
                status_line(ui, &wk.status);
            }
            check_result(ui, wk);
            for line in &wk.fused {
                ui.add(egui::Label::new(RichText::new(line).weak().small()).wrap());
            }
            next_step(ui, wk);
            seat_row(ui, editor, wk);
            let depth = room_depth(editor, wk, &mut state.walk_depth);
            if depth == Room3d::Working {
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
            }
            draw_3d_preview(ui, wk);
            status_line(ui, &depth.says());
            legend(ui);
        });
}

/// Starts the walk with the show's saved spots, when another show's are still there.
fn open_spots(editor: &Editor, wk: &mut WalkaroundState, depth: &mut WalkDepth) {
    let current = editor.path.as_ref().map(|_| spots_folder(editor));
    if wk.loaded != current {
        *wk = WalkaroundState::default();
        wk.enabled = true;
        *depth = WalkDepth::default();
        load_saved(editor, wk);
    }
}

/// Goes on from a finished scan: the walk opens with that scan as a look of its own, and
/// `place` as the next one.
pub(super) fn go_on_from(
    editor: &Editor,
    state: &mut PanelState,
    scan: &ScanData,
    place: &next_place::Place,
) {
    let wk = &mut state.walkaround;
    wk.enabled = true;
    open_spots(editor, wk, &mut state.walk_depth);
    let known = wk
        .spots
        .iter()
        .any(|s| s.coverage > 0.0 && s.white.data == scan.white.data);
    if !known {
        let index = free_index(wk);
        let read = scan.corr.proj.iter().filter(|p| p[0].is_finite()).count();
        wk.record_spot(WalkaroundSpot {
            id: format!("spot-{index}"),
            label: spot_label(index),
            azimuth_deg: next_place::stood_at(&scan.corr),
            is_seat: false,
            lag_ms: 0,
            lift_levels: scan.stats.mean_contrast,
            corr: scan.corr.clone(),
            white: scan.white.clone(),
            black: scan.black.clone(),
            coverage: read as f64 / scan.corr.proj.len().max(1) as f64,
        });
        save_spots(editor, wk);
    }
    let next = NextPoseSuggestion {
        azimuth_deg: place.angle,
        label: place.go(),
        reason: format!("That brings {} into view.", place.brings),
        needed: true,
    };
    wk.preview.rebuild_from_spots(&wk.spots, &next);
    wk.next_pose = Some(next);
    wk.status = format!("Your scan is the first look. Go there, then press {TAKE_PHOTO}.");
    state.walk_depth.bring = true;
    state.workspace = Workspace::Rig;
}

/// The first number no spot has, in the show or on disk.
fn free_index(wk: &WalkaroundState) -> usize {
    let taken = |index: usize| {
        let id = format!("spot-{index}");
        let on_disk = wk.loaded.as_ref().is_some_and(|d| d.join(&id).exists());
        on_disk || wk.spots.iter().any(|s| s.id == id)
    };
    let mut index = wk.spots.len() + 1;
    while taken(index) {
        index += 1;
    }
    index
}

/// Lists saved walkaround spots and handles mapping or removing one.
/// Returns `false` when removing a spot failed and the panel should stop early.
fn spot_list_rows(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    wk: &mut WalkaroundState,
    walk_depth: &mut WalkDepth,
) -> bool {
    let mut remove = None;
    for spot in &wk.spots {
        ui.horizontal_wrapped(|ui| {
            ui.label(&spot.label);
            if spot.coverage > 0.0 {
                ui.label(
                    RichText::new(format!("{:.0}% seen", spot.coverage * 100.0))
                        .weak()
                        .small(),
                );
                if spot.azimuth_deg.is_none() {
                    ui.label(RichText::new("not on the room map").weak().small())
                        .on_hover_text(
                            "lumap reads where the camera stood off the slant of the wall in \
                             its picture. From here it could not tell.",
                        );
                }
            } else if crate::theme::named(
                ui.small_button("Map this spot"),
                &format!("Map {}", spot.label),
            )
            .clicked()
            {
                wk.pending_scan = Some((spot.id.clone(), 0));
            }
            if crate::theme::named(
                crate::theme::danger_button_small(ui, "Remove"),
                &format!("Remove {}", spot.label),
            )
            .clicked()
            {
                remove = Some(spot.id.clone());
            }
        });
    }
    if let Some(id) = remove {
        if let Some(dir) = &wk.loaded {
            if let Err(error) = walkaround_store::remove(dir, &id) {
                wk.status = error;
                return false;
            }
        }
        let was_seat = wk
            .spots
            .iter()
            .find(|s| s.id == id)
            .is_some_and(|s| s.is_seat);
        wk.spots.retain(|s| s.id != id);
        if was_seat {
            editor.remove_viewpoint(&id);
            if wk.preview.active_seat.as_deref() == Some(id.as_str()) {
                wk.preview.active_seat = None;
            }
        }
        if wk
            .pending_scan
            .as_ref()
            .is_some_and(|(want, _)| want == &id)
        {
            wk.pending_scan = None;
        }
        wk.refresh();
        *walk_depth = WalkDepth::default();
        wk.status = format!("Removed {}.", id.replace('-', " "));
    }
    true
}

/// The room's depth as two walkaround spots saw it.
#[derive(Default)]
pub struct WalkDepth {
    /// The spots it is of, and how much of the wall each read: a spot scanned again is another.
    of: Option<[(String, u64); 2]>,
    job: RoomJob,
    /// The walk is to come into view: a scan's results sent somebody here.
    bring: bool,
    /// The room the map is drawn from now.
    drawn: Option<Arc<StereoRoom>>,
}

/// Gives the room map its depth: from two cameras that scanned together, or else from the two
/// mapped spots furthest apart. Says what is known of it.
fn room_depth(editor: &Editor, wk: &mut WalkaroundState, kept: &mut WalkDepth) -> Room3d {
    let mut said = Room3d::OneView;
    for room in editor.scans.ready().iter().map(ScanData::room3d) {
        if said == Room3d::OneView || matches!(room, Room3d::Known(_)) {
            said = room;
        }
    }
    if !matches!(said, Room3d::Known(_) | Room3d::Working) {
        if let Some((a, b)) = wk.widest_pair() {
            let of = [a, b].map(|s| (s.id.clone(), s.coverage.to_bits()));
            if kept.of.as_ref() != Some(&of) {
                let (a, b) = (a.corr.clone(), b.corr.clone());
                kept.of = Some(of);
                kept.job = RoomJob::start(move || room3d::from_maps(&a, &b));
            }
            said = kept.job.answer();
        }
    }
    let room = match &said {
        Room3d::Known(room) => Some(room),
        _ => None,
    };
    if room.map(Arc::as_ptr) != kept.drawn.as_ref().map(Arc::as_ptr) {
        let relief = room.and_then(|r| r.relief());
        let across = room.map_or(0, |r| r.cloud.width as usize);
        wk.set_depth(relief.as_deref(), across);
        kept.drawn = room.cloned();
    }
    said
}

/// Extra-view count, then the two capture buttons.
fn capture_row(
    ui: &mut egui::Ui,
    editor: &Editor,
    hub: &mut CameraHub,
    wk: &mut WalkaroundState,
    actions: &mut Actions,
) {
    let done = wk.spots.iter().filter(|s| s.coverage > 0.0).count();
    let progress = match done {
        0 => "No extra views yet".to_string(),
        1 => "1 extra view saved".to_string(),
        n => format!("{n} extra views saved"),
    };
    ui.label(RichText::new(progress).strong());
    if let Some(testing) = &wk.testing {
        status_line(ui, testing);
        if ui
            .button(STOP_TEST)
            .on_hover_text("Gives the projector back. Nothing is saved.")
            .clicked()
        {
            actions.spot_test = Some(false);
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(100));
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if crate::theme::named(
            ui.button("Test this spot").on_hover_text(
                "The projector lights up for a moment. lumap measures whether the camera sees \
                 all of its light, sharp and steady, and something the earlier looks did not. \
                 Nothing is saved.",
            ),
            "Test this spot",
        )
        .clicked()
        {
            actions.spot_test = Some(true);
        }
        if crate::theme::named(
            crate::theme::primary_button(ui, TAKE_PHOTO)
                .on_hover_text("Saves what the camera sees from where it stands now."),
            TAKE_PHOTO,
        )
        .clicked()
        {
            take_photo(editor, hub, wk);
        }
    });
}

/// Keeps what the camera sees from where it stands as a new spot, or says why it cannot.
fn take_photo(editor: &Editor, hub: &mut CameraHub, wk: &mut WalkaroundState) {
    wk.last_check = None;
    let seen = sample_spot_frames(editor, hub);
    if seen.white.width == 0 || seen.white.height == 0 || seen.unplaced == Some(Unplaced::NoPicture)
    {
        wk.status = Unplaced::NoPicture.says().into();
        return;
    }
    let idx = free_index(wk);
    let why = seen.unplaced;
    // Where it stands is read off its map of the wall. A photo with no map does not say.
    let angle = (seen.coverage > 0.0)
        .then(|| next_place::stood_at(&seen.corr))
        .flatten();
    let spot = WalkaroundSpot {
        id: format!("spot-{idx}"),
        label: spot_label(idx),
        azimuth_deg: angle,
        is_seat: false,
        lag_ms: 0,
        lift_levels: 0.0,
        corr: seen.corr,
        white: seen.white,
        black: seen.black,
        coverage: seen.coverage,
    };
    let change = wk
        .spots
        .last()
        .filter(|last| last.white.width > 0 && spot.white.width > 0)
        .map(|last| detect_spot_change(&last.white, &spot.white));
    if matches!(change, Some(SpotChange::SameSpot)) {
        wk.status = "The camera has not moved since the last photo: carry it to the next spot \
                     first."
            .into();
        return;
    }
    let id = spot.id.clone();
    wk.record_spot(spot);
    if let Some(SpotChange::Bumped(_)) = change {
        wk.status = "The camera has hardly moved since the last photo. A few steps further \
                     makes a better second view."
            .into();
    }
    if let Some(why) = why {
        // The spot is on the map, but it knows nothing of the wall: say why.
        wk.status = why.says().into();
        if why != Unplaced::NoPicture {
            wk.pending_scan = Some((id, 0));
        }
    }
    save_spots(editor, wk);
}

/// Where a show's walkaround spots are kept: beside its scans, or where its file names them.
fn spots_folder(editor: &Editor) -> std::path::PathBuf {
    editor.walkaround_dir()
}

/// Saves the spots with the show's scans; says so when that fails. An unsaved show keeps them
/// in memory: its first save saves them too.
pub(crate) fn save_spots(editor: &Editor, wk: &mut WalkaroundState) {
    if editor.path.is_none()
        || wk
            .loaded
            .as_ref()
            .is_some_and(|d| *d != spots_folder(editor))
    {
        return;
    }
    wk.loaded = Some(spots_folder(editor));
    if let Err(e) = walkaround_store::save(&spots_folder(editor), &wk.spots) {
        wk.status = format!("Could not save the photo spots: {e}");
    }
}

/// Loads a saved show's spots once. An unsaved show starts with none.
fn load_saved(editor: &Editor, wk: &mut WalkaroundState) {
    if editor.path.is_none() {
        return;
    }
    let dir = spots_folder(editor);
    if wk.loaded.as_ref() == Some(&dir) {
        return;
    }
    let spots = walkaround_store::load(&dir);
    wk.loaded = Some(dir);
    if !spots.is_empty() && wk.spots.is_empty() {
        wk.spots = spots;
        wk.refresh();
    }
}

/// Offers a scan from where the camera stands, for a spot that has no map of the wall.
fn scan_here_row(ui: &mut egui::Ui, wk: &mut WalkaroundState, actions: &mut Actions) {
    let Some((id, asked)) = wk.pending_scan.clone() else {
        return;
    };
    if asked > 0 {
        ui.label(
            RichText::new(format!(
                "Waiting for the scan from {}...",
                id.replace('-', " ")
            ))
            .weak()
            .small(),
        );
        return;
    }
    ui.horizontal_wrapped(|ui| {
        let button_label = if wk.status.contains("was stopped") {
            "Try again"
        } else {
            "Scan from this spot"
        };
        if crate::theme::primary_button(ui, button_label)
            .on_hover_text(
                "Scans the room with the camera where it stands now: the photo spot gets its own map of the wall",
            )
            .clicked()
        {
            actions.scan_spot = Some(id.clone());
            actions.scan = Some((Kind::Full, None));
        }
        if ui.small_button("Not now").clicked() {
            wk.pending_scan = None;
        }
    });
}

fn spot_label(idx: usize) -> String {
    format!("Spot {idx}")
}

/// The result of "Test this spot" in plain words.
fn check_result(ui: &mut egui::Ui, wk: &WalkaroundState) {
    let Some(chk) = &wk.last_check else {
        return;
    };
    let (icon, col) = if chk.verdict == Verdict::Good {
        (crate::theme::icons::Icon::Check, crate::theme::SIGNAL)
    } else {
        (crate::theme::icons::Icon::Warning, crate::theme::TEXT)
    };
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        crate::theme::icons::paint_icon(ui.painter(), rect, icon, col);
        ui.colored_label(col, chk.head());
    });
    for line in &chk.lines {
        ui.add(egui::Label::new(RichText::new(line).small()).wrap());
    }
    ui.add(
        egui::Label::new(
            RichText::new("That was measured where the camera stood. Test again after moving it.")
                .weak()
                .small(),
        )
        .wrap(),
    );
}

/// Where to stand next, and why.
fn next_step(ui: &mut egui::Ui, wk: &WalkaroundState) {
    if let Some(next) = &wk.next_pose {
        let head = if next.needed {
            RichText::new(format!("Next: {}.", next.label)).color(crate::theme::SIGNAL)
        } else {
            RichText::new(format!("{}.", next.label))
        };
        ui.add(egui::Label::new(head).wrap());
        ui.add(egui::Label::new(RichText::new(&next.reason).weak().small()).wrap());
    } else if wk.spots.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Start in front of the wall: aim the camera at it and press {TAKE_PHOTO}."
                ))
                .weak()
                .small(),
            )
            .wrap(),
        );
    }
}

/// "I watch from here", "View from seat" and "Spin the view".
fn seat_row(ui: &mut egui::Ui, editor: &mut Editor, wk: &mut WalkaroundState) {
    let Some(last_id) = wk.spots.last().map(|s| s.id.clone()) else {
        return;
    };
    let mut is_seat = wk.spots.last().is_some_and(|s| s.is_seat);
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut is_seat, "I watch from here")
            .on_hover_text(
                "Mark the last photo spot as a seat. 3D illusions and room views are drawn to \
                 look right from seats.",
            )
            .changed()
        {
            set_seat(editor, wk, &last_id, is_seat);
        }
        let first_seat = wk.spots.iter().find(|s| s.is_seat).map(|s| s.id.clone());
        let fly = crate::theme::named(
            ui.add_enabled(first_seat.is_some(), egui::Button::new("View from seat"))
                .on_hover_text("Turn the map below to look from your seat.")
                .on_disabled_hover_text("Tick \"I watch from here\" on a spot first."),
            "View from seat",
        );
        if fly.clicked() {
            if let Some(seat_id) = first_seat {
                if !wk.preview.fly_to_seat(&seat_id, &wk.spots) {
                    wk.status = "lumap does not know where this seat is yet. Scan the wall from \
                                 there first."
                        .into();
                }
            }
        }
        if crate::theme::named(
            ui.small_button("Spin the view")
                .on_hover_text("Turns the map below by 30 degrees. You can also drag it."),
            "Spin the view",
        )
        .clicked()
        {
            wk.preview.step_turntable(30.0);
        }
    });
    if !wk.spots.iter().any(|s| s.is_seat)
        && missing::fix_unless(ui, missing::in_show(editor), MARK_SEAT, "view from it")
    {
        set_seat(editor, wk, &last_id, true);
    }
}

/// The step "View from seat" waits for.
const MARK_SEAT: (&str, &str, &str) = (
    "No spot is your seat yet.",
    "Mark the last spot as a seat",
    "Ticks I watch from here for the photo you took last. Untick it to take it back.",
);

/// Makes spot `id` a seat, or no longer one, here and in the show.
fn set_seat(editor: &mut Editor, wk: &mut WalkaroundState, id: &str, is_seat: bool) {
    wk.toggle_seat(id, is_seat);
    if !is_seat {
        editor.remove_viewpoint(id);
    } else if let Some(spot) = wk.spots.iter().find(|s| s.id == id) {
        editor.upsert_viewpoint(viewpoint_from_walkaround_spot(spot));
    }
}

/// How a legend entry is drawn.
#[derive(Clone, Copy)]
enum Mark {
    Dot,
    Ring,
    Line,
}

/// What every mark in the room map means.
fn legend(ui: &mut egui::Ui) {
    let item = |ui: &mut egui::Ui, col: Color32, mark: Mark, text: &str| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        match mark {
            Mark::Dot => {
                ui.painter().circle_filled(r.center(), 4.0, col);
            }
            Mark::Ring => {
                ui.painter()
                    .circle_stroke(r.center(), 4.0, Stroke::new(1.5, col));
            }
            Mark::Line => {
                ui.painter()
                    .line_segment([r.left_center(), r.right_center()], Stroke::new(1.5, col));
            }
        }
        ui.label(RichText::new(text).small());
    };
    ui.horizontal_wrapped(|ui| {
        item(ui, WALL_LINE, Mark::Line, "Wall");
        item(ui, PROJECTOR_LINE, Mark::Line, "Projector light");
        item(ui, crate::theme::SIGNAL, Mark::Dot, "Photo spot");
        item(ui, crate::theme::TEXT, Mark::Ring, "Last photo");
        item(ui, crate::theme::TEXT, Mark::Dot, "Your seat");
        item(ui, GHOST, Mark::Ring, "Go here next");
    });
    ui.horizontal_wrapped(|ui| {
        item(ui, crate::theme::MUTED, Mark::Dot, "Wall seen once");
        item(ui, crate::theme::TEXT, Mark::Dot, "Seen twice");
        item(ui, crate::theme::SIGNAL, Mark::Dot, "Seen 3+ times");
    });
}

const GHOST: Color32 = Color32::from_rgba_premultiplied(176, 176, 176, 180);
const PROJECTOR_LINE: Color32 = Color32::from_rgba_premultiplied(99, 132, 168, 110);
const WALL_LINE: Color32 = Color32::from_rgba_premultiplied(150, 150, 150, 150);
/// The wall's corners in the room map's own units.
const WALL_CORNERS: [[f32; 3]; 4] = [
    [-1.1, 0.7, 0.0],
    [1.1, 0.7, 0.0],
    [1.1, -0.7, 0.0],
    [-1.1, -0.7, 0.0],
];

fn draw_3d_preview(ui: &mut egui::Ui, wk: &mut WalkaroundState) {
    let w = ui.available_width().clamp(160.0, 320.0);
    let h = 130.0;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), egui::Sense::drag());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Room map: drag to turn it")
    });
    let resp = resp.on_hover_text("Room map from above. Drag to turn it.");
    if resp.dragged() {
        let d = resp.drag_delta();
        wk.preview.orbit(d.x * 0.6, d.y * 0.4);
    }
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, crate::theme::INK);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    let to_px = |p: [f32; 3]| -> egui::Pos2 {
        let n = wk.preview.project_norm(p);
        egui::pos2(
            rect.min.x + n[0] * rect.width(),
            rect.min.y + n[1] * rect.height(),
        )
    };

    // Wall points coloured by how many photos saw them (1 vs 2 vs 3+).
    for &(pt, hits) in &wk.preview.points_3d {
        let color = match hits {
            0..=1 => crate::theme::MUTED,
            2 => crate::theme::TEXT,
            _ => crate::theme::SIGNAL,
        };
        painter.circle_filled(to_px(pt), 2.2, color);
    }

    // The wall as an outline, and the projector's light reaching its corners.
    let proj_origin = to_px([0.0, 0.25, 2.2]);
    for (i, c) in WALL_CORNERS.iter().enumerate() {
        let next = WALL_CORNERS[(i + 1) % WALL_CORNERS.len()];
        painter.line_segment([to_px(*c), to_px(next)], Stroke::new(1.0, WALL_LINE));
        painter.line_segment([proj_origin, to_px(*c)], Stroke::new(1.0, PROJECTOR_LINE));
    }

    // Photo spots and seats; the newest photo wears a ring so "where I just stood" is clear.
    let placed = wk.spots.last().is_some_and(|s| s.azimuth_deg.is_some());
    let newest = (wk.preview.frustums.len().checked_sub(1)).filter(|_| placed);
    for (i, (_, pos, _, is_seat)) in wk.preview.frustums.iter().enumerate() {
        let p = to_px(*pos);
        let col = if *is_seat {
            crate::theme::TEXT
        } else {
            crate::theme::SIGNAL
        };
        painter.circle_filled(p, 4.5, col);
        painter.line_segment([p, to_px([0.0, 0.0, 0.0])], Stroke::new(1.0, col));
        if newest == Some(i) {
            painter.circle_stroke(p, 7.5, Stroke::new(1.5, crate::theme::TEXT));
        }
    }

    // Where to stand next.
    if let Some(g) = wk.preview.ghost_next {
        let gp = to_px(g);
        painter.circle_stroke(gp, 5.5, Stroke::new(1.5, GHOST));
        painter.text(
            gp + egui::vec2(8.0, -8.0),
            egui::Align2::LEFT_BOTTOM,
            "next",
            egui::FontId::proportional(10.0),
            GHOST,
        );
    }
    if wk.spots.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Your photo spots appear here",
            egui::FontId::proportional(12.0),
            crate::theme::LINE,
        );
    }
}

fn viewpoint_from_walkaround_spot(
    spot: &WalkaroundSpot,
) -> lumap_core::illusion::IllusionViewpoint {
    let mut pairs = Vec::new();
    let (cw, ch) = (f64::from(spot.corr.cam_w), f64::from(spot.corr.cam_h));
    let (pw, ph) = (
        f64::from(spot.corr.proj_w.max(1)),
        f64::from(spot.corr.proj_h.max(1)),
    );
    for (u, v) in [(0.2, 0.2), (0.8, 0.2), (0.8, 0.8), (0.2, 0.8)] {
        if let Some(p) = spot
            .corr
            .sample(lumap_core::geom::Vec2::new(u * cw, v * ch))
        {
            pairs.push((
                [u, v],
                [(p.x / pw).clamp(0.0, 1.0), (p.y / ph).clamp(0.0, 1.0)],
            ));
        }
    }
    if pairs.len() < 4 {
        pairs = vec![
            ([0.0, 0.0], [0.0, 0.0]),
            ([1.0, 0.0], [1.0, 0.0]),
            ([1.0, 1.0], [1.0, 1.0]),
            ([0.0, 1.0], [0.0, 1.0]),
        ];
    }
    lumap_core::illusion::IllusionViewpoint {
        id: spot.id.clone(),
        name: spot.label.clone(),
        pairs,
        white_ref: None,
        black_ref: None,
        camera_id: None,
        azimuth_deg: spot.azimuth_deg,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::depth::{CameraPose, StereoRoomCloud};
    use lumap_vision::stereo_pose::StereoPose;

    /// A room whose wall is 3 m away, with a box standing half a metre off it.
    fn room() -> StereoRoom {
        let camera = CameraPose {
            origin: [0.0; 3],
            right: [1.0, 0.0, 0.0],
            down: [0.0, -1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 900.0,
            fy: 900.0,
            cx: 640.0,
            cy: 360.0,
            lens: None,
        };
        let points = (0..160 * 90)
            .map(|i| {
                let (x, y) = (i % 160, i / 160);
                let on_box = (90..130).contains(&x) && (35..80).contains(&y);
                let off = if on_box { 0.5 } else { 0.0 };
                let at = [f64::from(x), f64::from(y)].map(|v| v * 0.015);
                Some([at[0] - 1.2, 0.7 - at[1], 3.0 - off])
            })
            .collect();
        StereoRoom {
            pose: StereoPose {
                a: camera,
                b: camera,
                error_px: 0.1,
            },
            cloud: StereoRoomCloud {
                width: 160,
                height: 90,
                points,
            },
            metres: None,
        }
    }

    /// The whole wall, as a camera square on sees it.
    fn whole_wall() -> Correspondence {
        let (w, h) = (96u32, 54u32);
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: (0..h)
                .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
                .collect(),
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        }
    }

    /// Two spots saw the wall; the map draws the box off it, once its depth is known.
    #[test]
    fn the_room_map_draws_what_stands_off_the_wall() {
        let mut wk = WalkaroundState::default();
        for (n, azimuth) in [(1, 0.0), (2, 35.0)] {
            wk.record_spot(WalkaroundSpot {
                id: format!("spot-{n}"),
                label: spot_label(n),
                azimuth_deg: Some(azimuth),
                is_seat: false,
                lag_ms: 0,
                lift_levels: 60.0,
                corr: whole_wall(),
                white: Gray::new(96, 54),
                black: Gray::new(96, 54),
                coverage: 1.0,
            });
        }
        let nearest = |wk: &WalkaroundState| {
            let off = wk.preview.points_3d.iter().map(|(at, _)| at[2]);
            off.fold(0.0f32, f32::max)
        };
        assert!(nearest(&wk) < 1e-6, "flat while nothing is known");
        let room = room();
        wk.set_depth(room.relief().as_deref(), 160);
        assert!(nearest(&wk) > 0.1, "{}", nearest(&wk));

        let Some(dir) = std::env::var_os("LUMAP_PICTURES") else {
            return;
        };
        std::fs::create_dir_all(&dir).unwrap();
        let says = Room3d::Known(Arc::new(room)).says();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(340.0, 250.0))
            .with_pixels_per_point(3.0)
            .build_ui(move |ui| {
                draw_3d_preview(ui, &mut wk);
                ui.add(egui::Label::new(RichText::new(says.as_str()).weak().small()).wrap());
                legend(ui);
            });
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        let file = std::path::Path::new(&dir).join("walkaround room map with depth.png");
        h.render().unwrap().save(file).unwrap();
    }
}
