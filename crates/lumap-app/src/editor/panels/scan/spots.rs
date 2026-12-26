//! Pointing at things in a finished scan. The found surface or trouble spot whose row is
//! hovered in the facts column is ringed on the picture; a click keeps it ringed. Found
//! surfaces can be renamed from their row, and a side of the projector's picture the camera
//! missed is marked on the picture where it is.

use super::super::super::scan::map_room::{Doubt, Place};
use super::super::super::scan::ScanData;
use super::inked;
use crate::theme::{LIVE, SIGNAL, TEXT, WARNING};
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};
use lumap_vision::correspondence::Edge;

/// What kind of trouble a spot is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sort {
    /// The camera's picture is white there.
    Bright,
    /// The room's light swamps the projector's.
    Washed,
    /// Fine stripes could not be read.
    Blurry,
}

impl Sort {
    /// Every sort, in the order they are listed.
    pub(super) const ALL: [Self; 3] = [Self::Washed, Self::Bright, Self::Blurry];

    /// The sort a scan's trouble kind names.
    pub(super) fn of(kind: &str) -> Self {
        match kind {
            "clipped" => Self::Bright,
            "washed" => Self::Washed,
            _ => Self::Blurry,
        }
    }

    /// `"1 blurry spot"`, `"3 blurry spots"`.
    pub(super) fn count(self, n: usize) -> String {
        let what = match self {
            Self::Bright => "too-bright",
            Self::Washed => "washed-out",
            Self::Blurry => "blurry",
        };
        let s = if n == 1 { "" } else { "s" };
        format!("{n} {what} spot{s}")
    }

    /// The name of one spot of this sort: `"Blurry spot 2"`.
    pub(super) fn one(self, number: usize) -> String {
        let what = match self {
            Self::Bright => "Too-bright",
            Self::Washed => "Washed-out",
            Self::Blurry => "Blurry",
        };
        format!("{what} spot {number}")
    }

    /// What to do about it, in a sentence.
    fn advice(self) -> &'static str {
        match self {
            Self::Bright => {
                "The camera saw pure white here, so it could not read the stripes. Lower the \
                 camera's exposure or the projector's brightness, then scan again."
            }
            Self::Washed => {
                "Room light drowned the projector here. Close the curtains or dim the lights, \
                 then scan again."
            }
            Self::Blurry => {
                "The finest stripes were too soft to read here, so mapping is rougher. Refocus \
                 the projector or the camera, or use Sharpen unsure spots."
            }
        }
    }

    fn colour(self) -> Color32 {
        match self {
            Self::Bright | Self::Washed => LIVE,
            Self::Blurry => WARNING,
        }
    }

    fn tag(self) -> &'static str {
        match self {
            Self::Bright => "Bright",
            Self::Washed => "Washed",
            Self::Blurry => "Blurred",
        }
    }
}

/// What a row points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spot {
    /// A found surface, by its place in the scan's list.
    Found(usize),
    /// One trouble area, by its place in the scan's list.
    Trouble(usize),
    /// Every trouble area of one sort.
    Sort(Sort),
}

/// What a person did to the found surfaces' rows.
#[derive(Debug, Default)]
pub(super) struct Did {
    /// One was renamed: its place in the list and the new name.
    pub(super) renamed: Option<(usize, String)>,
    /// One was switched on or off: its place in the list.
    pub(super) switched: Option<usize>,
}

/// What is pointed at in the results, and a found surface's name while it is being typed.
#[derive(Debug, Default)]
pub(super) struct Pointing {
    hovered: Option<Spot>,
    pinned: Option<Spot>,
    /// The found surface being renamed and the text so far.
    renaming: Option<(usize, String)>,
}

impl Pointing {
    /// What to ring on the picture: what is hovered, else what a click pinned.
    pub(super) fn shown(&self) -> Option<Spot> {
        self.hovered.or(self.pinned)
    }

    /// A click on a row pins it; a click on the pinned row lets it go.
    pub(super) fn toggle(&mut self, spot: Spot) {
        self.pinned = if self.pinned == Some(spot) {
            None
        } else {
            Some(spot)
        };
    }

    /// Takes what the rows said is hovered this frame. True when that changed, so the picture
    /// is drawn again.
    pub(super) fn hover(&mut self, now: Option<Spot>) -> bool {
        let changed = self.hovered != now;
        self.hovered = now;
        changed
    }

