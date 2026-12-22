//! What each surface is good for: one card of what is known about it, and the part it plays.
//!
//! [`surface_cards`] fills the cards from the show file alone (names, size, shape, place). Who has a
//! scan adds what it measured. [`cast_surfaces`] reads nothing but the cards, so everybody who
//! asks (the show maker, the surface's inspector, an ambient designer) gets the same answer.

use super::is_made;
use crate::geom::Vec2;
use crate::project::Project;
use std::collections::BTreeMap;

/// A surface over this share of the picture is a big one, unless another is like it.
const BIG: f64 = 0.2;
/// A surface called a wall is the wall from this share of the picture on.
const WALL_LEAST: f64 = 0.1;
/// This many times as long as it is thick, a surface is a line of light.
const THIN: f64 = 5.0;
/// The same for one a person calls a shelf or a ledge.
const THIN_LEDGE: f64 = 2.5;
/// Two surfaces whose areas and shapes differ by less than this factor are alike.
const ALIKE: f64 = 1.5;
/// The least height for words read across a room, as a share of the picture's height...
const WORDS_HIGH: f64 = 0.12;
/// ...and how many times as wide as high.
const WORDS_WIDE: f64 = 1.2;
/// With this share of it under clutter a surface is best kept dark.
const CLUTTERED: f64 = 0.5;

/// With more surfaces kept dark than this a refusal names these and counts the rest.
const NAMED: usize = 4;

/// Things light looks messy on. Like every list here but [`NEVER_LIT`], it goes by what the name
/// says the thing *is*, its last word: a "light switch" is a switch, a "cable car" no cable.
const DARK_WORDS: [&str; 10] = [
    "clutter", "cable", "cables", "wires", "switch", "switches", "socket", "sockets", "plug",
    "plugs",
];
/// Kept dark when one of these is anywhere in the name, because here a wrong guess hurts more
/// than a dark surface: a mirror throws the beam back into people's eyes, a baby in a cot
/// cannot turn away from it, and the way out has to stay easy to see.
const NEVER_LIT: [&str; 8] = [
    "mirror", "mirrors", "cot", "cots", "crib", "cribs", "exit", "exits",
];
/// Things on a wall that nobody comes to look at: lit like any other, never the Star.
const FITTINGS: [&str; 6] = [
    "clock",
    "clocks",
    "radiator",
    "radiators",
    "thermostat",
    "vent",
];
const DOOR_WORDS: [&str; 3] = ["door", "doors", "doorway"];
const WALL_WORDS: [&str; 3] = ["wall", "ceiling", "backdrop"];
const LEDGE_WORDS: [&str; 6] = ["ledge", "shelf", "edge", "beam", "mantelpiece", "skirting"];
/// From one of these on, a name says where the surface is, not what: "socket by the door".
const PLACE_WORDS: [&str; 11] = [
    "by", "near", "next", "beside", "above", "over", "under", "below", "behind", "opposite", "of",
];
/// What it is stands before one of these: "cables on the wall" are cables, not a wall.
const SPOT_WORDS: [&str; 4] = ["on", "in", "at", "to"];
/// After the thing's name these only tell it from another: "door left" is a door.
const SIDE_WORDS: [&str; 9] = [
    "left", "right", "middle", "centre", "center", "big", "small", "new", "copy",
];
/// Words that name no one thing: a surface called only these is like any other.
const PLAIN_WORDS: [&str; 44] = [
    "surface",
    "wall",
    "ceiling",
    "floor",
    "backdrop",
    "panel",
    "box",
    "frame",
    "screen",
    "board",
    "whiteboard",
    "quad",
    "mesh",
    "shape",
    "area",
    "face",
    "side",
    "part",
    "object",
    "thing",
    "item",
    "copy",
    "text",
    "ledge",
    "shelf",
    "edge",
    "beam",
    "left",
    "right",
    "top",
    "bottom",
    "upper",
    "lower",
    "middle",
    "centre",
    "center",
    "big",
    "small",
    "long",
    "new",
    "the",
    "a",
    "my",
    "our",
];

