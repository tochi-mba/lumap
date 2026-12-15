//! What the room scan gives the built-in games besides the mapped surfaces: the real ledges a
//! ball can lie on ([`ledges`]), the best places on the wall when nothing is mapped
//! ([`good_places`]), and the clutter that stays dark whatever a game draws ([`Dark`]). A room
//! without a scan gives none of them, and the games are as they were.

use crate::game::{StageFeature, StageKit};

/// The shortest scanned ledge a game uses, in stage heights.
const LEAST_LEDGE: f32 = 0.12;
/// A ledge that climbs more than this for its length is no place to stand.
const LEVEL: f32 = 0.2;
/// The most scanned ledges a game uses, the longest first.
const MOST_LEDGES: usize = 8;
/// Two ledges closer than this one above the other are the two edges of one board.
const SAME_BOARD: f32 = 0.05;
/// How readable the wall has to be where a game lays a panel of its own.
const CLEAR: f32 = 0.5;
/// The size of such a panel, as shares of the stage.
const PANEL: [f32; 2] = [0.2, 0.34];
/// The most panels laid there.
const MOST_PANELS: usize = 3;

/// A feature's outline as points on the stage, or nothing when it has no finite area.
fn outline(f: &StageFeature) -> Option<Vec<[f32; 2]>> {
    let points: Vec<[f32; 2]> = f
        .outline_flat
        .chunks_exact(2)
        .map(|c| [c[0], c[1]])
        .collect();
    (points.len() >= 3 && points.iter().flatten().all(|v| v.is_finite())).then_some(points)
}

/// The tops of the ledges and lips the scan found, each from its left end to its right, the
/// longest first. A short one, a steep one and the second edge of one board are left out.
pub(super) fn ledges(kit: &StageKit, aspect: f32) -> Vec<[[f32; 2]; 2]> {
    let mut tops: Vec<[[f32; 2]; 2]> = kit
        .room_features
        .iter()
        .filter(|f| matches!(f.kind.as_str(), "ledge" | "lip") && !f.keep_dark)
        .filter_map(outline)
        .filter(|points| points.len() == 4)
        .map(|p| {
            if p[0][0] <= p[1][0] {
                [p[0], p[1]]
            } else {
                [p[1], p[0]]
            }
        })
        .filter(|[a, b]| {
            let long = (b[0] - a[0]) * aspect;
            long >= LEAST_LEDGE && (b[1] - a[1]).abs() <= LEVEL * long
        })
        .collect();
    tops.sort_by(|p, q| (q[1][0] - q[0][0]).total_cmp(&(p[1][0] - p[0][0])));
    let mut kept: Vec<[[f32; 2]; 2]> = Vec::new();
    for top in tops {
        if kept.len() == MOST_LEDGES {
            break;
        }
        if !kept.iter().any(|k| same_board(k, &top)) {
            kept.push(top);
        }
    }
    kept
}

/// Whether two ledges are at about one height where one is over the other.
pub(super) fn same_board(a: &[[f32; 2]; 2], b: &[[f32; 2]; 2]) -> bool {
    let overlap = a[1][0].min(b[1][0]) - a[0][0].max(b[0][0]);
    let shorter = (a[1][0] - a[0][0]).min(b[1][0] - b[0][0]);
    let height = |l: &[[f32; 2]; 2]| (l[0][1] + l[1][1]) * 0.5;
    overlap > 0.5 * shorter && (height(a) - height(b)).abs() < SAME_BOARD
}

/// How tall the portal opened at a scanned corner is, in stage heights.
const DOORWAY: f32 = 0.16;
/// Two corners nearer than this are no pair of portals, in stage heights.
const FAR_APART: f32 = 0.5;

/// A pair of upright panels on the two scanned corners farthest from each other, or none: each
/// clear of the `taken` ones (`[x, y, w, h]`) and above `floor`.
pub(super) fn corner_pair(
    kit: &StageKit,
    aspect: f32,
    taken: &[[f32; 4]],
    floor: f32,
) -> Vec<[f32; 4]> {
    let size = [(DOORWAY / aspect).min(0.4), DOORWAY];
    let corners: Vec<[f32; 4]> = kit
        .room_features
        .iter()
        .filter(|f| f.kind == "corner" && !f.keep_dark)
        .filter_map(outline)
        .map(|points| middle(&points))
        .map(|m| {
            [
                (m[0] - size[0] * 0.5).clamp(0.02, 0.98 - size[0]),
                (m[1] - size[1] * 0.5).clamp(0.08, floor - size[1]),
                size[0],
                size[1],
            ]
        })
        .filter(|a| {
            taken.iter().all(|b| {
                a[0] + a[2] <= b[0]
                    || b[0] + b[2] <= a[0]
                    || a[1] + a[3] <= b[1]
                    || b[1] + b[3] <= a[1]
            })
        })
        .collect();
    let far = |a: &[f32; 4], b: &[f32; 4]| ((a[0] - b[0]) * aspect).hypot(a[1] - b[1]);
    let mut best = (FAR_APART, Vec::new());
    for (i, a) in corners.iter().enumerate() {
        for b in &corners[i + 1..] {
            if far(a, b) > best.0 {
                best = (far(a, b), vec![*a, *b]);
            }
        }
    }
    best.1
}

