//! Finding a look by what it is for: an evening, a season, a mood. Each word below calls up
//! only what really suits it, by name; a word that suits nothing is not here, and a search for
//! it finds nothing and says so.

use super::{Look, LOOKS};

/// What suits an occasion or a mood.
struct Occasion {
    /// The words that call it up, in lower case.
    words: &'static [&'static str],
    /// The looks that suit it, best first, by name.
    looks: &'static [&'static str],
    /// The room effects that suit it, by name.
    effects: &'static [&'static str],
}

#[rustfmt::skip]
const OCCASIONS: &[Occasion] = &[
    Occasion {
        words: &["halloween", "spooky", "haunted", "scary", "creepy", "ghost", "horror"],
        looks: &["Somebody's in there", "Nocturnal alley", "Escher stairwell", "Candlelight"],
        effects: &["Shadow monsters", "Shadow portals"],
    },
    Occasion {
        words: &["christmas", "xmas", "festive", "advent"],
        looks: &["Lantern attic village", "Frost crystal", "Hearth embers", "Candlelight"],
        effects: &["Snow that settles"],
    },
    Occasion {
        words: &["snow", "snowy", "snowflake"],
        looks: &["Frost crystal"],
        effects: &["Snow that settles"],
    },
    Occasion {
        words: &["winter", "ice", "icy", "frozen", "cold"],
        looks: &["Frost crystal", "Northern lights"],
        effects: &["Snow that settles"],
    },
    Occasion {
        words: &["birthday", "celebration"],
        looks: &["Disco floor", "Kaleido", "Sky lanterns", "Laser lissajous", "Neon outline"],
        effects: &["Bouncing light"],
    },
    Occasion {
        words: &["party", "club", "rave", "dance", "dancing", "dj"],
        looks: &["Disco floor", "Laser lissajous", "Kaleido", "Neon outline", "Somebody's in there", "Plasma"],
        effects: &["Tesla arcs", "Bouncing light"],
    },
    Occasion {
        words: &["concert", "gig", "band", "stage"],
        looks: &["Laser lissajous", "Scanner", "Neon outline", "Disco floor", "Plasma"],
        effects: &["Tesla arcs"],
    },
    Occasion {
        words: &["wedding", "engagement", "proposal", "marriage"],
        looks: &["Anniversary", "Cherry blossoms", "Candlelight", "Sky lanterns", "Cathedral stained glass"],
        effects: &["Kintsugi"],
    },
    Occasion {
        words: &["valentine", "love", "romantic", "romance", "date"],
        looks: &["Anniversary", "Candlelight", "Sky lanterns"],
        effects: &[],
    },
    Occasion {
        words: &["calm", "relax", "relaxing", "peaceful", "quiet", "soothing", "zen", "yoga", "meditation", "spa"],
        looks: &["Northern lights", "Water caustics", "Rain on glass", "Window light", "Ink flow", "Topo contours", "Kyoto rain window", "Starfield"],
        effects: &["Perching fireflies", "Room wave tank"],
    },
    Occasion {
        words: &["sleep", "sleepy", "bedtime", "bedroom", "nursery"],
        looks: &["Starfield", "Northern lights", "Ink flow", "Floating Saturn", "Hearth embers"],
        effects: &["Perching fireflies"],
    },
    Occasion {
        words: &["kids", "kid", "children", "child", "playroom"],
        looks: &["Tetris", "Paper-cut forest", "Lantern attic village", "Floating Saturn", "Kaleido", "Stepping feet"],
        effects: &["Marble run", "Bouncing light", "Letters"],
    },
    Occasion {
        words: &["spring"],
        looks: &["Cherry blossoms"],
        effects: &["Bioluminescent overgrowth"],
    },
    Occasion {
        words: &["summer", "sunny", "morning"],
        looks: &["Window light", "Sun shafts"],
        effects: &[],
    },
    Occasion {
        words: &["autumn", "fall"],
        looks: &["Sky lanterns", "Hearth embers", "Campfire"],
        effects: &[],
    },
    Occasion {
        words: &["cosy", "cozy", "fireplace", "hygge"],
        looks: &["Hearth embers", "Candlelight", "Campfire", "Lantern attic village", "Clockmaker workshop"],
        effects: &[],
    },
    Occasion {
        words: &["dinner", "restaurant"],
        looks: &["Candlelight", "Hearth embers", "Sky lanterns"],
        effects: &[],
    },
    Occasion {
        words: &["space", "galaxy", "planet", "astronomy"],
        looks: &["Orbital airlock", "Floating Saturn", "Solar nebula", "Starfield", "Kintsugi moon"],
        effects: &[],
    },
    Occasion {
        words: &["ocean", "sea", "underwater", "aquarium"],
        looks: &["Abyssal hallway", "Bioluminescent jelly", "Water caustics", "Ukiyo-e torii storm"],
        effects: &["Room wave tank"],
    },
    Occasion {
        words: &["retro", "arcade", "gaming", "gamer"],
        looks: &["Tetris", "CRT phosphor", "Neon outline", "Wire cube", "Radar"],
        effects: &[],
    },
    Occasion {
        words: &["japan", "japanese"],
        looks: &["Kyoto rain window", "Ukiyo-e torii storm", "Cherry blossoms", "Kintsugi moon"],
        effects: &["Kintsugi"],
    },
];

/// Words to offer someone whose search found nothing. Each finds several looks.
pub const TRY: [&str; 6] = ["party", "calm", "christmas", "halloween", "kids", "sleep"];