/// The part a surface plays in a show and in a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SurfacePart {
    /// The big plain place that carries the quiet parts.
    Stage,
    /// The one thing to look at. At most one in a room.
    Star,
    /// One of two or more that are alike.
    Chorus,
    /// Long and thin: a ledge, a long edge.
    Line,
    /// A small thing.
    Spark,
    /// Wide, high and sharp enough for words.
    ReadingPlace,
    /// Clutter, a switch, a mirror, or hidden: no light goes there.
    KeepDark,
}

impl SurfacePart {
    /// Every part.
    pub const ALL: [Self; 7] = [
        Self::Stage,
        Self::Star,
        Self::Chorus,
        Self::Line,
        Self::Spark,
        Self::ReadingPlace,
        Self::KeepDark,
    ];

    /// Stable lowercase name for JSON.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Star => "star",
            Self::Chorus => "chorus",
            Self::Line => "line",
            Self::Spark => "spark",
            Self::ReadingPlace => "reading_place",
            Self::KeepDark => "keep_dark",
        }
    }

    /// What a person reads.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stage => "Stage",
            Self::Star => "Star",
            Self::Chorus => "Chorus",
            Self::Line => "Line",
            Self::Spark => "Spark",
            Self::ReadingPlace => "Reading place",
            Self::KeepDark => "Keep dark",
        }
    }

    /// What the part means, in a sentence or two.
    #[must_use]
    pub const fn say(self) -> &'static str {
        match self {
            Self::Stage => "A big place. It carries the quiet parts of a show.",
            Self::Star => "The thing to look at. A made show saves it for the first big part.",
            Self::Chorus => "One of two or more that are alike.",
            Self::Line => "Long and thin, like a shelf or an edge.",
            Self::Spark => "A small thing: a little light is enough.",
            Self::ReadingPlace => "Wide and high enough for words.",
            Self::KeepDark => "Hidden, or something best left unlit. A made show skips it.",
        }
    }
}

/// What is known about one surface. What only a scan can tell is `None` (or nothing) without one.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceCard {
    /// The surface's id.
    pub id: String,
    /// Its projector.
    pub output: String,
    /// What the people in the room call it.
    pub nicknames: Vec<String>,
    /// Not shown.
    pub hidden: bool,
    /// Made to light one edge of the room.
    pub on_edge: bool,
    /// Its middle, in shares of the projector's picture: `middle.x` orders surfaces left to right.
    pub middle: Vec2,
    /// How wide it is, as a share of the picture's *height*, so that width and height compare.
    pub width: f64,
    /// How high it is, as a share of the picture's height.
    pub height: f64,
    /// The share of the picture it covers.
    pub share: f64,
    /// The share of it that lies on one plane, 0 to 1 (from a scan).
    pub flat: Option<f64>,
    /// How sharp the picture is on it, 0 to 1 (from a scan).
    pub sharp: Option<f64>,
    /// How much of the projector's light it gives back, 0 to 1 (from a scan).
    pub gives_back: Option<f64>,
    /// Whether a line of text fits on it and can be read (from a scan).
    pub reads: Option<bool>,
    /// How many level edges something can rest on lie on it (from a scan).
    pub ledges: usize,
    /// The share of it that is clutter, 0 to 1 (from a scan).
    pub clutter: f64,
}

impl SurfaceCard {
    /// Its id and nicknames in lowercase words, each up to where it starts to say the place.
    fn names(&self) -> Vec<Vec<String>> {
        std::iter::once(&self.id)
            .chain(&self.nicknames)
            .map(|name| {
                words(name)
                    .into_iter()
                    .take_while(|word| !PLACE_WORDS.contains(&word.as_str()))
                    .collect()
            })
            .collect()
    }

    /// Whether one of its names is a name for one of these things.
    fn called(&self, any: &[&str]) -> bool {
        self.names()
            .iter()
            .any(|name| thing(name).is_some_and(|word| any.contains(&word)))
    }

    fn is_door(&self) -> bool {
        self.called(&DOOR_WORDS)
    }