/// The middle of some points.
fn middle(points: &[[f32; 2]]) -> [f32; 2] {
    let n = points.len().max(1) as f32;
    let sum = points
        .iter()
        .fold([0.0, 0.0], |s, p| [s[0] + p[0], s[1] + p[1]]);
    [sum[0] / n, sum[1] / n]
}

/// Upright panels (`[x, y, w, h]`) on the clearest places of the wall, best first, none over
/// another.
pub(super) fn good_places(kit: &StageKit) -> Vec<[f32; 4]> {
    let mut panels: Vec<[f32; 4]> = Vec::new();
    let Some(map) = &kit.safe_map else {
        return panels;
    };
    let [w, h] = PANEL;
    for spot in map.spots.iter().filter(|s| s.legibility >= CLEAR) {
        if panels.len() == MOST_PANELS {
            break;
        }
        if !(spot.stage_x.is_finite() && spot.stage_y.is_finite()) {
            continue;
        }
        let x = (spot.stage_x - w * 0.5).clamp(0.02, 0.98 - w);
        let y = (spot.stage_y - h * 0.5).clamp(0.08, 0.85 - h);
        let free = |p: &[f32; 4]| (p[0] - x).abs() >= w + 0.02 || (p[1] - y).abs() >= h + 0.02;
        if panels.iter().all(free) {
            panels.push([x, y, w, h]);
        }
    }
    panels
}

/// The clutter of the room (cables, a crowded counter): whatever a game draws, nothing is lit
/// there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dark {
    shapes: Vec<Vec<[f32; 2]>>,
    /// The picture's size the runs are for, and the runs: first byte and length.
    size: (u32, u32),
    runs: Vec<(usize, usize)>,
}

impl Dark {
    /// What is to stay dark in the room of `kit`.
    #[must_use]
    pub fn of(kit: &StageKit) -> Self {
        let dark = kit.room_features.iter().filter(|f| f.keep_dark);
        Self {
            shapes: dark.filter_map(outline).collect(),
            ..Self::default()
        }
    }

