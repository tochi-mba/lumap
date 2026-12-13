//! The preview's layers against a simulated room: a projector photographed through a wall the
//! camera sees at an angle, stripe pair by stripe pair.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use lumap_vision::graycode::PatternFrame;
use lumap_vision::studio::{self, CameraModel, Room};

/// A projector small enough to scan in a moment.
const PW: u32 = 64;
const PH: u32 = 36;
/// The camera watching it: finer than the projector, so every stripe can be read.
const CW: u32 = 256;
const CH: u32 = 144;

fn camera() -> CameraModel {
    CameraModel {
        width: CW,
        height: CH,
        noise: 0.0,
        blur: 0.0,
        vignette: 0.0,
        ..CameraModel::default()
    }
}

/// A scan of `room` as far as `pairs` stripe pairs (all of them when `None`), with the preview
/// as it stood after each pair.
fn scan(room: &Room, pairs: Option<usize>) -> Vec<Preview> {
    let code = GrayCode::new(PW, PH);
    let cam = camera();
    let shoot = |f: &PatternFrame| studio::photograph(room, &code.render(f), &cam);
    let colour = shoot(&PatternFrame::White);
    let white = Gray::from_rgba(&colour);
    let black = Gray::from_rgba(&shoot(&PatternFrame::Black));
    let framing = lumap_vision::framing::check(&white, &black);
    let mut preview = Preview::new(&code, &framing.footprint, &white, &black, Some(&colour));
    let mut steps = vec![preview.clone()];
    let stripes: Vec<&PatternFrame> = code.frames()[2..].iter().collect();
    for pair in stripes.chunks(2).take(pairs.unwrap_or(usize::MAX)) {
        let PatternFrame::Bit { axis, .. } = *pair[0] else {
            unreachable!("stripes follow white and black");
        };
        let pattern = Gray::from_rgba(&shoot(pair[0]));
        let inverse = Gray::from_rgba(&shoot(pair[1]));
        preview.add(axis, &pattern, &inverse, &white, &black);
        steps.push(preview.clone());
    }
    steps
}

fn wall() -> Room {
    Room::flat_wall(PW, PH, CW, CH)
}

/// How many separate lines a row of the grid crosses: runs of drawn cells at least as strong
/// as `alpha`.
fn lines_across(drape: &Drape, y: u32, alpha: u8) -> usize {
    let row: Vec<bool> = (0..drape.grid.width)
        .map(|x| drape.grid.get(x, y)[3] >= alpha)
        .collect();
    row.windows(2).filter(|w| !w[0] && w[1]).count()
}

#[test]
fn a_reading_knows_its_band_and_the_pixels_it_covers() {
    let mut r = Reading::default();
    // Nothing read: the one band is the whole axis.
    assert_eq!(r.span(11, 1920), (0, 1920));
    // Gray code 1, then 1: binary 10, the third of four bands.
    r.read(true);
    assert_eq!((r.band(), r.span(11, 1920)), (1, (1024, 1920)));
    r.read(true);
    assert_eq!((r.band(), r.band_at(1)), (2, 1));
    assert_eq!(r.span(11, 1920), (1024, 1536));
    // A band beyond the projector covers nothing: 1080 rows stop short of the code's 2048.
    assert_eq!(r.span(11, 1080), (1024, 1080));
    // Gray code 1, 1, 0 is binary 100: the fifth of eight bands, cut short by the last row.
    r.read(false);
    assert_eq!((r.band(), r.span(11, 1080)), (4, (1024, 1080)));
    // Gray code 1, 0, 0 is binary 111: the last band, wholly beyond it.
    let mut last = Reading::default();
    for bit in [true, false, false] {
        last.read(bit);
    }
    assert_eq!((last.band(), last.span(11, 1080)), (7, (1080, 1080)));
}