    /// Whether it has a name that is not one any surface could have. One with a listed thing in
    /// it ("door handle", "clock tower poster") leaves doubt, and gives no surface the Star.
    fn is_named(&self) -> bool {
        self.names().iter().any(|name| {
            ![&DARK_WORDS[..], &FITTINGS, &DOOR_WORDS]
                .iter()
                .any(|things| has(name, things))
                && name
                    .iter()
                    .any(|word| !PLAIN_WORDS.contains(&word.as_str()))
        })
    }

    fn is_dark(&self) -> bool {
        self.hidden
            || self.clutter >= CLUTTERED
            || self.called(&DARK_WORDS)
            || self.names().iter().any(|name| has(name, &NEVER_LIT))
    }

    fn is_line(&self) -> bool {
        let (long, thick) = (self.width.max(self.height), self.width.min(self.height));
        let thin =
            long >= THIN * thick || (long >= THIN_LEDGE * thick && self.called(&LEDGE_WORDS));
        self.on_edge || (thin && !self.is_door())
    }

    fn holds_words(&self) -> bool {
        self.height >= WORDS_HIGH
            && self.width >= WORDS_WIDE * self.height
            && self.reads.unwrap_or(true)
    }

    fn is_like(&self, other: &Self) -> bool {
        let near = |a: f64, b: f64| a.max(b) <= ALIKE * a.min(b);
        self.id != other.id
            && near(self.share, other.share)
            && near(self.width * other.height, other.width * self.height)
    }
}

/// The lowercase words of a name, without the numbers that tell copies apart.
fn words(name: &str) -> Vec<String> {
    name.split(|c: char| !c.is_alphanumeric())
        .map(|word| word.trim_end_matches(|c: char| c.is_ascii_digit()))
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The word of a name that says what the thing is: the last before any of [`SPOT_WORDS`], but
/// for [`SIDE_WORDS`].
fn thing(name: &[String]) -> Option<&str> {
    name.split(|word| SPOT_WORDS.contains(&word.as_str()))
        .next()
        .unwrap_or_default()
        .iter()
        .map(String::as_str)
        .rfind(|word| !SIDE_WORDS.contains(word))
}

fn has(name: &[String], any: &[&str]) -> bool {
    name.iter().any(|word| any.contains(&word.as_str()))
}

/// A card for each surface of yours (none for what a made show added), in the project's order,
/// with what the show file tells.
#[must_use]
pub fn surface_cards(project: &Project) -> Vec<SurfaceCard> {
    project
        .surfaces
        .iter()
        .filter(|s| !is_made(&s.id))
        .map(|s| {
            let wide = project.output(&s.output).map_or(16.0 / 9.0, |o| {
                f64::from(o.width) / f64::from(o.height.max(1))
            });
            let [a, b, c, d] = s.warp.outer_corners();
            let long = |p: Vec2, q: Vec2| Vec2::new((q.x - p.x) * wide, q.y - p.y).length();
            SurfaceCard {
                id: s.id.clone(),
                output: s.output.clone(),
                nicknames: s.nicknames.clone(),
                hidden: !s.visible,
                on_edge: s.room_edge.is_some(),
                middle: (a + b + c + d).scale(0.25),
                width: f64::midpoint(long(a, b), long(d, c)),
                height: f64::midpoint(long(a, d), long(b, c)),
                share: ((c - a).cross(d - b) / 2.0).abs(),
                flat: None,
                sharp: None,
                gives_back: None,
                reads: None,
                ledges: 0,
                clutter: 0.0,
            }
        })
        .collect()
}

/// Why no show can be made in a project none of whose surfaces may be lit, in a sentence for the
/// person who asked: there are none, or lumap keeps those there are dark.
pub(super) fn nothing_to_light(project: &Project) -> String {
    let cards = surface_cards(project);
    if cards.is_empty() || !cards.iter().all(SurfaceCard::is_dark) {
        return "There is nothing to put a show on yet. Add a surface in Design first: after a \
                scan, Straight screen makes one in a click."
            .into();
    }
    let names: Vec<&str> = cards.iter().take(NAMED).map(|c| c.id.as_str()).collect();
    let more = match cards.len() - names.len() {
        0 => String::new(),
        more => format!(" and {more} more"),
    };
    format!(
        "There is nothing to put a show on: lumap keeps every surface here dark, as it is hidden \
         or its name says so ({}{more}), so show one, rename one or add another in Design.",
        names.join(", ")
    )
}

/// Casts every card, by surface id. The order of the cards does not matter.
///
/// What must stay dark goes first, and the only surface left is the Stage. Then the Lines; the
/// Star, when there is a door; on each projector the Stage (its only surface, its wall, or a
/// big one with none like it); the Chorus; and with no door the biggest thing with a name of
/// its own is the Star. The rest are Reading places where words fit, more Stage when big, and
/// Sparks.
#[must_use]
pub fn cast_surfaces(cards: &[SurfaceCard]) -> BTreeMap<String, SurfacePart> {
    let mut parts = BTreeMap::new();
    let mut left: Vec<&SurfaceCard> = cards.iter().collect();
    // Biggest first, so the first of a kind is the biggest.
    left.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| a.id.cmp(&b.id)));

    let dark = those(&left, SurfaceCard::is_dark);
    give(&mut parts, &mut left, dark, SurfacePart::KeepDark);
    if let [only] = left.as_slice() {
        parts.insert(only.id.clone(), SurfacePart::Stage);
        return parts;
    }
    let lit = left.clone();

    let lines = those(&left, SurfaceCard::is_line);
    give(&mut parts, &mut left, lines, SurfacePart::Line);

    let mut star = those(&left, SurfaceCard::is_door);
    star.truncate(1);
    let has_door = !star.is_empty();
    give(&mut parts, &mut left, star, SurfacePart::Star);

    let stages = stages(&lit, &left);
    give(&mut parts, &mut left, stages, SurfacePart::Stage);

    let alike = those(&left, |c| left.iter().any(|o| c.is_like(o)));
    give(&mut parts, &mut left, alike, SurfacePart::Chorus);

    if !has_door {
        let mut star = those(&left, SurfaceCard::is_named);
        star.truncate(1);
        give(&mut parts, &mut left, star, SurfacePart::Star);
    }

    let reading = those(&left, SurfaceCard::holds_words);
    give(&mut parts, &mut left, reading, SurfacePart::ReadingPlace);
    let big = those(&left, |c| c.share >= BIG);
    give(&mut parts, &mut left, big, SurfacePart::Stage);
    let rest = those(&left, |_| true);
    give(&mut parts, &mut left, rest, SurfacePart::Spark);
    parts
}

