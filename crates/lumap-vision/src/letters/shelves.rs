//! Ledge detection and ground-support queries for [`super::rain::LetterRain`].

use crate::Gray;

/// A place level enough to stand a word on.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shelf {
    pub(super) x0: f32,
    pub(super) x1: f32,
    pub(super) y: f32,
}

/// Whether `map` has anything in row `row` under a box `wide` pixels wide whose left edge is
/// at column `left`. Outside the map there is nothing.
pub(super) fn under(map: Option<&Gray>, left: i64, wide: i64, row: i64) -> bool {
    let Some(map) = map else {
        return false;
    };
    if row < 0 || row >= i64::from(map.height) {
        return false;
    }
    let (x0, x1) = (left.max(0), (left + wide).min(i64::from(map.width)));
    if x0 >= x1 {
        return false;
    }
    let at = row as usize * map.width as usize;
    map.data
        .get(at + x0 as usize..at + x1 as usize)
        .is_some_and(|span| span.iter().any(|&v| v > 0))
}

/// The places in `room` a word can stand: level runs of what is solid, long enough for a short
/// word, with room above them for letters `cap` pixels tall. The longest first, none in
/// another's way.
pub(super) fn shelves_in(room: &Gray, cap: f32) -> Vec<Shelf> {
    const MOST_SHELVES: usize = 16;
    let (w, h) = (i64::from(room.width), i64::from(room.height));
    let solid =
        |x: i64, y: i64| x >= 0 && y >= 0 && x < w && y < h && room.data[(y * w + x) as usize] > 0;
    let least = cap * 1.6;
    let tall = cap.ceil() as i64;
    let mut found: Vec<Shelf> = Vec::new();
    for y in (tall + tall / 2)..h - tall / 4 {
        let (mut start, mut last) = (None, 0);
        for x in 0..=w {
            // A line is let wander a pixel up or down and break for three.
            let on = x < w && (-1..=1).any(|dy| solid(x, y + dy));
            if on {
                start = start.or(Some(x));
                last = x;
            } else if let Some(from) = start.filter(|_| x - last > 3 || x == w) {
                if (last - from) as f32 >= least {
                    found.push(Shelf {
                        x0: from as f32,
                        x1: last as f32 + 1.0,
                        y: y as f32,
                    });
                }
                start = None;
            }
        }
    }
    // Mostly open above: a letter there stands in front of the wall, not across another edge.
    found.retain(|s| {
        let (x0, x1) = (s.x0 as i64, s.x1 as i64);
        let (y0, y1) = (s.y as i64 - tall, s.y as i64 - 3);
        let crossed = (y0..y1)
            .filter(|y| {
                let on = (x0..x1).filter(|x| solid(*x, *y)).count() as f32;
                on > (x1 - x0) as f32 * 0.4
            })
            .count();
        crossed == 0
    });
    found.sort_by(|a, b| (b.x1 - b.x0).total_cmp(&(a.x1 - a.x0)));
    let mut out: Vec<Shelf> = Vec::new();
    for s in found {
        let clear = out
            .iter()
            .all(|o| (o.y - s.y).abs() >= cap * 1.35 || o.x1 <= s.x0 || o.x0 >= s.x1);
        if clear && out.len() < MOST_SHELVES {
            out.push(s);
        }
    }
    out
}