/// A day people decorate for: the word a search finds it by, what it is called, and the first
/// and last day (month, day) of the weeks in which it is on people's minds.
type Decorated = (&'static str, &'static str, (u32, u32), (u32, u32));

const DECORATED: [Decorated; 3] = [
    ("valentine", "Valentine's Day", (2, 1), (2, 14)),
    ("halloween", "Halloween", (10, 10), (10, 31)),
    ("christmas", "Christmas", (12, 1), (12, 26)),
];

/// The day people decorate for that is near on this day of the year: the word to search for, and
/// what it is called.
#[must_use]
pub fn near(month: u32, day: u32) -> Option<(&'static str, &'static str)> {
    DECORATED
        .iter()
        .find(|(_, _, from, to)| (*from..=*to).contains(&(month, day)))
        .map(|(word, name, _, _)| (*word, *name))
}

/// Words that say nothing about what is wanted.
const PLAIN: &[&str] = &[
    "a",
    "an",
    "and",
    "at",
    "for",
    "in",
    "it",
    "look",
    "looks",
    "me",
    "my",
    "of",
    "on",
    "or",
    "our",
    "some",
    "something",
    "the",
    "to",
    "with",
];

/// Words that go with an occasion and add nothing to it ("date night", "party time").
const WITH_IT: &[&str] = &[
    "atmosphere",
    "day",
    "evening",
    "mood",
    "night",
    "room",
    "season",
    "themed",
    "time",
    "vibe",
    "wall",
];

/// The words of `text`, in lower case and without the ones that say nothing.
fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 1 && !PLAIN.contains(w))
        .map(str::to_string)
        .collect()
}

/// The occasions `word` calls up: the ones it names, or while it is still being typed (three
/// letters or more) the ones it begins.
fn called(word: &str) -> Vec<&'static Occasion> {
    let named = |o: &&Occasion| {
        let one = word.strip_suffix('s').unwrap_or(word);
        o.words.iter().any(|w| *w == word || *w == one)
    };
    let whole: Vec<_> = OCCASIONS.iter().filter(named).collect();
    if whole.is_empty() && word.chars().count() >= 3 {
        return OCCASIONS
            .iter()
            .filter(|o| o.words.iter().any(|w| w.starts_with(word)))
            .collect();
    }
    whole
}

/// Whether `word` names an occasion outright.
fn is_occasion(word: &str) -> bool {
    called(word)
        .iter()
        .any(|o| o.words.iter().any(|w| word.starts_with(w)))
}

/// Whether what is called `name`, in the group `group` and described by `blurb`, is what
/// `query` asks for. An empty query asks for everything.
///
/// The query as it is typed is looked for in the name and the group, and then word by word.
/// A word that names an occasion finds what suits it and not every description the letters
/// happen to be in ("fall" is autumn, not blocks falling). Every other word has to be in the
/// name, the group or the description.
fn finds(query: &str, name: &str, group: &str, blurb: &str, suits: Suits) -> bool {
    let query = query.trim().to_lowercase();
    let title = format!("{} {}", name.to_lowercase(), group.to_lowercase());
    if query.is_empty() || title.contains(&query) {
        return true;
    }
    let blurb = blurb.to_lowercase();
    let asked = words(&query);
    if asked.is_empty() {
        return blurb.contains(&query);
    }
    let suited = |word: &str| called(word).iter().any(|o| suits(o).contains(&name));
    let (occasions, rest): (Vec<&String>, Vec<&String>) =
        asked.iter().partition(|w| is_occasion(w));
    let for_it = occasions.is_empty()
        || occasions
            .iter()
            .any(|w| suited(w) || title.contains(w.as_str()));
    let has = |word: &str| {
        let one = word.strip_suffix('s').filter(|w| w.len() > 2);
        title.contains(word)
            || blurb.contains(word)
            || one.is_some_and(|w| title.contains(w) || blurb.contains(w))
    };
    for_it
        && rest.iter().all(|w| {
            has(w) || suited(w) || (!occasions.is_empty() && WITH_IT.contains(&w.as_str()))
        })
}

/// Which names of an occasion are looked at.
type Suits = fn(&Occasion) -> &'static [&'static str];

/// Whether `look` is what `query` asks for: by its name, its group, its description, or an
/// occasion or a mood it suits. An empty query asks for every look.
#[must_use]
pub fn matches(query: &str, look: &Look) -> bool {
    finds(query, look.name, look.category().label(), look.blurb, |o| {
        o.looks
    })
}

/// Whether the room effect called `name`, described by `blurb`, is what `query` asks for, the
/// way [`matches()`] says it of a look.
#[must_use]
pub fn effect_matches(query: &str, name: &str, blurb: &str) -> bool {
    finds(query, name, "room effects", blurb, |o| o.effects)
}

/// The looks that suit the occasions and moods named in `text`, best first; none when it names
/// none.
#[must_use]
pub fn suited(text: &str) -> Vec<&'static Look> {
    let mut found: Vec<&'static Look> = Vec::new();
    for word in words(text).iter().filter(|w| is_occasion(w)) {
        for name in called(word).iter().flat_map(|o| o.looks) {
            if let Some(look) = LOOKS.iter().find(|l| l.name == *name) {
                if !found.iter().any(|f| f.name == look.name) {
                    found.push(look);
                }
            }
        }
    }
    found
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "occasions_tests.rs"]
mod tests;
