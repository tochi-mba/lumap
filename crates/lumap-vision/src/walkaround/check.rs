//! Whether the camera stands well for a photo, measured with the projector's own light.
//!
//! The projector shows black, then white, and where earlier looks left a part of the picture
//! unread, that part by itself. What the camera sees of it says whether the light is in view,
//! cut off or burnt ([`crate::framing`] has the words), whether its edge is sharp, whether the
//! camera was held still, and whether this place shows anything the earlier looks lack. A place
//! is only called good when all of it was measured from there.

use super::{detect_spot_change, SpotChange};
use crate::framing::{self, Framing, Problem};
use crate::Gray;

/// An edge spread over more camera pixels than this is not sharp. In focus the sharpest edges
/// of the light take 2 to 3 pixels, on a phone's compressed picture too.
const SOFT: f64 = 5.0;
/// The fewest edges that say anything about sharpness.
const EDGES: usize = 12;
/// How far the light's level has to step at an edge for it to count, 0 to 255.
const STEP: u8 = 30;
/// A camera that moved this many pixels during the test was not held still.
const HELD: f64 = 2.0;
/// The share of the picture the missing part has to light for the camera to see it.
const SHOWS: f64 = 0.002;

/// The camera's photos of one test.
#[derive(Debug, Clone, Copy)]
pub struct SpotPhotos<'a> {
    /// With the projector white.
    pub white: &'a Gray,
    /// With the projector black.
    pub black: &'a Gray,
    /// White once more, a moment after `white`.
    pub later: Option<&'a Gray>,
    /// With only the part of the picture lit that no look has read.
    pub missing: Option<&'a Gray>,
}

/// What is known from the looks before this one.
#[derive(Debug, Clone, Default)]
pub struct Earlier<'a> {
    /// Their photos with the projector white.
    pub photos: Vec<&'a Gray>,
    /// What the part no look has read is called, when there is one.
    pub missing: Option<String>,
    /// Whether they mapped the wall at all.
    pub mapped: bool,
}

/// How good the place is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Everything was measured and is right.
    Good,
    /// A photo from here is of use, and it could be better.
    Usable,
    /// Nothing is wrong with the view, and it shows nothing new.
    NothingNew,
    /// A photo from here would not be worth taking.
    NotYet,
}

/// What a test of the place the camera stands in found.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotCheck {
    /// How good the place is.
    pub verdict: Verdict,
    /// What was found, and what to do about it, a sentence or two each.
    pub lines: Vec<String>,
}

impl SpotCheck {
    /// The answer in a few words.
    pub const fn head(&self) -> &'static str {
        match self.verdict {
            Verdict::Good => "Good spot - take the photo",
            Verdict::Usable => "This spot works, and it could be better",
            Verdict::NothingNew => "Nothing new from here",
            Verdict::NotYet => "Not here yet",
        }
    }

    fn not_yet(line: impl Into<String>) -> Self {
        Self {
            verdict: Verdict::NotYet,
            lines: vec![line.into()],
        }
    }
}

/// Judges the place the camera stands in from `photos`, next to the `earlier` looks.
pub fn check_spot(photos: &SpotPhotos<'_>, earlier: &Earlier<'_>) -> SpotCheck {
    let (white, black) = (photos.white, photos.black);
    if white.width == 0 || white.height == 0 {
        return SpotCheck::not_yet("The camera gives no picture. Wake it, then test again.");
    }
    let framing = framing::check(white, black);
    if !framing.good() {
        return in_the_way(&framing, white, black);
    }
    if let Some(line) = blurred(white, black) {
        return SpotCheck::not_yet(line);
    }
    let moved = (photos.later)
        .and_then(|later| crate::shift::estimate(white, later, 40))
        .is_some_and(|s| s.sure() && s.distance() >= HELD);
    if moved {
        return SpotCheck::not_yet(
            "The camera moved during the test. Put it down or lean it on something, then test \
             again.",
        );
    }
    if let Some(line) = same_place(white, &earlier.photos) {
        return SpotCheck {
            verdict: Verdict::NothingNew,
            lines: vec![line],
        };
    }
    let mut lines = vec![format!(
        "The camera sees all of the projector's light, sharp and held still. It fills {} of the \
         picture.",
        about(framing.coverage)
    )];
    let mut verdict = Verdict::Good;
    match (&earlier.missing, photos.missing) {
        (Some(part), Some(lit)) if shows(white, black, lit) => {
            lines.push(format!("It also sees {part}, which no look has read yet."));
        }
        (Some(part), Some(_)) => {
            return SpotCheck {
                verdict: Verdict::NothingNew,
                lines: vec![format!(
                    "From here the camera still does not see {part}, and that is what the \
                     earlier looks lack."
                )],
            };
        }
        (None, _) if earlier.mapped => {
            verdict = Verdict::Usable;
            lines.push(
                "The earlier looks already read every part of the picture. A photo from here \
                 only shows how far things stand off the wall."
                    .into(),
            );
        }
        _ => {}
    }
    let better: Vec<String> = framing.problems.iter().map(Problem::advice).collect();
    if !better.is_empty() {
        verdict = Verdict::Usable;
        lines.extend(better);
    }
    SpotCheck { verdict, lines }
}

