//! Where text reads well in a scanned room: the largest upright rectangle that lies wholly on
//! one real thing, flat, lit and in focus, with room to spare on every side.
//!
//! Every place comes from the scan, never from a list of likely boxes. The owner's own surfaces
//! come first (they say what the things of the room are better than any scan), then the faces
//! the scan found and the wall behind them. Each thing is laid out in up to 96 by 96 cells; a
//! cell is clear when the camera read it, it lies on the thing's plane with no step of the room
//! through it, nothing else stands there, and the light and focus measured there carry text.
//!
//! The search is pure and gives the same answer every time. Its cost is one plane fit (some 500
//! readings) and at most 9,000 cells a thing, estimated at a few milliseconds each, so a room of
//! twenty things is looked at again only when the scan or the surfaces change.

mod board;
mod room;
mod things;

use super::ScanData;
use board::{Board, Cell, Rect};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::project::Surface;
use lumap_vision::focus::Band;
use room::{Plane, Room};
use things::Thing;

/// The most places offered.
pub const MOST_PLACES: usize = 5;
/// The most of them on one thing, so that a long wall does not use them all up.
const ON_ONE_THING: usize = 2;
/// What a place on a thing only the scan found counts beside one on the owner's own surface.
const ONLY_FOUND: f64 = 0.55;
/// What a place counts where nothing says how sharp the picture is.
const FOCUS_UNKNOWN: f64 = 0.75;
/// Text this share of the picture's height is as big as it needs to be.
const BIG: f64 = 0.25;
/// A thing is looked at whole, and once more with only its best part: the cells that read at
/// least this share of its best.
const BEST_PART: f64 = 0.7;
/// A place over this share of its thing's width or height is not said to be on one side.
const MOST_OF_IT: f64 = 0.62;

/// One place where text reads well.
#[derive(Debug, Clone, PartialEq)]
pub struct TextPlace {
    /// The projector whose picture it is in.
    pub projector: String,
    /// Its corners in shares of that picture: top left, top right, bottom right, bottom left.
    pub corners: [Vec2; 4],
    /// The owner's surface it lies on, `None` on something only the scan found.
    pub surface: Option<String>,
    /// What it is called: `"On the door, upper half"`.
    pub name: String,
    /// Why text reads there, in a few words: `"sharp, bright, wide"`.
    pub words: String,
    /// How it ranks against the others, 0 to 1. A rank, not a measurement: never shown.
    pub score: f64,
}

/// The places found, best first, or why there are none.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextPlaces {
    /// At most [`MOST_PLACES`], none over another.
    pub places: Vec<TextPlace>,
    /// With no places: one sentence saying why, and what helps.
    pub why_none: Option<String>,
}

/// A place found on the board of the thing `on`.
struct Found {
    on: usize,
    rect: Rect,
    corners: [Vec2; 4],
    score: f64,
    words: String,
}

/// A thing with its plane and its cells.
struct Laid<'a> {
    thing: Thing<'a>,
    plane: Plane,
    board: Board,
    used: usize,
}

/// The places in `scan`'s room for text at least `min_height_px` projector pixels high. `showing`
/// is the surface that shows the text now, and `given` the names the user gave the scan's found
/// faces, by their place in the list.
#[must_use]
pub fn find(
    scan: &ScanData,
    surfaces: &[Surface],
    showing: Option<&str>,
    given: &dyn Fn(usize) -> Option<String>,
    min_height_px: u32,
) -> TextPlaces {
    if scan.map.proj_w == 0 || scan.map.proj_h == 0 {
        return TextPlaces {
            places: Vec::new(),
            why_none: Some(Lacks::Reading.say().into()),
        };
    }
    let room = Room::new(scan);
    let least = room.least_height(0.0).max(f64::from(min_height_px));
    let mut laid = lay_out(&room, things::all(&room, surfaces, showing, given));
    let mut places: Vec<TextPlace> = Vec::new();
    while places.len() < MOST_PLACES {
        let mut best: Option<Found> = None;
        for (on, l) in laid.iter().enumerate() {
            if l.used >= ON_ONE_THING {
                continue;
            }
            if let Some(f) = best_on(&room, l, on, least) {
                if best.as_ref().is_none_or(|b| f.score > b.score) {
                    best = Some(f);
                }
            }
        }
        let Some(found) = best else {
            break;
        };
        laid[found.on].used += 1;
        let taken = Mask::window(found.corners.to_vec());
        let name = name_of(&laid[found.on], found.rect, &places);
        for l in &mut laid {
            l.board.take(&taken);
        }
        let size = room.size();
        places.push(TextPlace {
            projector: scan.projector.clone(),
            corners: found.corners.map(|c| Vec2::new(c.x / size.x, c.y / size.y)),
            surface: laid[found.on].thing.surface.map(|s| s.id.clone()),
            name,
            words: found.words,
            score: found.score,
        });
    }
    places.sort_by(|a, b| b.score.total_cmp(&a.score));
    let why_none = places
        .is_empty()
        .then(|| lacks(&laid, least).say().to_string());
    TextPlaces { places, why_none }
}