#[test]
fn the_grid_starts_as_an_outline_and_doubles_its_lines_pair_by_pair() {
    let steps = scan(&wall(), Some(4));
    let mid = CH / 2;
    // Before any stripe: the room is dimmed, the projection outlined, nothing else drawn.
    let before = steps[0].drape();
    assert_eq!(
        before.room.get(0, 0)[3],
        255,
        "the room beside the projection"
    );
    assert_eq!(before.room.get(CW / 2, mid)[3], 0, "the projection itself");
    assert_eq!(lines_across(&before, mid, 255), 2, "its two sides");
    assert!(before.fresh.data.iter().all(|&v| v == 0));
    assert!(before.labels.is_empty());
    // Each pair doubles the bands: 1, 3, 7 and 15 lines between the two sides.
    for (pairs, lines) in [(1, 1), (2, 3), (3, 7), (4, 15)] {
        let drape = steps[pairs].drape();
        assert_eq!(lines_across(&drape, mid, 100), lines + 2, "after {pairs}");
        assert_eq!(steps[pairs].pairs(), (pairs as u32, 0));
    }
    // The first line is where the middle of the projector lands, and says so.
    let first = steps[1].drape();
    let label = first.labels[0];
    assert_eq!((label.pixel, label.axis), (PW / 2, Axis::X));
    let room = wall();
    let x = (label.at.0 * CW as f32) as u32;
    let y = (label.at.1 * CH as f32) as u32;
    let truth = studio::truth(&room, &camera(), x, y + 2).unwrap();
    assert!((truth.x - f64::from(PW / 2)).abs() < 1.5, "{truth:?}");
    // The quarters are labelled too, and no finer line is.
    let pixels = |d: &Drape| d.labels.iter().map(|l| l.pixel).collect::<Vec<_>>();
    assert_eq!(pixels(&steps[2].drape()), vec![16, 32, 48]);
    assert_eq!(pixels(&steps[4].drape()), vec![16, 32, 48]);
}

#[test]
fn the_newest_pair_flashes_its_lines_and_its_stripes() {
    let steps = scan(&wall(), Some(3));
    let mid = CH / 2;
    let drape = steps[2].drape();
    let strong = |x: u32| drape.fresh.get(x, mid)[3] == 255;
    let runs = (0..CW - 1).filter(|&x| !strong(x) && strong(x + 1)).count();
    assert_eq!(runs, 2, "the second pair adds the two quarter lines");
    // Its stripes show faintly where they were read as lit, and not where they were dark.
    let faint = (0..CW)
        .filter(|&x| drape.fresh.get(x, mid)[3] == 56)
        .count();
    let none = (0..CW).filter(|&x| drape.fresh.get(x, mid)[3] == 0).count();
    assert!(faint > 60 && none > 60, "{faint} lit, {none} dark");
    // Lines drawn by earlier pairs are in the grid but no longer fresh.
    let third = steps[3].drape();
    let centre = (0..CW).find(|&x| steps[1].drape().fresh.get(x, mid)[3] == 255);
    let centre = centre.unwrap();
    assert_eq!(third.grid.get(centre, mid)[3], 255);
    assert!(third.fresh.get(centre, mid)[3] < 255);
}

#[test]
fn lines_run_both_ways_once_the_rows_are_read() {
    let steps = scan(&wall(), None);
    let done = steps.last().unwrap();
    assert_eq!(done.pairs(), (6, 6));
    let drape = done.drape();
    let column: Vec<bool> = (0..CH)
        .map(|y| drape.grid.get(CW / 2 + 3, y)[3] >= 128)
        .collect();
    let down = column.windows(2).filter(|w| !w[0] && w[1]).count();
    assert!(down >= 16, "{down} lines down the projection");
    // Rows are labelled at their left end.
    let rows: Vec<&Label> = drape.labels.iter().filter(|l| l.axis == Axis::Y).collect();
    assert_eq!(rows.iter().map(|l| l.pixel).collect::<Vec<_>>(), [16, 32]);
    assert!(rows.iter().all(|l| l.at.0 < 0.2));
    // Past the drawn lines, cells placed more finely fill in softly.
    assert!(drape.grid.get(CW / 2 + 3, CH / 2 + 3)[3] > 0);
}

#[test]
fn what_cannot_be_read_is_hatched_and_a_lone_misread_draws_no_ring() {
    let steps = scan(&wall(), Some(4));
    let mut p = steps[4].clone();
    let at = |x: u32, y: u32| (y * CW + x) as usize;
    assert!(p.drape().unread.data.iter().all(|&v| v == 0));
    // A patch that stopped at the first stripe (something in the way), and a dim one.
    for y in 60..70 {
        for x in 100..110 {
            p.cells[at(x, y)].x = Reading {
                gray: 0,
                n: 1,
                done: true,
            };
            p.cells[at(x + 30, y)].lit = false;
        }
    }
    let drape = p.drape();
    assert!(drape.unread.get(104, 64)[3] > 0 && drape.unread.get(134, 64)[3] > 0);
    assert_eq!(drape.unread.get(80, 64)[3], 0);
    // Too early to say a stripe will never be read: with two pairs shown, nothing is hatched.
    let mut early = steps[2].clone();
    early.cells[at(104, 64)].x.done = true;
    assert_eq!(early.drape().unread.get(104, 64)[3], 0);
    // One cell that read the other half of the projector, far from any line.
    let mut q = steps[4].clone();
    let before = q.drape();
    let (x, y) = (0..CW)
        .map(|x| (x, CH / 2))
        .find(|&(x, y)| {
            x > 40
                && (x - 3..=x + 3).all(|n| before.grid.get(n, y)[3] == 0 && q.cells[at(n, y)].lit)
        })
        .unwrap();
    q.cells[at(x, y)].x.gray ^= 0b1000;
    assert_eq!(q.drape().grid, before.grid);
}