/// What spoils the view, and for a camera that does not see the light, which way to turn.
fn in_the_way(framing: &Framing, white: &Gray, black: &Gray) -> SpotCheck {
    let mut lines: Vec<String> = framing.problems.iter().map(Problem::advice).collect();
    if framing.problems.contains(&Problem::Blind) {
        if let Some(way) = towards_the_light(white, black) {
            lines.push(format!(
                "Turn it {way}: that side of its picture gets a little brighter when the \
                 projector lights up."
            ));
        }
    }
    SpotCheck {
        verdict: Verdict::NotYet,
        lines,
    }
}

/// Which way the light is when it is out of the picture: the side of the picture that gains
/// clearly more of its glow than the other.
fn towards_the_light(white: &Gray, black: &Gray) -> Option<&'static str> {
    if (white.width, white.height) != (black.width, black.height) {
        return None;
    }
    let (w, h) = (white.width, white.height);
    let gain = |x0: u32, y0: u32, x1: u32, y1: u32| {
        let mut sum = 0i64;
        for y in y0..y1 {
            for x in x0..x1 {
                sum += i64::from(white.get(x, y)) - i64::from(black.get(x, y));
            }
        }
        sum as f64 / f64::from(((x1 - x0) * (y1 - y0)).max(1))
    };
    let (left, right) = (gain(0, 0, w / 3, h), gain(w - w / 3, 0, w, h));
    let (top, bottom) = (gain(0, 0, w, h / 3), gain(0, h - h / 3, w, h));
    [
        (left, right, "to the left"),
        (right, left, "to the right"),
        (top, bottom, "up"),
        (bottom, top, "down"),
    ]
    .into_iter()
    .filter(|(here, there, _)| *here - *there >= 1.0 && *here >= *there * 1.4)
    .max_by(|a, b| (a.0 - a.1).total_cmp(&(b.0 - b.1)))
    .map(|(_, _, way)| way)
}

/// Says when the light in the picture has no sharp edge: a camera out of focus, or a glow on a
/// ceiling or a wall that is not the projector's picture at all.
fn blurred(white: &Gray, black: &Gray) -> Option<&'static str> {
    let light = Gray::from_fn(white.width, white.height, |x, y| {
        white.get(x, y).saturating_sub(black.get(x, y))
    });
    if edge_width(&light).is_some_and(|width| width <= SOFT) {
        return None;
    }
    let sharp = |photo: &Gray| edge_width(photo).is_some_and(|width| width <= SOFT);
    Some(if sharp(white) || sharp(black) {
        "The camera sees a glow and not the picture: its light has no edge there. Point the \
         camera at the wall where the projector shines."
    } else {
        "The camera is out of focus: nothing in its picture has a sharp edge. Tap the wall on \
         the phone's screen, or wait for it to focus, then test again."
    })
}

/// How many pixels the sharpest edges of `photo` are spread over: the tenth sharpest of a
/// hundred. `None` when it has too few edges to say.
fn edge_width(photo: &Gray) -> Option<f64> {
    let (w, h) = (photo.width as usize, photo.height as usize);
    let mut widths = Vec::new();
    let mut line = Vec::new();
    for y in (0..h).step_by(h.div_ceil(90).max(1)) {
        line.clear();
        line.extend_from_slice(&photo.data[y * w..(y + 1) * w]);
        edges_along(&line, &mut widths);
    }
    for x in (0..w).step_by(w.div_ceil(160).max(1)) {
        line.clear();
        line.extend(photo.data.iter().skip(x).step_by(w).copied());
        edges_along(&line, &mut widths);
    }
    if widths.len() < EDGES {
        return None;
    }
    widths.sort_by(f64::total_cmp);
    Some(widths[widths.len() / 10])
}

