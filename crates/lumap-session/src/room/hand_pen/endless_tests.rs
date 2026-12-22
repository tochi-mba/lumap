#![allow(clippy::unwrap_used)]

use super::*;

const SIZE: (u32, u32) = (640, 360);

/// A drawing and its clock, 30 frames a second.
struct Wall {
    drawing: Endless,
    t: f64,
}

impl Wall {
    fn new() -> Self {
        Self {
            drawing: Endless::new(SIZE.0, SIZE.1),
            t: 0.0,
        }
    }

    fn wait(&mut self, seconds: f64) {
        for _ in 0..(seconds * 30.0).round() as u32 {
            self.t += 1.0 / 30.0;
            self.drawing.step(self.t);
        }
    }

    fn line(&mut self, points: &[Vec2]) {
        for p in points {
            self.drawing.pen(Some(*p), self.t);
        }
        self.drawing.pen(None, self.t);
    }

    /// Zooms to `depth` about the pixel `at`, and waits until it is there.
    fn zoom(&mut self, at: Vec2, depth: f64) {
        let far = (depth - self.drawing.depth()).abs();
        self.drawing.grab(at);
        self.drawing.carry(at, depth);
        self.wait(far / FASTEST + 5.0);
    }

    /// The pixels the points of a stroke are at now.
    fn pixels(&self, stroke: usize) -> Vec<Vec2> {
        let stroke = &self.drawing.strokes[stroke];
        let view = self.drawing.view;
        let points = stroke.points.iter();
        points
            .map(|p| {
                let place = moved(stroke.anchor, exact(*p, stroke.depth));
                view.pixel(place, self.drawing.size())
            })
            .collect()
    }

    fn picture(&self) -> Rgba {
        let mut out = Rgba::default();
        self.drawing.render(&mut out);
        assert_eq!((out.width, out.height), SIZE);
        out
    }
}

/// How much light the pixel at `(x, y)` gives.
fn light(picture: &Rgba, x: u32, y: u32) -> u8 {
    picture.data[((y * picture.width + x) * 4 + 3) as usize]
}

fn lit(picture: &Rgba) -> usize {
    picture.data.chunks_exact(4).filter(|p| p[3] > 0).count()
}

fn row(y: f64) -> Vec<Vec2> {
    (0..5)
        .map(|i| Vec2::new(300.0 + f64::from(i) * 10.0, y))
        .collect()
}

fn near(got: &[Vec2], want: &[Vec2]) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert!(g.distance(*w) < 0.01, "{got:?} is not {want:?}");
    }
}

#[test]
fn lines_drawn_forty_doublings_apart_stay_where_they_were_drawn() {
    let mut wall = Wall::new();
    let about = Vec2::new(333.0, 171.0);
    let rows = [row(100.0), row(180.0), row(260.0)];
    for (i, depth) in [0.0, 40.0, 80.0].into_iter().enumerate() {
        wall.zoom(about, depth);
        assert_eq!(lit(&wall.picture()), 0, "clean dark at {depth}");
        wall.line(&rows[i]);
        near(&wall.pixels(i), &rows[i]);
    }
    for (i, depth) in [80.0, 40.0, 0.0].into_iter().enumerate() {
        let stroke = 2 - i;
        wall.zoom(about, depth);
        near(&wall.pixels(stroke), &rows[stroke]);
        let at = rows[stroke][2];
        assert!(light(&wall.picture(), at.x as u32, at.y as u32) > 100);
    }
}

#[test]
fn a_zoom_keeps_what_is_between_the_hands_and_grows_the_rest_round_it() {
    let mut wall = Wall::new();
    wall.line(&[Vec2::new(400.0, 100.0), Vec2::new(410.0, 100.0)]);
    wall.zoom(Vec2::new(400.0, 100.0), 3.0);
    near(
        &wall.pixels(0),
        &[Vec2::new(400.0, 100.0), Vec2::new(480.0, 100.0)],
    );
}

#[test]
fn the_wall_never_doubles_in_less_than_half_a_second() {
    let mut wall = Wall::new();
    wall.wait(0.1);
    wall.drawing.grab(Vec2::new(320.0, 180.0));
    wall.drawing.carry(Vec2::new(320.0, 180.0), 10.0);
    wall.wait(1.0);
    let depth = wall.drawing.depth();
    assert!((1.9..=2.01).contains(&depth), "{depth}");
    // A computer that stood still for a minute does not leap either.
    wall.t += 60.0;
    wall.drawing.step(wall.t);
    assert!(wall.drawing.depth() - depth < 0.21);
    // The hands are gone since, and the zoom they asked for is finished.
    wall.wait(10.0);
    assert!((wall.drawing.depth() - 10.0).abs() < 1e-6);
}

#[test]
fn the_drawing_cannot_be_pushed_away_or_zoomed_past_its_ends() {
    let mut wall = Wall::new();
    let middle = Vec2::new(320.0, 180.0);
    wall.zoom(middle, 500.0);
    assert!((wall.drawing.depth() - DEEPEST).abs() < 1e-6);
    wall.zoom(middle, -500.0);
    assert!((wall.drawing.depth() - OUTERMOST).abs() < 1e-6);
    wall.line(&row(180.0));
    wall.drawing.grab(middle);
    wall.drawing.carry(Vec2::new(1e6, -1e6), OUTERMOST);
    wall.wait(5.0);
    let (view, d) = (wall.drawing.view, &wall.drawing);
    for axis in 0..2 {
        assert!((d.lo[axis]..=d.hi[axis]).contains(&view.centre[axis]));
    }
    let shown = wall.pixels(0);
    assert!(
        shown.iter().any(|p| p.distance(middle) < 100.0),
        "{shown:?}"
    );
}

