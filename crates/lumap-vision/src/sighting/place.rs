//! Lays the squares over the spots that follow the rhythm: where in the camera's picture the
//! projection is, which way up, and what became of each square.

use super::follow::Follow;
use super::{Answer, Patchwork, Side, Square, Turn};
use super::{ACROSS, COLS, DOWN, ROWS, SPOTS, SQUARES};
use lumap_core::geom::{Homography, Vec2};

/// How well the spots must lie as the squares do.
const FITS: f64 = 0.6;
/// Two ways up whose fit differs by less than this are told apart by nobody.
const CLEARLY: f64 = 0.06;
/// Squares in view under which a view gives neither direction nor place for sure.
const ENOUGH: usize = 9;
/// Squares seen under which nothing is said at all: a block of two by two light and dark squares
/// is also how a room lit from one corner looks, sharp edges and all.
const FEWEST: usize = 6;
/// How much light a spot beside the edge of a square must have next to one in the middle. In
/// 150 made-up rooms light thrown back had 0.62 at the most; projected light had less than this
/// in 4 of 150, all with the projection blurred, which is why that reads as doubt.
const SHARP: f64 = 0.65;
/// Spots beside an edge, and spots in the middle of a square, that a measure of it takes.
const MEASURED: usize = 4;
/// Of the 25 places a square is read at, those that must lie in the picture for it to be in view.
const IN_VIEW: usize = 13;
/// And those that lumap's own drawing must leave free for it to be read. What a smaller rest says
/// is mostly the light of the square beside it: with 4, on a wall over half of the picture each
/// way, a square could stay dark for six seconds after what stood before it had gone.
const READABLE: usize = 10;
/// Spots the projection may stick out of the picture and still count as inside.
const SLACK: f64 = 0.6;
/// Squares wider for their height than they are, and narrower: a wall seen from the side.
const LEANS: [f64; 5] = [0.6, 0.77, 1.0, 1.3, 1.65];
/// The corners moved together while the fit is made better: all, each side, each corner.
const SETS: [&[usize]; 9] = [
    &[0, 1, 2, 3],
    &[0, 1],
    &[1, 2],
    &[2, 3],
    &[3, 0],
    &[0],
    &[1],
    &[2],
    &[3],
];
const WAYS: [(f64, f64); 4] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)];

/// Where the squares lie.
pub(super) struct Laid {
    pub(super) squares: [Square; SQUARES],
    pub(super) off: Vec<Side>,
    pub(super) turn: Option<Turn>,
    /// Best-fitting orientation, even when fewer than `ENOUGH` squares are in view.
    pub(super) raw_turn: Turn,
    /// `0..=1` both ways.
    pub(super) corners: [Vec2; 4],
}

impl Laid {
    pub(super) fn answer(&self) -> Answer {
        if self.off.is_empty() && self.squares.iter().all(|s| *s == Square::Seen) {
            Answer::All
        } else {
            Answer::Part
        }
    }
}

/// The projection's corners in spots, from its own top left clockwise, and how well they fit.
#[derive(Clone, Copy)]
struct Fit {
    quad: [Vec2; 4],
    turn: Turn,
    score: f64,
}

/// What laying the squares over the spots gave.
pub(super) enum Found {
    /// The spots lie as the squares do.
    Laid(Laid),
    /// They lie some other way.
    Nothing,
    /// They could be the squares, or light thrown back by the room: it fades from one side to
    /// the other, or too little of it is in view to say.
    Unclear,
}

/// Lays `patchwork` over `follow`. `aspect` is the picture's width over its height, `before` what
/// was said of the squares last, for those that lumap's own drawing covers now.
pub(super) fn lay(
    follow: &Follow,
    patchwork: &Patchwork,
    aspect: f64,
    before: Option<&[Square; SQUARES]>,
) -> Found {
    let spots = Spots::new(&follow.how, &follow.skip);
    // One spot is this much wider than it is high.
    let wide = aspect * DOWN as f64 / ACROSS as f64;
    let mut fits: Vec<Fit> = turns()
        .map(|turn| refine(roughly(&spots, patchwork, turn, wide), &spots, patchwork))
        .collect();
    fits.sort_by(|a, b| b.score.total_cmp(&a.score));
    let (best, next) = (fits[0], fits[1]);
    if best.score < FITS {
        return Found::Nothing;
    }
    let squares = squares(&best, &spots, patchwork, before);
    let in_view = squares.iter().filter(|s| **s != Square::OutOfView).count();
    let seen = squares.iter().filter(|s| **s == Square::Seen).count();
    if seen < FEWEST {
        return Found::Unclear;
    }
    // Large squares fit anything that is light on one side and dark on the other, so the edges
    // between them decide. Squares too small for that are many, and nothing else lies like them.
    match sharp(&best, follow, patchwork, &squares) {
        Some(true) => {}
        None if seen >= ENOUGH => {}
        _ => return Found::Unclear,
    }
    let sure = in_view >= ENOUGH && best.score - next.score >= CLEARLY;
    Found::Laid(Laid {
        squares,
        off: off(&best.quad),
        turn: sure.then_some(best.turn),
        raw_turn: best.turn,
        corners: best
            .quad
            .map(|p| Vec2::new(p.x / ACROSS as f64, p.y / DOWN as f64)),
    })
}