#[test]
fn the_picture_develops_from_bars_into_the_wall() {
    let room = Room::box_on_wall(PW, PH, CW, CH);
    let steps = scan(&room, None);
    // Nothing is placed before the first stripe.
    assert!(steps[0].developed(PW).data.iter().all(|&v| v == 0));
    // One pair: two bars, each one colour from top to bottom.
    let bars = steps[1].developed(PW);
    assert_eq!((bars.width, bars.height), (PW, PH));
    for x in [4, PW - 4] {
        let top = bars.get(x, 0);
        assert_eq!(top[3], 255);
        assert!((0..PH).all(|y| bars.get(x, y) == top));
    }
    // The whole scan: the box's faces stand out from the wall in their own shades.
    let done = steps.last().unwrap().developed(PW);
    let painted = done.data.chunks_exact(4).filter(|p| p[3] == 255).count();
    assert!(painted as u32 > PW * PH * 9 / 10, "{painted} pixels placed");
    let cam = camera();
    let colour = studio::photograph(
        &room,
        &GrayCode::new(PW, PH).render(&PatternFrame::White),
        &cam,
    );
    let mut worst = 0;
    let mut compared = 0;
    for cy in (4..CH - 4).step_by(6) {
        for cx in (4..CW - 4).step_by(6) {
            let Some(p) = studio::truth(&room, &cam, cx, cy) else {
                continue;
            };
            // Away from the faces' edges, where neighbouring cells share a shade: a cell on
            // a stripe's edge may be placed a projector pixel to either side.
            let flat = [(-7, 0), (7, 0), (0, -7), (0, 7)].iter().all(|&(dx, dy)| {
                let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
                nx >= 0
                    && ny >= 0
                    && (nx as u32) < CW
                    && (ny as u32) < CH
                    && colour.get(nx as u32, ny as u32) == colour.get(cx, cy)
            });
            if !flat {
                continue;
            }
            let seen = colour.get(cx, cy)[0];
            let placed = done.get((p.x as u32).min(PW - 1), (p.y as u32).min(PH - 1))[0];
            worst = worst.max(seen.abs_diff(placed));
            compared += 1;
        }
    }
    assert!(
        compared > 100 && worst <= 4,
        "{compared} spots, worst {worst}"
    );
    // A wider picture keeps the projector's shape.
    let wide = steps.last().unwrap().developed(160);
    assert_eq!((wide.width, wide.height), (160, 90));
}

#[test]
fn a_spot_is_found_in_the_other_view_in_a_box_that_shrinks() {
    let room = wall();
    let steps = scan(&room, None);
    let (cx, cy) = (150, 80);
    let (u, v) = ((cx as f32 + 0.5) / CW as f32, (cy as f32 + 0.5) / CH as f32);
    let truth = studio::truth(&room, &camera(), cx, cy).unwrap();
    let mut last = (PW, PH);
    assert!(steps[0].in_projector(u, v).is_none(), "nothing read yet");
    for step in &steps[1..] {
        let spot = step.in_projector(u, v).unwrap();
        let (w, h) = (spot.x.1 - spot.x.0, spot.y.1 - spot.y.0);
        assert!(f64::from(spot.x.0) <= truth.x && truth.x < f64::from(spot.x.1));
        assert!(f64::from(spot.y.0) <= truth.y && truth.y < f64::from(spot.y.1));
        assert!(w <= last.0 && h <= last.1 && (w < last.0 || h < last.1));
        last = (w, h);
    }
    assert_eq!(last, (1, 1), "placed to the pixel");
    // Off the projection there is nothing to find.
    assert!(steps[3].in_projector(0.0, 0.0).is_none());
    assert!(steps[3].in_projector(2.0, 2.0).is_none());
    // The other way: the cells that may show a projector pixel include the one that does.
    let (px, py) = (truth.x as u32, truth.y as u32);
    for (pairs, step) in steps.iter().enumerate().skip(1) {
        let runs = step.in_camera(px, py);
        assert!(
            runs.iter()
                .any(|&(y, from, to)| y == cy && from <= cx && cx < to),
            "after {pairs}"
        );
    }
    let cells = |runs: &[Run]| runs.iter().map(|r| r.2 - r.1).sum::<u32>();
    let coarse = cells(&steps[1].in_camera(px, py));
    let fine = cells(&steps[12].in_camera(px, py));
    assert!(coarse > 5000 && fine < 40, "{coarse} cells, then {fine}");
    assert!(steps[0].in_camera(px, py).is_empty());
}

