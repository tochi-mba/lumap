//! A warm brown door about as bright as its grainy plaster wall must still be offered by the
//! surface finder even when luma edges are weak and green sits on a colour-step boundary.

use lumap_core::geom::Vec2;
use lumap_vision::find::{find_surfaces, FindSettings, SuggestionKind};
use lumap_vision::Rgba;

struct Grain(u64);

impl Grain {
    fn next_unit(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((self.0 >> 11) as f64 + 0.5) / ((1u64 << 53) as f64)
    }

    fn normal(&mut self, sigma: f64) -> f64 {
        let u1 = self.next_unit().max(1e-12);
        let u2 = self.next_unit();
        sigma * (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
    }
}

fn draw_door(w: u32, h: u32, door: [u32; 4], sigma: f64, seed: u64) -> Rgba {
    let mut rng = Grain(seed);
    let wall_rgb = [120.0_f64, 118.0, 112.0];
    let door_rgb = [160.0_f64, 90.0, 50.0];
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let base = if x >= door[0] && x < door[2] && y >= door[1] && y < door[3] {
                door_rgb
            } else {
                wall_rgb
            };
            let grain = rng.normal(sigma);
            let ch = |v: f64| (v + grain).round().clamp(0.0, 255.0) as u8;
            data.extend_from_slice(&[ch(base[0]), ch(base[1]), ch(base[2]), 255]);
        }
    }
    Rgba {
        width: w,
        height: h,
        data,
    }
}

fn bbox(points: &[Vec2]) -> (f64, f64, f64, f64) {
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    (min_x, min_y, max_x, max_y)
}

fn box_iou(a: (f64, f64, f64, f64), b: (f64, f64, f64, f64)) -> f64 {
    let ix0 = a.0.max(b.0);
    let iy0 = a.1.max(b.1);
    let ix1 = a.2.min(b.2);
    let iy1 = a.3.min(b.3);
    let inter = (ix1 - ix0).max(0.0) * (iy1 - iy0).max(0.0);
    let area_a = (a.2 - a.0).max(0.0) * (a.3 - a.1).max(0.0);
    let area_b = (b.2 - b.0).max(0.0) * (b.3 - b.1).max(0.0);
    let union = area_a + area_b - inter;
    if union <= 1e-9 {
        0.0
    } else {
        inter / union
    }
}

#[test]
fn a_brown_door_about_as_bright_as_its_grainy_plaster_is_offered() {
    let door = [110, 30, 200, 165];
    let photo = draw_door(320, 180, door, 2.3, 42);
    let offers = find_surfaces(&photo, None, &FindSettings::default());
    let target = (
        f64::from(door[0]),
        f64::from(door[1]),
        f64::from(door[2]),
        f64::from(door[3]),
    );
    let best_iou = offers
        .iter()
        .filter(|o| matches!(o.kind, SuggestionKind::Quad | SuggestionKind::Polygon))
        .map(|o| box_iou(bbox(&o.points), target))
        .fold(0.0_f64, f64::max);
    assert!(
        best_iou > 0.85,
        "expected brown door offer with IoU > 0.85, got {best_iou:.3} from {} offers",
        offers.len()
    );
}

#[test]
fn a_small_grainy_brown_door_is_offered_too() {
    let door = [55, 15, 100, 82];
    let photo = draw_door(160, 90, door, 3.0, 99);
    let offers = find_surfaces(&photo, None, &FindSettings::default());
    let target = (
        f64::from(door[0]),
        f64::from(door[1]),
        f64::from(door[2]),
        f64::from(door[3]),
    );
    let best_iou = offers
        .iter()
        .filter(|o| matches!(o.kind, SuggestionKind::Quad | SuggestionKind::Polygon))
        .map(|o| box_iou(bbox(&o.points), target))
        .fold(0.0_f64, f64::max);
    assert!(
        best_iou > 0.80,
        "expected 160x90 brown door offer with IoU > 0.80, got {best_iou:.3} from {} offers",
        offers.len()
    );
}