/// The eight ways a picture can be turned and mirrored.
fn turns() -> impl Iterator<Item = Turn> {
    [false, true]
        .into_iter()
        .flat_map(|mirrored| (0..4).map(move |quarters| Turn { quarters, mirrored }))
}

/// The spots that follow the rhythm, with sums that give any rectangle's at once.
struct Spots<'a> {
    how: &'a [f64],
    skip: &'a [bool],
    sums: Vec<f64>,
    counts: Vec<f64>,
    /// The root of the sum of their squares.
    size: f64,
}

impl<'a> Spots<'a> {
    fn new(how: &'a [f64], skip: &'a [bool]) -> Self {
        let across = ACROSS + 1;
        let mut sums = vec![0.0; across * (DOWN + 1)];
        let mut counts = vec![0.0; across * (DOWN + 1)];
        let mut sum_sq = 0.0;
        for y in 0..DOWN {
            for x in 0..ACROSS {
                let idx = y * ACROSS + x;
                let masked = skip.get(idx).copied().unwrap_or(false);
                let val = if masked { 0.0 } else { how[idx] };
                let cnt = if masked { 0.0 } else { 1.0 };
                sum_sq += val * val;
                sums[(y + 1) * across + x + 1] =
                    val + sums[y * across + x + 1] + sums[(y + 1) * across + x]
                        - sums[y * across + x];
                counts[(y + 1) * across + x + 1] =
                    cnt + counts[y * across + x + 1] + counts[(y + 1) * across + x]
                        - counts[y * across + x];
            }
        }
        Self {
            how,
            skip,
            sums,
            counts,
            size: sum_sq.sqrt().max(1e-9),
        }
    }

    fn is_skipped(&self, spot: usize) -> bool {
        self.skip.get(spot).copied().unwrap_or(false)
    }

    /// The sum of the unmasked spots between two corners, and how many there are.
    fn within(&self, a: Vec2, b: Vec2) -> (f64, f64) {
        let on = |v: f64, most: usize| v.round().clamp(0.0, most as f64) as usize;
        let (x0, x1) = (on(a.x.min(b.x), ACROSS), on(a.x.max(b.x), ACROSS));
        let (y0, y1) = (on(a.y.min(b.y), DOWN), on(a.y.max(b.y), DOWN));
        let sum = |x: usize, y: usize| self.sums[y * (ACROSS + 1) + x];
        let cnt = |x: usize, y: usize| self.counts[y * (ACROSS + 1) + x];
        (
            sum(x1, y1) - sum(x0, y1) - sum(x1, y0) + sum(x0, y0),
            cnt(x1, y1) - cnt(x0, y1) - cnt(x1, y0) + cnt(x0, y0),
        )
    }
}

/// The corners of a box from its top left, as the projection's own corners lie in it.
fn turned(at: Vec2, size: Vec2, turn: Turn) -> [Vec2; 4] {
    let corners = [
        at,
        Vec2::new(at.x + size.x, at.y),
        at + size,
        Vec2::new(at.x, at.y + size.y),
    ];
    let order: [usize; 4] = if turn.mirrored {
        [1, 0, 3, 2]
    } else {
        [0, 1, 2, 3]
    };
    order.map(|i| corners[(i + usize::from(turn.quarters)) % 4])
}