/// The width of every edge along `line`: how far its level steps over how steeply.
fn edges_along(line: &[u8], widths: &mut Vec<f64>) {
    let reach = (line.len() / 50).max(12);
    let slope = |x: usize| {
        let inside = x > 0 && x + 1 < line.len();
        if inside {
            line[x + 1].abs_diff(line[x - 1])
        } else {
            0
        }
    };
    for x in 1..line.len().saturating_sub(1) {
        let steep = slope(x);
        if steep < 8 || steep < slope(x - 1) || steep < slope(x + 1) {
            continue;
        }
        let near = &line[x.saturating_sub(reach)..(x + reach + 1).min(line.len())];
        let (low, high) = near
            .iter()
            .fold((u8::MAX, 0), |(lo, hi), &v| (v.min(lo), v.max(hi)));
        if high - low >= STEP {
            widths.push(f64::from(high - low) * 2.0 / f64::from(steep));
        }
    }
}

/// Says when the camera stands where an earlier look was taken.
fn same_place(white: &Gray, earlier: &[&Gray]) -> Option<String> {
    let mut nudged = false;
    for photo in earlier.iter().filter(|p| p.width > 0 && p.height > 0) {
        match detect_spot_change(photo, white) {
            SpotChange::SameSpot => {
                return Some(
                    "The camera stands where it has already taken a look. Carry it to the next \
                     spot first."
                        .into(),
                );
            }
            SpotChange::Bumped(_) => nudged = true,
            SpotChange::NewSpot(_) => {}
        }
    }
    nudged.then(|| {
        "The camera has hardly moved since an earlier look. Go a few steps further.".to_string()
    })
}

/// Whether the camera sees the part of the picture lit by itself in `lit`: it brightens some
/// place there as much as the whole picture does, which a glow from elsewhere never does.
fn shows(white: &Gray, black: &Gray, lit: &Gray) -> bool {
    if (white.width, white.height) != (lit.width, lit.height) || white.data.is_empty() {
        return false;
    }
    let direct = (white.data.iter().zip(&black.data).zip(&lit.data))
        .filter(|((w, b), part)| {
            let (all, own) = (w.saturating_sub(**b), part.saturating_sub(**b));
            all >= 12 && u16::from(own) * 2 >= u16::from(all)
        })
        .count();
    direct as f64 >= white.data.len() as f64 * SHOWS
}