    /// Forgets everything: another scan's results are showing.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Whole-scan trouble kinds shown at the top of the scan card rather than as spot markers.
const WHOLE_SCAN_KINDS: [&str; 5] = [
    "frozen",
    "exposure_swing",
    "ambient_floor",
    "collapsed_decode",
    "brightness_unstable",
];

/// True when `kind` represents a localised trouble area (not a whole-scan warning).
pub(super) fn is_spot_trouble(kind: &str) -> bool {
    !WHOLE_SCAN_KINDS.contains(&kind)
}

/// How many trouble areas there are of each sort, in listing order, leaving out sorts with none.
pub(super) fn tally(scan: &ScanData) -> Vec<(Sort, usize)> {
    Sort::ALL
        .into_iter()
        .filter_map(|sort| {
            let n = scan
                .stats
                .troubles
                .iter()
                .filter(|t| is_spot_trouble(&t.kind) && Sort::of(&t.kind) == sort)
                .count();
            (n > 0).then_some((sort, n))
        })
        .collect()
}

/// `"3 blurry spots, 1 washed-out spot"`.
pub(super) fn summary(tally: &[(Sort, usize)]) -> String {
    tally
        .iter()
        .map(|(sort, n)| sort.count(*n))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The found surfaces' rows: point at one to ring it on the picture, press it to switch it off
/// or on, double-click (or right-click, Rename) to rename it; the rest of a row's right-click
/// menu is `menu`. One that is in the show already has nothing to switch. Returns what was done
/// and sets what is pointed at.
pub(super) fn found_rows(
    ui: &mut egui::Ui,
    places: &[Place],
    pointing: &mut Pointing,
    hovered: &mut Option<Spot>,
    menu: &mut dyn FnMut(&mut egui::Ui),
) -> Did {
    let mut did = Did::default();
    for (i, place) in places.iter().take(super::mapped::MAX_CHOSEN).enumerate() {
        if pointing.renaming.as_ref().is_some_and(|(at, _)| *at == i) {
            if let Some(name) = rename_field(ui, i, pointing) {
                did.renamed = Some((i, name));
            }
            continue;
        }
        let row = ui.horizontal(|ui| found_row(ui, place)).inner;
        if row.contains_pointer() || row.has_focus() {
            *hovered = Some(Spot::Found(i));
        }
        let mut rename = false;
        row.context_menu(|ui| {
            if ui.button(super::done_menu::RENAME_FOUND).clicked() {
                rename = true;
                ui.close();
            }
            ui.separator();
            menu(ui);
        });
        // The first press of a double-click switched it and the second switches it back.
        if row.clicked() {
            did.switched = Some(i);
        }
        if rename || row.double_clicked() {
            pointing.renaming = Some((i, place.name.clone()));
        }
    }
    did
}

/// One found surface's row: its switch, and in small words why it is out or that it is in.
fn found_row(ui: &mut egui::Ui, place: &Place) -> egui::Response {
    let on = place.on() || place.in_show();
    let switch = crate::theme::Switch::toggle(on, &place.name);
    let row = ui
        .add_enabled(!place.in_show(), switch)
        .on_disabled_hover_text("Your show has a surface on this one already.")
        .on_hover_text(place.doubt.map_or(
            "Press to leave it out or to use it. It is ringed on the picture while you point \
             here; double-click to rename it.",
            Doubt::why,
        ));
    let row = crate::theme::named(row, &place.spoken());
    let note = if place.in_show() {
        Some("in your show")
    } else {
        place.doubt.map(Doubt::words)
    };
    if let Some(note) = note {
        ui.label(egui::RichText::new(note).weak().small());
    }
    row
}

/// The text field a found surface's name is typed in. Enter or clicking away keeps the name,
/// Escape leaves it as it was.
fn rename_field(ui: &mut egui::Ui, index: usize, pointing: &mut Pointing) -> Option<String> {
    let (_, text) = pointing.renaming.as_mut()?;
    let field = ui.add(
        egui::TextEdit::singleline(text)
            .desired_width(180.0)
            .font(egui::TextStyle::Small),
    );
    field.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::TextInput,
            true,
            format!("Name for found surface {}", index + 1),
        )
    });
    if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        pointing.renaming = None;
        return None;
    }
    if field.lost_focus() {
        let name = text.clone();
        pointing.renaming = None;
        return Some(name);
    }
    if !field.has_focus() {
        field.request_focus();
    }
    None
}