/// The Stage of each projector that has one among `left` (biggest first): its only surface of
/// all that are `lit`, its wall, or a big one with none like it.
fn stages(lit: &[&SurfaceCard], left: &[&SurfaceCard]) -> Vec<String> {
    let mut staged: Vec<&str> = Vec::new();
    let mut ids = Vec::new();
    for card in left {
        let beside = |o: &SurfaceCard| o.output == card.output && o.id != card.id;
        let stands_out = !lit.iter().any(|o| beside(o))
            || (card.share >= WALL_LEAST && card.called(&WALL_WORDS))
            || (card.share >= BIG && !left.iter().any(|o| beside(o) && card.is_like(o)));
        if stands_out && !staged.contains(&card.output.as_str()) {
            staged.push(&card.output);
            ids.push(card.id.clone());
        }
    }
    ids
}

/// Gives the surfaces `ids` their part and takes them out of those `left`.
fn give(
    parts: &mut BTreeMap<String, SurfacePart>,
    left: &mut Vec<&SurfaceCard>,
    ids: Vec<String>,
    part: SurfacePart,
) {
    left.retain(|c| !ids.contains(&c.id));
    parts.extend(ids.into_iter().map(|id| (id, part)));
}

/// The ids of the cards that are `so`, in their order.
fn those(cards: &[&SurfaceCard], so: impl Fn(&SurfaceCard) -> bool) -> Vec<String> {
    cards
        .iter()
        .filter(|c| so(c))
        .map(|c| c.id.clone())
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "cast_tests.rs"]
mod tests;