/// The best upright rectangle of squares, of every size and place.
fn roughly(spots: &Spots<'_>, patchwork: &Patchwork, turn: Turn, wide: f64) -> Fit {
    let sideways = turn.quarters % 2 == 1;
    let (across, down) = if sideways { (ROWS, COLS) } else { (COLS, ROWS) };
    // A square of a 16:9 projector is a little wider than high.
    let shape = 16.0 / 9.0 * ROWS as f64 / COLS as f64;
    let shape = if sideways { 1.0 / shape } else { shape } / wide;
    let mut best = Fit {
        quad: turned(Vec2::new(0.0, 0.0), Vec2::new(1.0, 1.0), turn),
        turn,
        score: 0.0,
    };
    for size in 0..16 {
        let high = 1.3 * 1.16f64.powi(size);
        for lean in LEANS {
            let square = Vec2::new(high * shape * lean, high);
            if square.x < 1.2 || square.x > ACROSS as f64 / 2.0 {
                continue;
            }
            let whole = Vec2::new(square.x * across as f64, square.y * down as f64);
            let step = Vec2::new((square.x / 3.0).max(0.5), (square.y / 3.0).max(0.5));
            // At least two squares each way are in the picture.
            let from = square * 2.0 - whole;
            let to = Vec2::new(ACROSS as f64, DOWN as f64) - square * 2.0;
            let mut at = from;
            while at.y <= to.y {
                at.x = from.x;
                while at.x <= to.x {
                    let quad = turned(at, whole, turn);
                    let score = boxed(spots, patchwork, &quad);
                    if score > best.score {
                        best = Fit { quad, turn, score };
                    }
                    at.x += step.x;
                }
                at.y += step.y;
            }
        }
    }
    best
}

/// How well the spots agree with the squares of an upright rectangle: `1` when every spot in it
/// follows its own square and none outside it follows anything.
fn boxed(spots: &Spots<'_>, patchwork: &Patchwork, quad: &[Vec2; 4]) -> f64 {
    let (right, down) = (quad[1] - quad[0], quad[3] - quad[0]);
    let corner = |col: usize, row: usize| {
        quad[0] + right * (col as f64 / COLS as f64) + down * (row as f64 / ROWS as f64)
    };
    let (mut agree, mut covered) = (0.0, 0.0);
    for row in 0..ROWS {
        for col in 0..COLS {
            let (sum, n) = spots.within(corner(col, row), corner(col + 1, row + 1));
            agree += sum * patchwork.sign(row * COLS + col);
            covered += n;
        }
    }
    if covered < 12.0 {
        return 0.0;
    }
    agree / (spots.size * f64::sqrt(covered))
}

/// Which square the middle of a spot lies in, when the projection covers it.
fn square_at(map: &Homography, spot: usize) -> Option<usize> {
    let middle = Vec2::new((spot % ACROSS) as f64 + 0.5, (spot / ACROSS) as f64 + 0.5);
    let p = map.unmap(middle)?;
    let inside = (0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y);
    inside.then(|| (p.y * ROWS as f64) as usize * COLS + (p.x * COLS as f64) as usize)
}

/// [`boxed`] for any four corners.
fn leaning(spots: &Spots<'_>, patchwork: &Patchwork, quad: &[Vec2; 4]) -> f64 {
    let Ok(map) = Homography::unit_square_to(*quad) else {
        return 0.0;
    };
    let (mut agree, mut covered) = (0.0, 0.0);
    for spot in 0..SPOTS {
        if spots.is_skipped(spot) {
            continue;
        }
        if let Some(square) = square_at(&map, spot) {
            agree += spots.how[spot] * patchwork.sign(square);
            covered += 1.0;
        }
    }
    if covered < 12.0 {
        return 0.0;
    }
    agree / (spots.size * f64::sqrt(covered))
}

/// Moves the whole, each side and each corner while that fits better: a wall is seldom seen
/// straight.
fn refine(rough: Fit, spots: &Spots<'_>, patchwork: &Patchwork) -> Fit {
    let mut fit = Fit {
        score: leaning(spots, patchwork, &rough.quad),
        ..rough
    };
    for step in [2.0, 1.0, 0.5, 0.25] {
        for _ in 0..4 {
            let before = fit.score;
            for (set, (dx, dy)) in SETS.iter().flat_map(|s| WAYS.map(|w| (s, w))) {
                let mut quad = fit.quad;
                for corner in *set {
                    quad[*corner] = quad[*corner] + Vec2::new(dx, dy) * step;
                }
                let score = leaning(spots, patchwork, &quad);
                if score > fit.score + 1e-9 {
                    fit = Fit { quad, score, ..fit };
                }
            }
            if fit.score <= before {
                break;
            }
        }
    }
    fit
}

/// The spots of the picture that the middle of `square` falls on. Its edges share their spots
/// with the next one.
fn middle_of(map: &Homography, square: usize) -> impl Iterator<Item = usize> + '_ {
    let (col, row) = ((square % COLS) as f64, (square / COLS) as f64);
    let at = |n: i32| 0.2 + 0.6 * f64::from(n) / 4.0;
    (0..25).filter_map(move |i| {
        let p = Vec2::new(
            (col + at(i % 5)) / COLS as f64,
            (row + at(i / 5)) / ROWS as f64,
        );
        let p = map.map(p)?;
        let inside = (0.0..ACROSS as f64).contains(&p.x) && (0.0..DOWN as f64).contains(&p.y);
        inside.then(|| p.y as usize * ACROSS + p.x as usize)
    })
}