/// A share of the picture in words.
fn about(share: f64) -> &'static str {
    if share >= 0.6 {
        "most"
    } else if share >= 0.42 {
        "about half"
    } else if share >= 0.28 {
        "about a third"
    } else if share >= 0.2 {
        "about a quarter"
    } else {
        "a small part"
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A lived-in room, 320 by 180: blocks of furniture and some grain, slid `by` pixels.
    fn room(by: i64) -> Gray {
        Gray::from_fn(320, 180, |x, y| {
            let (x, y) = (i64::from(x) - by, i64::from(y));
            let block = (x.div_euclid(37) * 7 + y.div_euclid(29) * 13).rem_euclid(5) as u64 * 14;
            let mut s = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            s ^= s >> 13;
            (20 + block + s % 9) as u8
        })
    }

    /// `room` with `rect` lit by `gain`.
    fn lit(room: &Gray, rect: [u32; 4], gain: u8) -> Gray {
        Gray::from_fn(room.width, room.height, |x, y| {
            let inside = x >= rect[0] && x < rect[2] && y >= rect[1] && y < rect[3];
            room.get(x, y) + if inside { gain } else { 0 }
        })
    }

    /// The projector's picture as a well-placed camera sees it: 220 by 130 of 320 by 180.
    const WELL: [u32; 4] = [50, 25, 270, 155];

    fn test<'a>(white: &'a Gray, black: &'a Gray) -> SpotPhotos<'a> {
        SpotPhotos {
            white,
            black,
            later: Some(white),
            missing: None,
        }
    }

    #[test]
    fn a_camera_that_sees_the_whole_picture_sharply_is_a_good_spot() {
        let black = room(0);
        let white = lit(&black, WELL, 120);
        let said = check_spot(&test(&white, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::Good, "{:?}", said.lines);
        assert_eq!(said.head(), "Good spot - take the photo");
        assert_eq!(
            said.lines,
            [
                "The camera sees all of the projector's light, sharp and held still. It fills \
              about half of the picture."
            ]
        );
    }

    #[test]
    fn a_camera_at_the_ceiling_is_never_praised_and_hears_which_way_to_turn() {
        // The light is out of its picture: a glow of 0 to 9 levels, stronger to the right.
        let black = room(0);
        let white = Gray::from_fn(320, 180, |x, y| black.get(x, y) + (x * 10 / 320) as u8);
        let said = check_spot(&test(&white, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet);
        assert_eq!(said.head(), "Not here yet");
        assert!(said.lines[0].starts_with("The camera can't see the projector's light"));
        assert!(
            said.lines[1].starts_with("Turn it to the right"),
            "{:?}",
            said.lines
        );
        // A strong glow thrown on the ceiling, brightest in the middle of the picture: light,
        // but not the picture.
        let white = Gray::from_fn(320, 180, |x, y| {
            let (dx, dy) = ((f64::from(x) - 160.0) / 90.0, (f64::from(y) - 90.0) / 50.0);
            black.get(x, y) + (90.0 * (-(dx * dx + dy * dy)).exp()) as u8
        });
        let said = check_spot(&test(&white, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet, "{:?}", said.lines);
        // The same picture twice, with the projector off or its window elsewhere.
        let said = check_spot(&test(&black, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet);
        assert_eq!(said.lines.len(), 1, "no side is brighter: {:?}", said.lines);
    }

    #[test]
    fn a_blurred_or_a_moved_camera_is_told_so() {
        let soft = |g: &Gray| {
            Gray::from_fn(g.width, g.height, |x, y| {
                let mut sum = 0u32;
                for dy in -5..=5 {
                    for dx in -5..=5 {
                        sum += u32::from(g.at(i64::from(x) + dx, i64::from(y) + dy));
                    }
                }
                (sum / 121) as u8
            })
        };
        let black = room(0);
        let white = lit(&black, WELL, 120);
        let (soft_white, soft_black) = (soft(&white), soft(&black));
        let said = check_spot(&test(&soft_white, &soft_black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet);
        assert!(said.lines[0].contains("out of focus"), "{:?}", said.lines);

        let slid = lit(&room(6), [56, 25, 276, 155], 120);
        let photos = SpotPhotos {
            later: Some(&slid),
            ..test(&white, &black)
        };
        let said = check_spot(&photos, &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet);
        assert!(said.lines[0].starts_with("The camera moved"), "{said:?}");
        // Cut off, the side is said.
        let cut = lit(&black, [0, 25, 200, 155], 120);
        let said = check_spot(&test(&cut, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::NotYet);
        assert!(said.lines[0].contains("runs off the left"), "{said:?}");
    }

    #[test]
    fn the_same_spot_twice_adds_nothing_and_says_so() {
        let black = room(0);
        let white = lit(&black, WELL, 120);
        let earlier = Earlier {
            photos: vec![&white],
            missing: None,
            mapped: true,
        };
        let said = check_spot(&test(&white, &black), &earlier);
        assert_eq!(said.verdict, Verdict::NothingNew);
        assert_eq!(said.head(), "Nothing new from here");
        assert_eq!(
            said.lines,
            [
                "The camera stands where it has already taken a look. Carry it to the next spot \
              first."
            ]
        );
        // From elsewhere, with nothing missing, it is of some use and says of what.
        let other_black = Gray::from_fn(320, 180, |x, y| black.get(319 - x, 179 - y));
        let other = lit(&other_black, [40, 30, 250, 150], 120);
        let said = check_spot(&test(&other, &other_black), &earlier);
        assert_eq!(said.verdict, Verdict::Usable, "{said:?}");
        assert!(said.lines[1].contains("already read every part"));
    }

    #[test]
    fn a_new_spot_is_good_when_it_sees_what_the_earlier_looks_lack() {
        let black = room(0);
        let white = lit(&black, WELL, 120);
        let earlier = Earlier {
            photos: Vec::new(),
            missing: Some("the left side of the picture".into()),
            mapped: true,
        };
        // The missing part by itself lights 20 by 60 pixels here.
        let part = lit(&black, [60, 60, 80, 120], 118);
        let photos = SpotPhotos {
            missing: Some(&part),
            ..test(&white, &black)
        };
        let said = check_spot(&photos, &earlier);
        assert_eq!(said.verdict, Verdict::Good, "{said:?}");
        assert_eq!(
            said.lines[1],
            "It also sees the left side of the picture, which no look has read yet."
        );
        // Only its glow reaches the camera.
        let glow = lit(&black, [50, 25, 270, 155], 9);
        let photos = SpotPhotos {
            missing: Some(&glow),
            ..test(&white, &black)
        };
        let said = check_spot(&photos, &earlier);
        assert_eq!(said.verdict, Verdict::NothingNew);
        assert!(
            said.lines[0].starts_with("From here the camera still does not see the left side"),
            "{said:?}"
        );
    }

    #[test]
    fn a_far_or_an_upright_camera_works_and_hears_what_would_be_better() {
        let black = room(0);
        let white = lit(&black, [110, 60, 210, 120], 120);
        let said = check_spot(&test(&white, &black), &Earlier::default());
        assert_eq!(said.verdict, Verdict::Usable, "{said:?}");
        assert!(said.lines[1].starts_with("Come closer"), "{said:?}");
    }
}
