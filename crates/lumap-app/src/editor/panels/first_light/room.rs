//! The room drawn on the pages of first light: a wall with a door, a picture and a shelf, and
//! the projector on the floor before it. What its light shows is what the page is about.

use crate::theme::{INK, LINE, MUTED, PANEL, RAISED, SIGNAL, TEXT};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, Vec2};

/// The size it was drawn at; every place below is in it.
const SIZE: Vec2 = Vec2::new(1160.0, 420.0);
/// Where the light falls: left, top, width and height.
const LIGHT: [f32; 4] = [230.0, 40.0, 700.0, 290.0];
/// The same for a picture as wide as a projector's.
const PICTURE: [f32; 4] = [322.0, 40.0, 516.0, 290.0];
const DOOR: [f32; 4] = [300.0, 120.0, 112.0, 230.0];
const FRAME: [f32; 4] = [520.0, 96.0, 150.0, 104.0];
const SHELF: [f32; 4] = [740.0, 176.0, 140.0, 12.0];
/// Where the projector stands.
const PROJECTOR: [f32; 4] = [545.0, 388.0, 70.0, 22.0];

/// The warm light in the middle of the wall, on the way out and at the edge.
const WARM: [Color32; 3] = [
    Color32::from_rgb(255, 217, 160),
    Color32::from_rgb(232, 164, 92),
    Color32::from_rgb(168, 104, 58),
];
/// The outlines of the things where the warm light is on them.
const IN_LIGHT: Color32 = Color32::from_rgb(122, 74, 40);

/// What the projector's light shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Scene {
    /// Nothing: it is off, or not there.
    Dark,
    /// The warm light.
    Glow,
    /// The warm light, on a wall whose corners are at these shares of the picture.
    Fit([[f32; 2]; 4]),
    /// The stripes the camera reads.
    Stripes,
    /// The room as far as the camera has read it, 0 to 1.
    Read(f32),
    /// A picture that is drawn over it.
    Picture,
}

/// The drawing, in its place on the page.
#[derive(Debug, Clone, Copy)]
pub struct Room {
    from: Pos2,
    scale: f32,
}

impl Room {
    /// The largest that fits `rect`, in its middle.
    pub fn within(rect: Rect) -> Self {
        let scale = (rect.width() / SIZE.x).min(rect.height() / SIZE.y);
        Self {
            from: rect.center() - SIZE * scale * 0.5,
            scale: scale.max(0.01),
        }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.from + Vec2::new(x, y) * self.scale
    }

    fn rect(&self, [x, y, w, h]: [f32; 4]) -> Rect {
        Rect::from_min_size(self.at(x, y), Vec2::new(w, h) * self.scale)
    }

    /// Where a picture as wide as a projector's goes.
    pub fn picture(&self) -> Rect {
        self.rect(PICTURE)
    }

    /// The place on the page of a share of the light, 0 to 1 both ways.
    pub fn on_light(&self, [x, y]: [f32; 2]) -> Pos2 {
        let light = self.rect(LIGHT);
        light.min + Vec2::new(x * light.width(), y * light.height())
    }

    /// The share of the light a place on the page is at, never outside it.
    pub fn share(&self, at: Pos2) -> [f32; 2] {
        let light = self.rect(LIGHT);
        let off = at - light.min;
        [
            (off.x / light.width()).clamp(0.0, 1.0),
            (off.y / light.height()).clamp(0.0, 1.0),
        ]
    }

    /// Draws it with `scene` in the light.
    pub fn paint(&self, painter: &Painter, scene: Scene) {
        let wall = self.rect([0.0, 0.0, SIZE.x, 352.0]);
        painter.rect_filled(wall, 10.0, PANEL);
        painter.hline(wall.x_range(), wall.bottom(), Stroke::new(1.0, LINE));
        if scene == Scene::Dark {
            self.things(painter, Color32::TRANSPARENT, LINE);
            self.dashes(painter);
        } else {
            self.cone(painter);
            self.light(painter, scene);
        }
        if matches!(scene, Scene::Stripes | Scene::Read(_)) {
            self.camera(painter);
        }
        let body = self.rect(PROJECTOR);
        painter.rect(
            body,
            4.0,
            RAISED,
            Stroke::new(1.5, MUTED),
            StrokeKind::Inside,
        );
        let lens = if scene == Scene::Dark { LINE } else { WARM[0] };
        painter.circle_filled(self.at(580.0, 392.0), 5.0 * self.scale, lens);
    }

    fn light(&self, painter: &Painter, scene: Scene) {
        let whole = self.rect(LIGHT);
        let full = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        match scene {
            Scene::Dark => {}
            Scene::Glow => {
                painter.add(self.warm(full));
                self.things(painter, Color32::from_black_alpha(20), IN_LIGHT);
            }
            Scene::Fit(corners) => {
                painter.rect_filled(whole, 2.0, INK);
                painter.add(self.warm(corners));
            }
            Scene::Stripes => {
                painter.rect_filled(whole, 2.0, INK);
                let wide = LIGHT[2] / 28.0;
                for i in 0..14 {
                    let x = LIGHT[0] + wide * 2.0 * i as f32;
                    let stripe = self.rect([x, LIGHT[1], wide, LIGHT[3]]);
                    painter.rect_filled(stripe, 0.0, TEXT.gamma_multiply(0.8));
                }
                let lit = painter.with_clip_rect(whole.intersect(painter.clip_rect()));
                self.things(&lit, Color32::from_black_alpha(140), INK);
            }
            Scene::Read(share) => {
                painter.rect_filled(whole, 2.0, INK);
                let edge = whole.left() + whole.width() * share.clamp(0.0, 1.0);
                let read = Rect::from_min_max(whole.min, Pos2::new(edge, whole.bottom()));
                let seen = painter.with_clip_rect(read.intersect(painter.clip_rect()));
                self.things(&seen, SIGNAL.linear_multiply(0.06), SIGNAL);
                painter.vline(edge, whole.y_range(), Stroke::new(2.0, TEXT));
            }
            Scene::Picture => {
                painter.rect_filled(self.picture(), 2.0, INK);
            }
        }
    }