/// The trouble areas, grouped by sort: a line per sort that rings all of them, and a numbered
/// chip per area that rings just that one. Sets what is hovered.
pub(super) fn trouble_rows(
    ui: &mut egui::Ui,
    scan: &ScanData,
    pointing: &mut Pointing,
    hovered: &mut Option<Spot>,
) {
    for (sort, n) in tally(scan) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let group = Spot::Sort(sort);
            let head = ui
                .add(
                    crate::theme::Switch::choice(pointing.pinned == Some(group), sort.count(n))
                        .words(sort.colour()),
                )
                .on_hover_text(sort.advice());
            if head.hovered() {
                *hovered = Some(group);
            }
            if head.clicked() {
                pointing.toggle(group);
            }
            let mut number = 0;
            for (i, trouble) in scan.stats.troubles.iter().enumerate() {
                if !is_spot_trouble(&trouble.kind) || Sort::of(&trouble.kind) != sort {
                    continue;
                }
                number += 1;
                let spot = Spot::Trouble(i);
                let chip =
                    crate::theme::choice(ui, pointing.pinned == Some(spot), number.to_string())
                        .on_hover_text(&trouble.text);
                let name = sort.one(number);
                chip.widget_info(|| {
                    egui::WidgetInfo::selected(
                        egui::Role::Button,
                        true,
                        pointing.pinned == Some(spot),
                        &name,
                    )
                });
                if chip.hovered() {
                    *hovered = Some(spot);
                }
                if chip.clicked() {
                    pointing.toggle(spot);
                }
            }
        });
    }
}

/// Where a trouble area lies on the picture: the box round the projector pixels its camera
/// pixels landed on. `None` when none of it was read.
fn trouble_rect(picture: Rect, scan: &ScanData, area: [u32; 4]) -> Option<Rect> {
    let pw = scan.photo.width.max(1) as f32;
    let ph = scan.photo.height.max(1) as f32;
    let [cx0, cy0, cw, ch] = area;
    let cx1 = (cx0 + cw).min(scan.corr.cam_w);
    let cy1 = (cy0 + ch).min(scan.corr.cam_h);
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
    let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for cy in (cy0..cy1).step_by(4) {
        for cx in (cx0..cx1).step_by(4) {
            if let Some(p) = scan.corr.get(cx, cy) {
                min_x = min_x.min(p.x as f32);
                min_y = min_y.min(p.y as f32);
                max_x = max_x.max(p.x as f32);
                max_y = max_y.max(p.y as f32);
            }
        }
    }
    if !min_x.is_finite() || max_x <= min_x || max_y <= min_y {
        return None;
    }
    let at = |x: f32, y: f32| {
        egui::pos2(
            picture.min.x + (x / pw).clamp(0.0, 1.0) * picture.width(),
            picture.min.y + (y / ph).clamp(0.0, 1.0) * picture.height(),
        )
    };
    Some(Rect::from_min_max(at(min_x, min_y), at(max_x, max_y)))
}

/// Draws the trouble areas as boxes numbered like their chips (when `boxes`), and rings the
/// ones pointed at whether or not the boxes show.
pub(super) fn paint_troubles(
    painter: &egui::Painter,
    picture: Rect,
    scan: &ScanData,
    boxes: bool,
    pointed: Option<Spot>,
) {
    let mut numbers = [0usize; 3];
    for (i, trouble) in scan.stats.troubles.iter().enumerate() {
        if !is_spot_trouble(&trouble.kind) {
            continue;
        }
        let sort = Sort::of(&trouble.kind);
        let slot = Sort::ALL.iter().position(|s| *s == sort).unwrap_or(0);
        numbers[slot] += 1;
        let ringed = match pointed {
            Some(Spot::Trouble(at)) => at == i,
            Some(Spot::Sort(s)) => s == sort,
            _ => false,
        };
        if !boxes && !ringed {
            continue;
        }
        let Some(r) = trouble_rect(picture, scan, trouble.area) else {
            continue;
        };
        let col = sort.colour();
        let width = if ringed { 2.5 } else { 1.5 };
        painter.rect_stroke(r, 2.0, Stroke::new(width, col), egui::StrokeKind::Inside);
        inked(
            painter,
            r.min + egui::vec2(3.0, 2.0),
            egui::Align2::LEFT_TOP,
            &format!("{} {}", sort.tag(), numbers[slot]),
            10.0,
            col,
        );
        if ringed {
            ring(painter, r, TEXT);
        }
    }
}

/// A ring round a box, big enough to find a small one.
fn ring(painter: &egui::Painter, r: Rect, colour: Color32) {
    let radius = (r.size().length() * 0.5 + 6.0).max(16.0);
    painter.circle_stroke(r.center(), radius + 1.5, Stroke::new(3.5, Color32::BLACK));
    painter.circle_stroke(r.center(), radius, Stroke::new(2.0, colour));
}