/// Whether text at least `min_height_px` projector pixels high reads on `surface`: the best
/// place for it there, cut-outs and all.
#[must_use]
pub fn on_surface(scan: &ScanData, surface: &Surface, min_height_px: u32) -> Option<TextPlace> {
    if surface.output != scan.projector || scan.map.proj_w == 0 || scan.map.proj_h == 0 {
        return None;
    }
    let room = Room::new(scan);
    let size = room.size();
    let least = room.least_height(0.0).max(f64::from(min_height_px));
    let laid = lay_out(&room, vec![Thing::own(surface, size)]);
    let l = laid.first()?;
    let found = best_on(&room, l, 0, least)?;
    Some(TextPlace {
        projector: scan.projector.clone(),
        corners: found.corners.map(|c| Vec2::new(c.x / size.x, c.y / size.y)),
        surface: Some(surface.id.clone()),
        name: name_of(l, found.rect, &[]),
        words: found.words,
        score: found.score,
    })
}

/// What the scan measured of one face with `points` round it, projector pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// How sharp the picture is on it, 0 to 1; `None` when the scan did not measure focus there.
    pub sharp: Option<f64>,
    /// The share of it that lies on one plane, 0 to 1; `None` when too little of it was read.
    pub flat: Option<f64>,
    /// The largest upright rectangle on it, in projector pixels.
    pub rectangle: Option<[Vec2; 4]>,
}

/// Measures the face with `points` round it.
#[must_use]
pub fn measure_face(scan: &ScanData, points: &[Vec2]) -> Face {
    let room = Room::new(scan);
    let thing = Thing::found(String::new(), points);
    let mut blur = Vec::new();
    if let Some((lo, hi)) = room::bounds(points) {
        for j in 0..8u32 {
            for i in 0..8u32 {
                let share = |k: u32| (f64::from(k) + 0.5) / 8.0;
                let at = Vec2::new(
                    lo.x + (hi.x - lo.x) * share(i),
                    lo.y + (hi.y - lo.y) * share(j),
                );
                if thing.outline.contains(at) {
                    blur.extend(room.at(at).blur);
                }
            }
        }
    }
    let laid = lay_out(&room, vec![thing]).pop();
    let rectangle = laid.as_ref().and_then(|l| {
        let any = [Cell::Clear, Cell::Dim, Cell::Blurred];
        l.board.corners(l.board.largest(&any, 0.0, 1.0)?)
    });
    Face {
        sharp: mean(&blur).map(sharpness),
        flat: laid.map(|l| l.plane.flat),
        rectangle,
    }
}

/// How well text reads at each point of a picture `scan` measured, 0 to 1, asked in shares of the
/// picture. `None` for a scan with no picture in it.
#[must_use]
pub fn readability(scan: &ScanData) -> Option<impl Fn(Vec2) -> f64 + '_> {
    if scan.map.proj_w == 0 || scan.map.proj_h == 0 {
        return None;
    }
    let room = Room::new(scan);
    let size = room.size();
    Some(move |at: Vec2| {
        if (0.0..1.0).contains(&at.x) && (0.0..1.0).contains(&at.y) {
            room.at(Vec2::new(at.x * size.x, at.y * size.y)).value
        } else {
            0.0
        }
    })
}

/// How sharp a picture `blur` projector pixels soft is, 1 for as sharp as the scan can tell: a
/// half where 32 px stripes only just hold.
fn sharpness(blur: f64) -> f64 {
    let most = lumap_vision::focus::blurred_px().max(1.0);
    (1.0 - 0.5 * blur / most).clamp(0.0, 1.0)
}

fn mean(values: &[f32]) -> Option<f64> {
    (!values.is_empty())
        .then(|| values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64)
}

/// The things with a plane of their own, each in cells.
fn lay_out<'a>(room: &Room<'_>, things: Vec<Thing<'a>>) -> Vec<Laid<'a>> {
    let standing: Vec<Vec<Mask>> = (0..things.len())
        .map(|i| things::standing_on(&things, i))
        .collect();
    things
        .into_iter()
        .zip(standing)
        .filter_map(|(thing, standing)| {
            let plane = thing.plane(room)?;
            let frame = thing.frame(&plane)?;
            let board = Board::new(room, &thing, &plane, frame, &standing)?;
            Some(Laid {
                thing,
                plane,
                board,
                used: 0,
            })
        })
        .collect()
}

/// The best place left on one thing: the largest on the whole of it, or on its best part.
fn best_on(room: &Room<'_>, l: &Laid<'_>, on: usize, least: f64) -> Option<Found> {
    let floor = BEST_PART * l.board.best_value();
    let mut best: Option<Found> = None;
    for value in [0.0, floor] {
        let Some(rect) = l.board.largest(&[Cell::Clear], value, least) else {
            continue;
        };
        let Some(f) = judge(room, l, on, rect, least) else {
            continue;
        };
        if best.as_ref().is_none_or(|b| f.score > b.score) {
            best = Some(f);
        }
    }
    best
}