/// The squares in the picture of which too little is left to read when the spots `skip` are
/// left out. `corners` are the projection's, `0..=1` both ways.
pub(super) fn covered(corners: &[Vec2; 4], skip: &[bool]) -> [bool; SQUARES] {
    let spots = corners.map(|p| Vec2::new(p.x * ACROSS as f64, p.y * DOWN as f64));
    let Ok(map) = Homography::unit_square_to(spots) else {
        return [false; SQUARES];
    };
    std::array::from_fn(|square| {
        let all = middle_of(&map, square).count();
        let left = middle_of(&map, square)
            .filter(|s| !skip.get(*s).copied().unwrap_or(false))
            .count();
        all >= IN_VIEW && left < READABLE
    })
}

/// What became of each square.
fn squares(
    fit: &Fit,
    spots: &Spots<'_>,
    patchwork: &Patchwork,
    before: Option<&[Square; SQUARES]>,
) -> [Square; SQUARES] {
    let mut out = [Square::OutOfView; SQUARES];
    let Ok(map) = Homography::unit_square_to(fit.quad) else {
        return out;
    };
    for (square, state) in out.iter_mut().enumerate() {
        // Masked spots (steady dots/rings/text) are left out of the sum so they never make a lit
        // square look dark.
        let (mut inside, mut unmasked, mut follows) = (0, 0, 0.0);
        for spot in middle_of(&map, square) {
            inside += 1;
            if !spots.is_skipped(spot) {
                unmasked += 1;
                follows += spots.how[spot];
            }
        }
        if inside >= IN_VIEW && unmasked >= READABLE {
            *state = if follows * patchwork.sign(square) / unmasked as f64 >= 0.35 {
                Square::Seen
            } else {
                Square::Dark
            };
        } else if inside >= IN_VIEW {
            // It lies in the picture, under what lumap draws there itself: nothing is read of it
            // now, so what was said of it last stands until it is.
            *state = before.map_or(Square::OutOfView, |b| b[square]);
        }
    }
    out
}

/// The edges of the picture that a projection with these corners runs off.
fn off(quad: &[Vec2; 4]) -> Vec<Side> {
    let (right, bottom) = (ACROSS as f64 + SLACK, DOWN as f64 + SLACK);
    [
        (quad.iter().any(|p| p.x < -SLACK), Side::Left),
        (quad.iter().any(|p| p.x > right), Side::Right),
        (quad.iter().any(|p| p.y < -SLACK), Side::Top),
        (quad.iter().any(|p| p.y > bottom), Side::Bottom),
    ]
    .into_iter()
    .filter_map(|(is, side)| is.then_some(side))
    .collect()
}

/// Whether the light changes sides at once where a light square meets a dark one, as projected
/// light does, and not little by little, as light thrown back by a room does. `None` when too
/// few such edges are in view, or the squares are too small, to say.
fn sharp(
    fit: &Fit,
    follow: &Follow,
    patchwork: &Patchwork,
    squares: &[Square; SQUARES],
) -> Option<bool> {
    let map = Homography::unit_square_to(fit.quad).ok()?;
    let at: Vec<Option<usize>> = (0..SPOTS).map(|s| square_at(&map, s)).collect();
    let at = &at;
    let (mut near, mut middle) = (Vec::new(), Vec::new());
    for spot in (0..SPOTS).filter(|s| {
        !follow.skip.get(*s).copied().unwrap_or(false)
            && (2..ACROSS - 2).contains(&(s % ACROSS))
            && (2..DOWN - 2).contains(&(s / ACROSS))
    }) {
        let Some(own) = at[spot].filter(|s| squares[*s] == Square::Seen) else {
            continue;
        };
        let others = |step: usize| {
            [
                spot - step,
                spot + step,
                spot - step * ACROSS,
                spot + step * ACROSS,
            ]
            .into_iter()
            .filter_map(move |n| at[n])
            .filter(move |o| *o != own)
        };
        // A spot right at the edge is shared by both squares and says nothing.
        if others(1).next().is_some() {
            continue;
        }
        let light = follow.light[spot].abs();
        if others(2)
            .any(|o| squares[o] == Square::Seen && patchwork.sign(o) * patchwork.sign(own) < 0.0)
        {
            near.push(light);
        } else if others(2).next().is_none() {
            middle.push(light);
        }
    }
    if near.len() < MEASURED || middle.len() < MEASURED {
        return None;
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    Some(mean(&near) >= SHARP * mean(&middle))
}