/// Rings the found surface pointed at: its outline drawn heavy and filled faintly.
pub(super) fn paint_found(
    painter: &egui::Painter,
    picture: Rect,
    scan: &ScanData,
    pointed: Option<Spot>,
) {
    let Some(Spot::Found(index)) = pointed else {
        return;
    };
    let Some(surface) = scan.found.get(index) else {
        return;
    };
    let (w, h) = (
        scan.photo.width.max(1) as f32,
        scan.photo.height.max(1) as f32,
    );
    let points: Vec<Pos2> = surface
        .points
        .iter()
        .map(|p| {
            egui::pos2(
                picture.min.x + p.x as f32 / w * picture.width(),
                picture.min.y + p.y as f32 / h * picture.height(),
            )
        })
        .collect();
    if points.len() < 2 {
        return;
    }
    let bounds = Rect::from_points(&points);
    painter.add(egui::Shape::closed_line(points, Stroke::new(3.5, SIGNAL)));
    ring(painter, bounds, SIGNAL);
}

/// Marks a side of the projector's picture the camera did not see: a bar along it and an
/// arrow pointing out of the picture, with what it means.
pub(super) fn paint_cut_off(painter: &egui::Painter, picture: Rect, edge: Edge) {
    const THICK: f32 = 5.0;
    const ARROW: f32 = 30.0;
    let (bar, tip, way, anchor) = match edge {
        Edge::Left => (
            Rect::from_min_max(
                picture.left_top(),
                picture.left_bottom() + egui::vec2(THICK, 0.0),
            ),
            picture.left_center(),
            egui::vec2(-1.0, 0.0),
            egui::Align2::LEFT_TOP,
        ),
        Edge::Right => (
            Rect::from_min_max(
                picture.right_top() - egui::vec2(THICK, 0.0),
                picture.right_bottom(),
            ),
            picture.right_center(),
            egui::vec2(1.0, 0.0),
            egui::Align2::RIGHT_TOP,
        ),
        Edge::Top => (
            Rect::from_min_max(
                picture.left_top(),
                picture.right_top() + egui::vec2(0.0, THICK),
            ),
            picture.center_top(),
            egui::vec2(0.0, -1.0),
            egui::Align2::CENTER_TOP,
        ),
        Edge::Bottom => (
            Rect::from_min_max(
                picture.left_bottom() - egui::vec2(0.0, THICK),
                picture.right_bottom(),
            ),
            picture.center_bottom(),
            egui::vec2(0.0, 1.0),
            egui::Align2::CENTER_BOTTOM,
        ),
    };
    painter.rect_filled(bar, 0.0, LIVE);
    let from = tip - way * (ARROW + THICK + 10.0);
    painter.arrow(from, way * ARROW, Stroke::new(3.0, LIVE));
    // The words sit just inside the arrow's tail, clear of the bar.
    let words = from - way * 6.0 + egui::vec2(0.0, 8.0);
    inked(
        painter,
        words,
        anchor,
        "The camera missed this side",
        11.0,
        LIVE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouble_sorts_are_counted_and_named_in_plain_words() {
        assert_eq!(Sort::of("clipped"), Sort::Bright);
        assert_eq!(Sort::of("washed"), Sort::Washed);
        assert_eq!(Sort::of("blurred"), Sort::Blurry);
        assert_eq!(Sort::of("anything else"), Sort::Blurry);
        assert_eq!(Sort::Blurry.count(1), "1 blurry spot");
        assert_eq!(Sort::Blurry.count(3), "3 blurry spots");
        assert_eq!(Sort::Washed.one(2), "Washed-out spot 2");
        assert_eq!(Sort::Bright.one(1), "Too-bright spot 1");
        assert_eq!(
            summary(&[(Sort::Washed, 1), (Sort::Blurry, 3)]),
            "1 washed-out spot, 3 blurry spots"
        );
        assert_eq!(summary(&[]), "");
        for sort in Sort::ALL {
            assert!(sort.advice().is_ascii() && !sort.tag().is_empty());
            assert_ne!(sort.colour(), Color32::TRANSPARENT);
        }
    }

    #[test]
    fn hovering_wins_over_a_pin_and_a_second_click_lets_go() {
        let mut p = Pointing::default();
        assert_eq!(p.shown(), None);
        p.toggle(Spot::Found(2));
        assert_eq!(p.shown(), Some(Spot::Found(2)));
        assert!(p.hover(Some(Spot::Trouble(0))));
        assert_eq!(p.shown(), Some(Spot::Trouble(0)));
        assert!(!p.hover(Some(Spot::Trouble(0))), "nothing changed");
        assert!(p.hover(None));
        assert_eq!(p.shown(), Some(Spot::Found(2)), "the pin is still there");
        p.toggle(Spot::Found(2));
        assert_eq!(p.shown(), None);
        p.toggle(Spot::Sort(Sort::Washed));
        p.clear();
        assert_eq!(p.shown(), None);
    }
}