/// Scores one rectangle by what was measured inside it. `None` when its picture is so soft that
/// the text it holds would be too small to read.
fn judge(room: &Room<'_>, l: &Laid<'_>, on: usize, rect: Rect, least: f64) -> Option<Found> {
    let corners = l.board.corners(rect)?;
    let (mut reads, mut light, mut cells) = (0.0, 0.0, 0usize);
    let mut blurs = Vec::new();
    for at in l.board.middles(rect) {
        let r = room.at(at);
        reads += r.value;
        light += r.light;
        blurs.extend(r.blur);
        cells += 1;
    }
    let count = cells.max(1) as f64;
    let (reads, light) = (reads / count, light / count);
    let blur = mean(&blurs);
    let high = board::text_height(&corners);
    if high < least.max(room.least_height(blur.unwrap_or(0.0) as f32)) {
        return None;
    }
    let size = (high / (room.size().y * BIG)).clamp(0.0, 1.0);
    let score = reads
        * (0.6 + 0.4 * size)
        * (0.7 + 0.3 * l.plane.flat)
        * blur.map_or(FOCUS_UNKNOWN, |_| 1.0)
        * l.thing.surface.map_or(ONLY_FOUND, |_| 1.0);
    let [top, right, bottom, left] = board::sides(&corners);
    let words = [
        focus_words(blur),
        light_words(light),
        shape_words((top + bottom) / (left + right).max(1e-6)),
    ]
    .join(", ");
    Some(Found {
        on,
        rect,
        corners,
        score,
        words,
    })
}

/// How sharp the picture is, in words.
fn focus_words(blur: Option<f64>) -> &'static str {
    match blur.map(Band::of) {
        Some(Band::Sharp) => "sharp",
        Some(Band::Soft) => "a little soft",
        Some(Band::Blurred) => "blurred",
        None => "focus not measured",
    }
}

/// How much of the projector's light arrives, in words.
fn light_words(light: f64) -> &'static str {
    if light >= 0.75 {
        "bright"
    } else if light >= 0.55 {
        "fairly bright"
    } else {
        "dim"
    }
}

fn shape_words(wide: f64) -> &'static str {
    if wide >= 1.6 {
        "wide"
    } else if wide <= 0.63 {
        "tall"
    } else {
        "square"
    }
}

/// What a place is called: its thing, and which part of it when it is not most of it. Two alike
/// are told apart by a number.
fn name_of(l: &Laid<'_>, rect: Rect, others: &[TextPlace]) -> String {
    let [x0, y0, x1, y1] = l.board.shares(rect);
    // Which third its middle falls in, or none when it is most of the thing that way.
    let part = |from: f64, to: f64, words: [&'static str; 2]| {
        let middle = f64::midpoint(from, to);
        if to - from > MOST_OF_IT || (0.42..=0.58).contains(&middle) {
            ""
        } else if middle < 0.5 {
            words[0]
        } else {
            words[1]
        }
    };
    let across = part(x0, x1, ["left", "right"]);
    let down = part(y0, y1, ["upper", "lower"]);
    let whole = x1 - x0 > MOST_OF_IT && y1 - y0 > MOST_OF_IT;
    let thing = &l.thing.name;
    let name = match (down, across) {
        ("", "") if whole => format!("On the {thing}"),
        ("", "") => format!("On the {thing}, middle"),
        (down, "") => format!("On the {thing}, {down} half"),
        ("", across) => format!("On the {thing}, {across} side"),
        (down, across) => format!("On the {thing}, {down} {across}"),
    };
    let taken = |n: &str| others.iter().any(|o| o.name == n);
    let mut numbered = name.clone();
    let mut n = 2;
    while taken(&numbered) {
        numbered = format!("{name} ({n})");
        n += 1;
    }
    numbered
}

/// Why nowhere holds text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lacks {
    Reading,
    Light,
    Focus,
    Room,
}

impl Lacks {
    /// Why, and what helps.
    fn say(self) -> &'static str {
        match self {
            Self::Reading => {
                "The scan read too little of the room to find a place for this text. Make the \
                 room darker and scan again."
            }
            Self::Light => {
                "Too little of the projector's light lands where this text would fit. Move what \
                 stands in its way or make the room darker, then scan again."
            }
            Self::Focus => {
                "The projector's picture is too soft where this text would fit. Turn its focus \
                 until the wall is sharp, then scan again."
            }
            Self::Room => {
                "No flat, clear part of the room is big enough for text you can read from across \
                 it. Point the projector at a barer stretch of wall, then scan again."
            }
        }
    }
}

/// What keeps text off everything in the room: what a place would be found without.
fn lacks(laid: &[Laid<'_>], least: f64) -> Lacks {
    let fits = |cells: &[Cell]| {
        laid.iter()
            .any(|l| l.board.largest(cells, 0.0, least).is_some())
    };
    if laid.is_empty() {
        Lacks::Reading
    } else if fits(&[Cell::Clear]) {
        // It fits, and only the blur there keeps it from reading.
        Lacks::Focus
    } else if fits(&[Cell::Clear, Cell::Dim]) {
        Lacks::Light
    } else if fits(&[Cell::Clear, Cell::Blurred, Cell::Dim]) {
        Lacks::Focus
    } else {
        Lacks::Room
    }
}

#[cfg(test)]
mod tests;