    /// Whether nothing has to stay dark.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.shapes.is_empty()
    }

    /// Whether the stage point `at` is on the clutter.
    #[must_use]
    pub fn covers(&self, at: [f32; 2]) -> bool {
        self.shapes.iter().any(|shape| {
            let crossed = (0..shape.len()).filter(|&i| {
                let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
                (a[1] <= at[1]) != (b[1] <= at[1])
                    && at[0] < a[0] + (at[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
            });
            crossed.count() % 2 == 1
        })
    }

    /// The middle of each piece of clutter that is on the clutter itself and on the stage.
    pub(super) fn middles(&self) -> Vec<[f32; 2]> {
        let middles = self.shapes.iter().map(|s| middle(s));
        middles
            .filter(|&m| self.covers(m) && m.iter().all(|v| (0.02..=0.98).contains(v)))
            .collect()
    }

    /// Puts out the light on the clutter in a picture of `width` by `height` RGBA pixels.
    pub fn put_out(&mut self, width: u32, height: u32, rgba: &mut [u8]) {
        if self.is_empty() || rgba.len() < (width * height * 4) as usize {
            return;
        }
        if self.size != (width, height) {
            self.size = (width, height);
            self.runs = self.runs_for(width, height);
        }
        for &(first, long) in &self.runs {
            for px in rgba[first..first + long].chunks_exact_mut(4) {
                px[..3].fill(0);
            }
        }
    }

    /// The stretches of pixels whose middles are inside a shape, row by row.
    fn runs_for(&self, width: u32, height: u32) -> Vec<(usize, usize)> {
        let mut runs = Vec::new();
        for shape in &self.shapes {
            for y in 0..height {
                let at = (y as f32 + 0.5) / height as f32;
                let mut crossed: Vec<f32> = (0..shape.len())
                    .filter_map(|i| {
                        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
                        ((a[1] <= at) != (b[1] <= at))
                            .then(|| a[0] + (at - a[1]) / (b[1] - a[1]) * (b[0] - a[0]))
                    })
                    .collect();
                crossed.sort_by(f32::total_cmp);
                for pair in crossed.chunks_exact(2) {
                    let pixel = |x: f32| (x * width as f32 - 0.5).ceil().clamp(0.0, width as f32);
                    let (from, to) = (pixel(pair[0]) as usize, pixel(pair[1]) as usize);
                    if to > from {
                        let row = y as usize * width as usize;
                        runs.push(((row + from) * 4, (to - from) * 4));
                    }
                }
            }
        }
        runs
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
pub(super) mod tests {
    use super::super::table::tests::room;
    use super::*;
    use crate::game::{StageSafeMap, StageSafeSpot};

    /// A scanned feature `kind` whose outline is the upright box `[x, y, w, h]`.
    pub(in crate::arcade) fn feature(kind: &str, [x, y, w, h]: [f32; 4]) -> StageFeature {
        StageFeature {
            id: format!("{kind}-1"),
            kind: kind.to_string(),
            output_id: "left".to_string(),
            outline_flat: vec![x, y, x + w, y, x + w, y + h, x, y + h],
            keep_dark: kind == "clutter",
            score: w,
        }
    }

    #[test]
    fn ledges_are_long_level_and_one_for_a_board() {
        let mut kit = room(&[]);
        assert!(ledges(&kit, 1.78).is_empty(), "no scan");
        kit.room_features = vec![
            feature("lip", [0.1, 0.4, 0.2, 0.01]),
            feature("ledge", [0.1, 0.43, 0.15, 0.01]),
            feature("ledge", [0.5, 0.6, 0.4, 0.01]),
            feature("ledge", [0.5, 0.2, 0.03, 0.01]),
            feature("corner", [0.5, 0.2, 0.3, 0.3]),
            feature("clutter", [0.5, 0.8, 0.3, 0.1]),
        ];
        let mut steep = feature("ledge", [0.1, 0.1, 0.2, 0.01]);
        steep.outline_flat[3] = 0.5;
        let mut lost = feature("ledge", [0.1, 0.1, 0.2, 0.01]);
        lost.outline_flat[0] = f32::NAN;
        kit.room_features.extend([steep, lost]);
        let found = ledges(&kit, 1.78);
        assert_eq!(found, [[[0.5, 0.6], [0.9, 0.6]], [[0.1, 0.4], [0.3, 0.4]]]);
    }

    #[test]
    fn panels_go_to_the_clearest_places_and_not_over_each_other() {
        let mut kit = room(&[]);
        assert!(good_places(&kit).is_empty());
        let spot = |x, y, legibility| StageSafeSpot {
            stage_x: x,
            stage_y: y,
            surface: String::new(),
            legibility,
        };
        kit.safe_map = Some(StageSafeMap {
            output_id: "left".to_string(),
            width: 1,
            height: 1,
            legibility: vec![1.0],
            cells: vec!["clear".to_string()],
            spots: vec![
                spot(0.3, 0.4, 0.9),
                spot(0.35, 0.45, 0.9),
                spot(0.99, 0.99, 0.8),
                spot(0.6, 0.4, 0.2),
            ],
        });
        let panels = good_places(&kit);
        assert_eq!(panels.len(), 2, "{panels:?}");
        assert!((panels[0][0] - 0.2).abs() < 1e-6);
        assert!(panels[1][0] + panels[1][2] <= 0.981 && panels[1][1] + panels[1][3] <= 0.851);
    }

    #[test]
    fn nothing_is_lit_on_clutter() {
        let mut kit = room(&[]);
        let mut none = Dark::of(&kit);
        let mut buf = vec![200u8; 40 * 20 * 4];
        none.put_out(40, 20, &mut buf);
        assert!(none.is_empty() && buf.iter().all(|&b| b == 200));

        kit.room_features = vec![
            feature("clutter", [0.25, 0.5, 0.5, 0.25]),
            feature("ledge", [0.0, 0.0, 1.0, 0.1]),
        ];
        let mut dark = Dark::of(&kit);
        for (w, h) in [(40u32, 20u32), (80, 40)] {
            let mut buf = vec![200u8; (w * h * 4) as usize];
            dark.put_out(w, h, &mut buf);
            for y in 0..h {
                for x in 0..w {
                    let i = ((y * w + x) * 4) as usize;
                    let at = [(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32];
                    let inside = (0.25..0.75).contains(&at[0]) && (0.5..0.75).contains(&at[1]);
                    assert_eq!(buf[i] == 0, inside, "{at:?}");
                    assert_eq!(buf[i + 3], 200, "its cover is left alone");
                }
            }
        }
        dark.put_out(400, 400, &mut [0; 4]);
    }
}