    /// The door, the picture and the shelf.
    fn things(&self, painter: &Painter, fill: Color32, line: Color32) {
        for thing in [DOOR, FRAME, SHELF] {
            let edge = Stroke::new(1.5, line);
            painter.rect(self.rect(thing), 0.0, fill, edge, StrokeKind::Inside);
        }
        painter.circle_filled(self.at(396.0, 240.0), 3.0 * self.scale, line);
    }

    /// Where the light would fall.
    fn dashes(&self, painter: &Painter) {
        let r = self.rect(LIGHT);
        let round = [
            r.left_top(),
            r.right_top(),
            r.right_bottom(),
            r.left_bottom(),
            r.left_top(),
        ];
        painter.extend(Shape::dashed_line(
            &round,
            Stroke::new(1.5, MUTED.gamma_multiply(0.6)),
            7.0,
            7.0,
        ));
    }

    /// The light on its way from the projector to the wall, fainter as it widens.
    fn cone(&self, painter: &Painter) {
        let near = WARM[0].linear_multiply(0.24);
        let far = WARM[0].linear_multiply(0.02);
        let mut mesh = Mesh::default();
        for (x, y, colour) in [
            (LIGHT[0], LIGHT[1] + LIGHT[3], far),
            (LIGHT[0] + LIGHT[2], LIGHT[1] + LIGHT[3], far),
            (594.0, 392.0, near),
            (566.0, 392.0, near),
        ] {
            mesh.colored_vertex(self.at(x, y), colour);
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(Shape::mesh(mesh));
    }

    /// The warm light between four corners, brightest in its middle.
    fn warm(&self, corners: [[f32; 2]; 4]) -> Shape {
        const ACROSS: u32 = 16;
        const DOWN: u32 = 8;
        let [tl, tr, br, bl] = corners.map(|c| self.on_light(c));
        let mut mesh = Mesh::default();
        for j in 0..=DOWN {
            for i in 0..=ACROSS {
                let (u, v) = (i as f32 / ACROSS as f32, j as f32 / DOWN as f32);
                let top = tl + (tr - tl) * u;
                let bottom = bl + (br - bl) * u;
                let off = Vec2::new(u - 0.5, v - 0.5).length() / 0.707;
                mesh.colored_vertex(top + (bottom - top) * v, warmth(off));
            }
        }
        for j in 0..DOWN {
            for i in 0..ACROSS {
                let a = j * (ACROSS + 1) + i;
                let below = a + ACROSS + 1;
                mesh.add_triangle(a, a + 1, below);
                mesh.add_triangle(a + 1, below + 1, below);
            }
        }
        Shape::mesh(mesh)
    }

    /// A camera on its stand, beside the wall.
    fn camera(&self, painter: &Painter) {
        let leg = Stroke::new(1.5, MUTED);
        for x in [966.0, 980.0, 994.0] {
            painter.line_segment([self.at(980.0, 318.0), self.at(x, 360.0)], leg);
        }
        let body = self.rect([954.0, 282.0, 52.0, 36.0]);
        painter.rect(body, 4.0, RAISED, leg, StrokeKind::Inside);
        let eye = self.at(980.0, 300.0);
        painter.circle(eye, 10.0 * self.scale, INK, Stroke::new(2.0, SIGNAL));
    }
}

/// The warm light's colour `off` from its middle, 0 to 1.
fn warmth(off: f32) -> Color32 {
    let (from, to, share) = if off < 0.6 {
        (WARM[0], WARM[1], off / 0.6)
    } else {
        (WARM[1], WARM[2], (off - 0.6) / 0.4)
    };
    let share = share.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * share) as u8;
    Color32::from_rgb(
        mix(from.r(), to.r()),
        mix(from.g(), to.g()),
        mix(from.b(), to.b()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_fits_its_place_and_a_corner_is_found_again_where_it_is_drawn() {
        for size in [Vec2::new(1280.0, 400.0), Vec2::new(300.0, 500.0)] {
            let place = Rect::from_min_size(Pos2::new(20.0, 60.0), size);
            let room = Room::within(place);
            assert!(place
                .expand(0.5)
                .contains_rect(room.rect([0.0, 0.0, SIZE.x, SIZE.y,])));
            for at in [[0.0, 0.0], [0.25, 0.9], [1.0, 1.0]] {
                let [x, y] = room.share(room.on_light(at));
                assert!((x - at[0]).abs() < 1e-3 && (y - at[1]).abs() < 1e-3);
            }
            let outside = room.share(Pos2::new(-900.0, 9000.0));
            assert!(outside[0] <= 0.0 && outside[1] >= 1.0);
        }
    }

    #[test]
    fn the_light_is_brightest_in_its_middle() {
        let sum = |c: Color32| u32::from(c.r()) + u32::from(c.g()) + u32::from(c.b());
        let along: Vec<u32> = (0..=10).map(|i| sum(warmth(i as f32 / 10.0))).collect();
        assert!(along.windows(2).all(|w| w[0] > w[1]), "{along:?}");
    }
}
