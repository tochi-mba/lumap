//! *Who sees what*, on Rig's Camera card: each scanned projector's picture as a small map with
//! the part every camera saw in the last scan, and in words where no camera sees it.

use super::super::super::room_canvas::outline;
use super::super::super::scan::ScanData;
use super::super::super::Editor;
use super::camera_slots::CamerasUiState;
use crate::theme;
use eframe::egui::{self, Pos2, Rect, RichText, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::project::LooksAt;
use lumap_session::vision::STEER_LAG_MAX_SECS;
use lumap_vision::correspondence::ProjectorMap;

/// The section's title.
pub const TITLE: &str = "Who sees what";
/// In place of the maps while no projector has a scan.
pub const NO_SCAN: &str = "After a scan of the room, this shows which part of the wall each \
     camera sees.";
/// How to read a map.
const KEY: &str = "As the last scan saw it. Lines: a camera sees this. Plain grey: no camera does.";

/// Boxes across and down a map.
const COLS: usize = 16;
const ROWS: usize = 9;
/// Places read across and down one box. One place alone may be a speck the scan missed.
const READS: usize = 4;
/// The share of a map from which a camera sees nearly all: the edge of a picture is often lost.
const NEARLY: f64 = 0.95;
/// The share of a third that no camera sees from which that is said to be most of it, and from
/// which it is mentioned at all.
const MOST: f64 = 0.75;
const SOME: f64 = 0.1;

/// A camera that is there to see the wall: the key the hub opens it by, and its name.
struct Watcher {
    key: String,
    name: String,
}

/// The show's camera (`device`) and every extra one that joins the scans, but for those that look
/// elsewhere on purpose.
fn watchers(editor: &Editor, device: &str) -> Vec<Watcher> {
    let setup = &editor.project.camera;
    let main = setup.main_camera_name();
    let main = Watcher {
        key: device.to_string(),
        name: if main.is_empty() {
            device.to_string()
        } else {
            main
        },
    };
    let extra = setup.view_cameras().into_iter().map(|slot| Watcher {
        key: slot.hub_key(),
        name: slot.name.clone(),
    });
    let mut cameras: Vec<Watcher> = std::iter::once(main)
        .chain(extra.filter(|w| w.key != device))
        .filter(|w| setup.looks_at(&w.key) == LooksAt::Wall)
        .collect();
    tell_apart(&mut cameras);
    cameras
}

/// Numbers the cameras that share a name (*Add camera* offers the same one each time), so that
/// every button and sentence is about one of them.
fn tell_apart(cameras: &mut [Watcher]) {
    let names: Vec<String> = cameras.iter().map(|c| c.name.clone()).collect();
    for (i, camera) in cameras.iter_mut().enumerate() {
        let before = names[..i].iter().filter(|n| **n == names[i]).count();
        if before > 0 {
            camera.name = format!("{} {}", names[i], before + 1);
        }
    }
}

/// Which boxes of the projector's picture the camera behind `map` read, row by row.
fn boxes(map: &ProjectorMap) -> Vec<bool> {
    let pixel = |cell: usize, read: usize, cells: usize, size: u32| {
        let at = cell as f64 + (read as f64 + 0.5) / READS as f64;
        (at / cells as f64 * f64::from(size)) as u32
    };
    (0..ROWS * COLS)
        .map(|i| {
            let read = (0..READS * READS).filter(|r| {
                let x = pixel(i % COLS, r % READS, COLS, map.proj_w);
                let y = pixel(i / COLS, r / READS, ROWS, map.proj_h);
                map.reading(x, y).is_some()
            });
            2 * read.count() >= READS * READS
        })
        .collect()
}

/// What `camera` saw in `scan`, or `None` when the scan has nothing from it.
fn seen_by(scan: &ScanData, camera: &str, main: bool) -> Option<Vec<bool>> {
    let eye = scan.eye(camera)?;
    // A scan that never wrote its camera down is taken to be anybody's: here, the main camera's.
    if eye.main && !main && scan.stats.camera.is_empty() {
        return None;
    }
    Some(boxes(eye.map))
}

/// What one camera sees of a projector's picture, in words.
fn camera_words(name: &str, seen: Option<&[bool]>) -> String {
    let Some(seen) = seen else {
        return format!(
            "The last scan has nothing from {name}: it was not there, was turned since, or does \
             not see this picture. Scan again to know."
        );
    };
    let count = seen.iter().filter(|s| **s).count();
    let share = count as f64 / seen.len().max(1) as f64;
    if count == 0 {
        format!("{name} sees none of the picture.")
    } else if count == seen.len() {
        format!("{name} sees all of the picture.")
    } else if share >= NEARLY {
        format!("{name} sees nearly all of the picture.")
    } else {
        let percent = (share * 100.0).round().max(1.0);
        format!("{name} sees about {percent}% of the picture.")
    }
}

/// Where no camera sees the picture, a third at a time, from the boxes `any` camera sees.
fn unseen_words(any: &[bool]) -> Vec<String> {
    if !any.contains(&true) {
        return vec!["No camera sees this picture.".into()];
    }
    let thirds = [("Left", 0..5), ("Middle", 5..11), ("Right", 11..COLS)];
    let unseen = thirds.map(|(name, cols)| {
        let boxes = any.iter().enumerate();
        let mine = boxes.filter(|(i, _)| cols.contains(&(i % COLS)));
        let (seen, missed): (Vec<bool>, Vec<bool>) = mine.map(|(_, s)| *s).partition(|s| *s);
        let all = seen.len() + missed.len();
        (name, missed.len() as f64 / all.max(1) as f64)
    });
    unseen
        .into_iter()
        .filter(|(_, share)| *share >= SOME)
        .map(|(name, share)| {
            let what = if share >= 1.0 {
                "this"
            } else if share >= MOST {
                "most of it"
            } else {
                "part of it"
            };
            format!("{name} third: no camera sees {what}.")
        })
        .collect()
}

/// What a camera too slow to follow a hand is still good for.
fn late_words(name: &str, behind: f64) -> Option<String> {
    (behind > STEER_LAG_MAX_SECS).then(|| {
        format!(
            "{name} is {behind:.1} s behind: good for knowing who is there, too late to follow a \
             hand."
        )
    })
}

fn say(ui: &mut egui::Ui, words: &str) {
    ui.add(egui::Label::new(RichText::new(words).small()).wrap());
}

/// The section under the list of cameras. `device` is the show's camera.
pub fn section(ui: &mut egui::Ui, editor: &Editor, state: &mut CamerasUiState, device: &str) {
    let cameras = watchers(editor, device);
    if cameras.is_empty() {
        return;
    }
    let project = &editor.project;
    let on: Vec<_> = project.outputs.iter().filter(|o| o.enabled).collect();
    let scans: Vec<_> = on.iter().filter_map(|o| editor.scans.get(&o.id)).collect();
    if scans.is_empty() && editor.scans.any_loading() {
        return;
    }
    theme::section_header(ui, TITLE);
    if scans.is_empty() {
        ui.add(egui::Label::new(RichText::new(NO_SCAN).weak().small()).wrap());
        return;
    }
    if cameras.len() > 1 {
        choose(ui, &cameras, &mut state.who_sees_only);
    }
    let only = state.who_sees_only.as_deref();
    let only = only.filter(|k| cameras.len() > 1 && cameras.iter().any(|c| c.key == *k));
    let mut drawn = false;
    for scan in &scans {
        let seen: Vec<Option<Vec<bool>>> = cameras
            .iter()
            .map(|c| seen_by(scan, &c.key, c.key == device))
            .collect();
        let any: Vec<bool> = (0..ROWS * COLS)
            .map(|i| seen.iter().flatten().any(|s| s[i]))
            .collect();
        if on.len() > 1 {
            say(ui, &format!("On the projector \"{}\":", scan.projector));
        }
        let parts: Vec<(usize, &[bool])> = seen
            .iter()
            .enumerate()
            .filter(|(k, _)| only.is_none_or(|o| cameras[*k].key == o))
            .filter_map(|(k, s)| Some((k, s.as_deref()?)))
            .collect();
        // With nothing from any camera, an all grey map would say more than the scan knows.
        let known = seen.iter().any(Option::is_some);
        if known {
            map(ui, editor, scan, &parts, &any);
            drawn = true;
        }
        for (camera, seen) in cameras.iter().zip(&seen) {
            say(ui, &camera_words(&camera.name, seen.as_deref()));
        }
        if known {
            for words in unseen_words(&any) {
                say(ui, &words);
            }
        }
    }
    for camera in &cameras {
        let behind = editor.scans.lag(&camera.key);
        if let Some(words) = behind.and_then(|d| late_words(&camera.name, d.as_secs_f64())) {
            say(ui, &words);
        }
    }
    if drawn {
        ui.add(egui::Label::new(RichText::new(KEY).weak().small()).wrap());
    }
}

/// Each camera with its lines; pressing one shows only its part, pressing it again all of them.
fn choose(ui: &mut egui::Ui, cameras: &[Watcher], only: &mut Option<String>) {
    ui.horizontal_wrapped(|ui| {
        for (k, camera) in cameras.iter().enumerate() {
            let (swatch, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
            hatch(ui.painter(), swatch, k);
            let on = only.as_deref() == Some(camera.key.as_str());
            let button = ui.add(egui::Button::new(camera.name.as_str()).small().selected(on));
            button.widget_info(|| {
                let name = format!("Show only what {} sees", camera.name);
                egui::WidgetInfo::selected(egui::Role::Button, true, on, name)
            });
            if button
                .on_hover_text("Shows only this camera's part. Press again for all of them")
                .clicked()
            {
                *only = (!on).then(|| camera.key.clone());
            }
        }
    });
}

/// One line across `cell`, in camera `k`'s own direction: two cameras make a cross.
fn hatch(painter: &egui::Painter, cell: Rect, k: usize) {
    let line = match k % 4 {
        0 => [cell.left_bottom(), cell.right_top()],
        1 => [cell.left_top(), cell.right_bottom()],
        2 => [cell.left_center(), cell.right_center()],
        _ => [cell.center_top(), cell.center_bottom()],
    };
    painter.line_segment(line, Stroke::new(1.0, theme::SIGNAL));
}

/// The projector's picture, with its surfaces for bearings and every camera's part in lines.
fn map(
    ui: &mut egui::Ui,
    editor: &Editor,
    scan: &ScanData,
    parts: &[(usize, &[bool])],
    any: &[bool],
) {
    let across = ui.available_width().min(320.0);
    let shape = scan.map.proj_h.max(1) as f32 / scan.map.proj_w.max(1) as f32;
    let size = egui::vec2(across, across * shape);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
    response.widget_info(|| {
        let name = format!("Map of what each camera sees of {}", scan.projector);
        egui::WidgetInfo::labeled(egui::Role::Image, true, name)
    });
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::INK);
    let place = |x: f64, y: f64| {
        Pos2::new(
            rect.left() + x as f32 * rect.width(),
            rect.top() + y as f32 * rect.height(),
        )
    };
    let cell = |i: usize| {
        let (x, y) = ((i % COLS) as f64, (i / COLS) as f64);
        let corner = |x: f64, y: f64| place(x / COLS as f64, y / ROWS as f64);
        Rect::from_min_max(corner(x, y), corner(x + 1.0, y + 1.0))
    };
    for i in (0..any.len()).filter(|i| !any[*i]) {
        painter.rect_filled(cell(i), 0.0, theme::MUTED.gamma_multiply(0.35));
    }
    for (k, seen) in parts {
        for i in (0..seen.len()).filter(|i| seen[*i]) {
            hatch(&painter, cell(i), *k);
        }
    }
    let at = |p: Vec2| place(p.x, p.y);
    for surface in editor.project.surfaces_for_output(&scan.projector) {
        if surface.visible {
            for (a, b) in outline(&surface.warp) {
                painter.line_segment([at(a), at(b)], Stroke::new(1.0, theme::TEXT));
            }
        }
    }
    let edge = Stroke::new(1.0, theme::LINE);
    painter.rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The boxes of a map of which only the columns `cols` are seen.
    fn columns(cols: std::ops::Range<usize>) -> Vec<bool> {
        (0..ROWS * COLS)
            .map(|i| cols.contains(&(i % COLS)))
            .collect()
    }

    #[test]
    fn the_unseen_part_is_said_a_third_at_a_time() {
        assert!(unseen_words(&columns(0..COLS)).is_empty());
        assert_eq!(
            unseen_words(&columns(5..COLS)),
            ["Left third: no camera sees this."]
        );
        assert_eq!(
            unseen_words(&columns(0..8)),
            [
                "Middle third: no camera sees part of it.",
                "Right third: no camera sees this."
            ]
        );
        assert_eq!(
            unseen_words(&columns(0..0)),
            ["No camera sees this picture."]
        );
        // One of the right third's five columns is seen: not "this", and not the whole picture.
        assert_eq!(
            unseen_words(&columns(0..12)),
            ["Right third: no camera sees most of it."]
        );
        let top_row: Vec<bool> = (0..ROWS * COLS).map(|i| i < COLS).collect();
        assert_eq!(
            unseen_words(&top_row),
            ["Left", "Middle", "Right"].map(|t| format!("{t} third: no camera sees most of it."))
        );
    }

    #[test]
    fn two_cameras_of_one_name_are_told_apart() {
        let mut cameras = ["Second view", "Phone", "Second view", "Second view"].map(|name| {
            let (key, name) = (String::new(), name.to_string());
            Watcher { key, name }
        });
        tell_apart(&mut cameras);
        let names = cameras.map(|c| c.name);
        assert_eq!(
            names,
            ["Second view", "Phone", "Second view 2", "Second view 3"]
        );
    }

    #[test]
    fn a_camera_says_how_much_it_sees() {
        let says = |cols| camera_words("Phone", Some(&columns(cols)));
        assert_eq!(says(0..COLS), "Phone sees all of the picture.");
        let mut but_one = columns(0..COLS);
        but_one[0] = false;
        assert_eq!(
            camera_words("Phone", Some(&but_one)),
            "Phone sees nearly all of the picture."
        );
        assert_eq!(says(0..8), "Phone sees about 50% of the picture.");
        assert_eq!(says(0..0), "Phone sees none of the picture.");
        assert!(camera_words("Phone", None).starts_with("The last scan has nothing from Phone"));
    }
}