#[test]
fn precision_halves_with_every_pair_and_stops_where_reading_stops() {
    let steps = scan(&wall(), None);
    assert_eq!(steps[0].precision(), Some((32.0, 18.0)));
    assert_eq!(steps[1].precision(), Some((16.0, 18.0)));
    assert_eq!(steps[3].precision(), Some((4.0, 18.0)));
    assert_eq!(steps[6].precision(), Some((0.5, 18.0)));
    // 36 rows in a 64-row code: the first pair splits off rows 32 to 35, and most of the wall
    // is in the 32 above them.
    assert_eq!(steps[7].precision(), Some((0.5, 16.0)));
    assert_eq!(steps[12].precision(), Some((0.5, 0.5)));
    // A camera that cannot tell the fine stripes apart stops getting better.
    let mut blind = steps[2].clone();
    for c in &mut blind.cells {
        c.x.done = true;
    }
    let flat = Gray::from_fn(CW, CH, |_, _| 100);
    blind.add(Axis::X, &flat, &flat, &flat, &Gray::new(CW, CH));
    assert_eq!(blind.pairs(), (3, 0));
    assert_eq!(blind.precision(), Some((8.0, 18.0)));
    // A projector that lights nothing has nothing to place.
    let dark = Gray::new(CW, CH);
    let none = Preview::new(&GrayCode::new(PW, PH), &dark, &dark, &dark, None);
    assert_eq!(none.precision(), None);
    assert_eq!((none.cells(), none.projector()), ((CW, CH), (PW, PH)));
}

#[test]
fn a_big_camera_picture_is_judged_in_cells_and_takes_its_colours_from_the_photo() {
    // 1280 across: cells four pixels a side.
    let (w, h) = (1280, 720);
    let footprint = Gray::from_fn(w, h, |x, _| if x < 640 { 255 } else { 0 });
    let white = Gray::from_fn(w, h, |_, _| 200);
    let black = Gray::from_fn(w, h, |_, _| 10);
    let colour = Rgba::from_fn(w, h, |x, _| {
        if x % 4 < 2 {
            [200, 100, 0, 255]
        } else {
            [100, 0, 200, 255]
        }
    });
    let code = GrayCode::new(1920, 1080);
    let mut p = Preview::new(&code, &footprint, &white, &black, Some(&colour));
    assert_eq!(p.cells(), (320, 180));
    assert_eq!(p.cells[0].rgb, [150, 50, 100], "the mean of the cell");
    assert!(p.cells[0].lit && !p.cells[319].inside);
    // Left quarter lit in the pattern: the stripe is read from each cell's middle.
    let pattern = Gray::from_fn(w, h, |x, _| if x < 320 { 200 } else { 10 });
    let inverse = Gray::from_fn(w, h, |x, _| if x < 320 { 10 } else { 200 });
    p.add(Axis::X, &pattern, &inverse, &white, &black);
    assert_eq!((p.cells[0].x.gray, p.cells[100].x.gray), (1, 0));
    assert_eq!(p.in_projector(0.01, 0.5).unwrap().x, (1024, 1920));
    // Without a colour photo (or one of another size) the white photo's grey stands in.
    let other = Rgba::new(8, 8);
    let grey = Preview::new(&code, &footprint, &white, &black, Some(&other));
    assert_eq!(grey.cells[0].rgb, [200; 3]);
    // Light bounced beside the projection is inside its outline but not read.
    let glow = Gray::from_fn(w, h, |x, _| if x < 320 { 220 } else { 50 });
    let dim = Preview::new(&code, &footprint, &glow, &black, None);
    assert!(dim.cells[0].lit);
    assert!(dim.cells[100].inside && !dim.cells[100].lit);
}