#[test]
fn a_pull_far_off_the_wall_stops_at_the_edge_it_was_made_to() {
    let mut wall = Wall::new();
    wall.zoom(Vec2::new(320.0, 180.0), OUTERMOST);
    wall.line(&row(180.0));
    // What is held is left of the middle, so the middle goes further that way than an `i128` has.
    wall.drawing.grab(Vec2::new(300.0, 180.0));
    wall.drawing.carry(Vec2::new(1e6, 180.0), OUTERMOST);
    wall.wait(5.0);
    assert_eq!(wall.drawing.view.centre[0], wall.drawing.lo[0]);
}

#[test]
fn the_way_home_goes_through_the_dark_to_the_first_stroke() {
    let mut wall = Wall::new();
    let about = Vec2::new(333.0, 171.0);
    wall.zoom(about, 5.0);
    wall.line(&row(100.0));
    wall.zoom(about, 60.0);
    wall.line(&row(200.0));
    wall.drawing.go_home();
    wall.wait(1.0);
    let dark = wall.picture();
    assert!(dark.data.chunks_exact(4).all(|p| p[3] < 20));
    wall.line(&row(300.0));
    assert_eq!(wall.drawing.strokes.len(), 2, "nothing is drawn on the way");
    wall.wait(1.2);
    near(&wall.pixels(0), &row(100.0));
    assert!(light(&wall.picture(), 320, 100) > 100);
    wall.line(&row(300.0));
    assert_eq!(wall.drawing.strokes.len(), 3);
}

#[test]
fn a_drawing_seen_from_far_out_is_a_small_mark() {
    let mut wall = Wall::new();
    wall.line(&row(180.0));
    wall.zoom(Vec2::new(320.0, 180.0), -8.0);
    let picture = wall.picture();
    assert_eq!(lit(&picture), 1);
    assert!(picture.data.chunks_exact(4).any(|p| p[3] > 100));
}

#[test]
fn more_strokes_than_one_canvas_holds_are_all_on_the_wall() {
    let mut wall = Wall::new();
    let dots: Vec<(u32, u32)> = (0..30)
        .flat_map(|x| (0..20).map(move |y| (20 + x * 20, 10 + y * 17)))
        .collect();
    assert!(dots.len() > 512);
    for (x, y) in &dots {
        wall.line(&[Vec2::new(f64::from(*x) + 0.5, f64::from(*y) + 0.5)]);
    }
    let picture = wall.picture();
    let dark: Vec<_> = dots
        .iter()
        .filter(|(x, y)| light(&picture, *x, *y) <= 100)
        .collect();
    assert!(dark.is_empty(), "{dark:?}");
}

#[test]
fn a_line_zoomed_into_has_no_gaps() {
    let mut wall = Wall::new();
    let line: Vec<Vec2> = (0..9)
        .map(|i| Vec2::new(200.0 + f64::from(i) * 30.0, 180.0))
        .collect();
    wall.line(&line);
    wall.zoom(Vec2::new(320.0, 180.0), 3.0);
    let picture = wall.picture();
    for x in (0..SIZE.0).step_by(5) {
        assert!(light(&picture, x, 180) > 100, "dark at {x}");
    }
}

#[test]
fn a_line_taken_back_is_gone_and_the_ones_before_it_stay() {
    let mut wall = Wall::new();
    wall.line(&row(100.0));
    let before = wall.drawing.mark();
    wall.line(&row(200.0));
    wall.drawing.take_back(before);
    let picture = wall.picture();
    assert!(light(&picture, 320, 100) > 100);
    assert_eq!(light(&picture, 320, 200), 0);
}

#[test]
fn a_new_colour_carries_the_line_on_and_leaves_what_is_drawn() {
    let mut wall = Wall::new();
    let ink = |color| Ink { color, size: 8.0 };
    let points = [200.0, 260.0, 320.0].map(|x| Vec2::new(x, 180.0));
    wall.drawing.set_ink(ink([1.0, 0.0, 0.0, 1.0]));
    wall.drawing.pen(Some(points[0]), 0.0);
    wall.drawing.pen(Some(points[1]), 0.0);
    wall.drawing.set_ink(ink([0.0, 0.0, 1.0, 1.0]));
    wall.drawing.pen(Some(points[2]), 0.0);
    wall.drawing.pen(None, 0.0);
    near(&wall.pixels(0), &points[..2]);
    near(&wall.pixels(1), &points[1..]);
    // Beside the white-hot core each half has its own colour.
    let picture = wall.picture();
    let colour = |x: usize| {
        let i = (184 * SIZE.0 as usize + x) * 4;
        (picture.data[i], picture.data[i + 2])
    };
    let (red, blue) = (colour(220), colour(300));
    assert!(red.0 > red.1 && blue.1 > blue.0, "{red:?} {blue:?}");
}
