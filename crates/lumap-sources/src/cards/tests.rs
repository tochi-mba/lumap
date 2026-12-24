//! The cards at every shape of place: whole-pixel lines, the same on both sides of the middle, a
//! black ground, words that can be read, and every square and bar there.

use super::drawing::{cell, lines_along, STEPS};
use super::sheet::{Area, Sizes};
use super::*;
use std::collections::HashSet;

const PLACES: [(u32, u32); 9] = [
    (1920, 1080),
    (1024, 768),
    (400, 1000),
    (1000, 300),
    (1366, 768),
    (1081, 1921),
    (300, 260),
    (160, 140),
    (640, 640),
];

fn on(width: u32, height: u32, surface: Option<&str>) -> Place<'_> {
    Place {
        projector: "left",
        surface,
        width,
        height,
    }
}

fn at(frame: &Frame, x: u32, y: u32) -> [u8; 3] {
    let p = frame.pixel(i64::from(x), i64::from(y));
    [p[0], p[1], p[2]]
}

#[test]
fn every_card_fills_every_place_solid_and_the_same_each_time() {
    for card in Card::ALL {
        for (w, h) in PLACES {
            let place = on(w, h, None);
            let frame = draw(card, &place);
            assert!(frame.is_consistent());
            assert_eq!((frame.width, frame.height), (w, h));
            assert!(frame.rgba.chunks_exact(4).all(|p| p[3] == 255));
            assert_eq!(frame, draw(card, &place), "{card:?} {w}x{h}");
        }
        // The smallest places draw what there is room for and do not fall over.
        for (w, h) in [(0, 0), (1, 1), (3, 40), (40, 3), (17, 16)] {
            assert!(draw(card, &on(w, h, Some("a"))).is_consistent());
            assert!(preview(card, w, h).is_consistent());
        }
    }
}

#[test]
fn most_of_every_card_is_black_and_true_black() {
    for card in Card::ALL {
        for (w, h) in PLACES {
            let frame = draw(card, &on(w, h, None));
            let black = frame
                .rgba
                .chunks_exact(4)
                .filter(|p| p[..3] == [0; 3])
                .count();
            let share = black as f64 / f64::from(w * h);
            assert!(share > 0.25, "{card:?} at {w}x{h}: {share}");
        }
    }
}

#[test]
fn cells_are_square_and_counted_from_the_middle() {
    assert_eq!(cell(1920, 1080), 120);
    assert_eq!(cell(1280, 720), 80);
    assert_eq!(cell(1024, 768), 64);
    assert_eq!(cell(400, 1000), 40);
    // 1366 and 768 share nothing but 2: about nine cells to the short side all the same.
    assert_eq!(cell(1366, 768), 85);
    for (len, line) in [(1920, 2), (1081, 3), (300, 2)] {
        let lines = lines_along(len, line, 85);
        let mirrored: Vec<i64> = lines
            .iter()
            .rev()
            .map(|x| i64::from(len) - i64::from(line) - x)
            .collect();
        assert_eq!(lines, mirrored, "as much left as right");
        assert!(lines.contains(&((i64::from(len) - i64::from(line)) / 2)));
        assert!(lines.windows(2).all(|w| w[1] - w[0] == 85));
    }
}

#[test]
fn the_grid_is_on_whole_pixels_with_white_on_all_four_edges() {
    for (w, h) in PLACES {
        let frame = draw(Card::Straight, &on(w, h, None));
        for x in 0..w {
            assert_eq!(at(&frame, x, 0), [255; 3], "{w}x{h} top");
            assert_eq!(at(&frame, x, h - 1), [255; 3], "{w}x{h} bottom");
        }
        for y in 0..h {
            assert_eq!(at(&frame, 0, y), [255; 3], "{w}x{h} left");
            assert_eq!(at(&frame, w - 1, y), [255; 3], "{w}x{h} right");
        }
        // The middle is marked, and no words are over it.
        assert_eq!(at(&frame, w / 2, h / 2), [0, 220, 255], "{w}x{h} middle");
    }
    // Along a row with no circle and no words, every line of the grid is two full pixels.
    let frame = draw(Card::Straight, &on(1920, 1080, None));
    let y = 30;
    for x in (600..1320).step_by(120).filter(|x| *x != 960) {
        let near: Vec<[u8; 3]> = (x - 2..x + 2).map(|x| at(&frame, x, y)).collect();
        assert_eq!(near, [[0; 3], [130; 3], [130; 3], [0; 3]], "at {x}");
    }
}

#[test]
fn the_circles_are_round() {
    for (w, h) in PLACES {
        let frame = draw(Card::Straight, &on(w, h, None));
        let yellow = |p: [u8; 3]| p[0] > 200 && (150..=215).contains(&p[1]) && p[2] < 60;
        // Out from the middle, past the words, where the large circle meets the two lines.
        let far = |step: &dyn Fn(u32) -> (u32, u32), most: u32| {
            (0..most).rev().find(|d| {
                let (x, y) = step(*d);
                yellow(at(&frame, x, y))
            })
        };
        // Beside the coloured lines, which are drawn first and so lie under the circle.
        let right = far(&|d| (w / 2 + d, h / 2), w / 2).unwrap();
        let down = far(&|d| (w / 2, h / 2 + d), h / 2).unwrap();
        assert!(right.abs_diff(down) <= 1, "{w}x{h}: {right} and {down}");
        let short = f64::from(w.min(h));
        assert!((f64::from(right) / short - 0.46).abs() < 0.02, "{w}x{h}");
    }
}

#[test]
fn every_dark_and_bright_square_is_there_and_no_other_grey_hides_it() {
    for (w, h) in PLACES {
        let frame = draw(Card::DarkAndBright, &on(w, h, None));
        let mut count = [0u32; 256];
        for p in frame.rgba.chunks_exact(4) {
            if p[0] == p[1] && p[1] == p[2] {
                count[usize::from(p[0])] += 1;
            }
        }
        for step in STEPS {
            let (dark, bright) = (usize::from(step), usize::from(255 - step));
            assert!(count[dark] >= 40, "{w}x{h}: {step} on black");
            assert!(count[bright] >= 40, "{w}x{h}: {step} on white");
        }
    }
    // The strip runs from black to white with nothing left out.
    let frame = draw(Card::DarkAndBright, &on(1920, 1080, None));
    let row = 1080 * 76 / 100;
    let levels: HashSet<u8> = (32..1888).map(|x| at(&frame, x, row)[0]).collect();
    assert_eq!(levels.len(), 256);
}

#[test]
fn every_named_colour_is_pure_and_as_wide_as_the_next() {
    for (w, h) in PLACES {
        let frame = draw(Card::Colours, &on(w, h, None));
        for colour in [
            [255, 255, 0],
            [0, 255, 255],
            [0, 255, 0],
            [255, 0, 255],
            [255, 0, 0],
            [0, 0, 255],
        ] {
            let many = frame
                .rgba
                .chunks_exact(4)
                .filter(|p| p[..3] == colour)
                .count();
            let share = many as f64 / f64::from(w * h);
            assert!(share > 0.02, "{w}x{h} {colour:?}: {share}");
        }
    }
}

#[test]
fn one_pixel_lines_are_one_pixel_and_a_bent_card_has_none() {
    let frame = draw(Card::Sharp, &on(1920, 1080, None));
    // Somewhere white and black take turns pixel by pixel, across and down.
    let turns = |step: &dyn Fn(u32) -> (u32, u32), n: u32| {
        (0..n).all(|i| {
            let (x, y) = step(i);
            at(&frame, x, y) == if i % 2 == 0 { [255; 3] } else { [0; 3] }
        })
    };
    let found = |across: bool| {
        (300..700).any(|y| {
            (32..1800).any(|x| turns(&|i| if across { (x + i, y) } else { (x, y + i) }, 40))
        })
    };
    assert!(found(true) && found(false));

    let whole = on(1920, 1080, None);
    let bent = on(1920, 1080, Some("door"));
    let told = |p: &Place<'_>| Plan::new(p.width, p.height, p.surface.is_some()).lines_told();
    assert_eq!(told(&whole), Some((2, 4)));
    assert_eq!(told(&bent), Some((4, 8)));
    assert!(good(Card::Sharp, &bent, told(&bent)).contains("boxes 4 and 8"));
    // A mug has no room for them, and is not told to look for them.
    let mug = on(160, 140, Some("mug"));
    assert_eq!(told(&mug), None);
    assert!(!good(Card::Sharp, &mug, None).contains("boxes"));
}

#[test]
fn a_question_is_a_twelfth_of_the_height_and_every_card_says_all_it_has_to() {
    let read = |card, w, h, surface| drawn(card, &on(w, h, surface)).said;
    let cap = |said: &[(Role, f64)], role| {
        let found = said.iter().find(|s| s.0 == role);
        found.map(|s| s.1).unwrap_or_default()
    };
    for card in Card::ALL {
        for (w, h) in [(1920, 1080), (1024, 768), (1366, 768)] {
            let said = read(card, w, h, None);
            let high = f64::from(h);
            let question = cap(&said, Role::Question);
            assert!(
                question >= high / 12.0 - 0.01,
                "{card:?} {w}x{h}: {question}"
            );
            for role in [Role::Good, Role::IfNot] {
                let words = cap(&said, role);
                assert!(words >= high / 50.0, "{card:?} {w}x{h} {role:?}: {words}");
            }
        }
        // A door and a shelf say all of it too, as large as they can.
        for (w, h) in [(400, 1000), (1000, 300)] {
            let said = read(card, w, h, Some("door"));
            for role in [Role::Question, Role::Where, Role::Good, Role::IfNot] {
                assert!(cap(&said, role) >= 5.5, "{card:?} {w}x{h} {role:?}");
            }
        }
    }
}

#[test]
fn what_cannot_be_read_is_left_out_from_the_end_and_never_cut_short() {
    let sheet = Sheet::new(8, 8);
    let said = [
        (Role::Where, "door, on projector left"),
        (Role::Question, "Is it sharp?"),
        (Role::Good, "Good: the grey dot in every star is tiny."),
        (Role::IfNot, "If not: turn the ring on the lens."),
    ];
    let sizes = Sizes {
        question: 12.0,
        most: 8.0,
        least: 7.0,
    };
    let fits = |w: f64, h: f64| {
        let block = sheet.fit(&said, Area::new(0.0, 0.0, w, h), sizes);
        [Role::Question, Role::Where, Role::Good, Role::IfNot].map(|r| block.cap(r).is_some())
    };
    assert_eq!(fits(400.0, 200.0), [true; 4]);
    assert_eq!(fits(400.0, 46.0), [true, true, true, false]);
    assert_eq!(fits(400.0, 32.0), [true, true, false, false]);
    assert_eq!(fits(400.0, 17.0), [true, false, false, false]);
    assert_eq!(fits(10.0, 10.0), [false; 4]);
}

#[test]
fn a_card_says_where_it_is_and_what_to_press() {
    let wall = on(1280, 720, None);
    let door = on(300, 700, Some("door"));
    assert_eq!(where_it_is(&wall), "Projector left, 1280 x 720");
    assert_eq!(where_it_is(&door), "door, on projector left");
    for card in Card::ALL {
        for place in [&wall, &door] {
            assert!(good(card, place, None).starts_with("Good: "));
            assert!(!if_not(card, place).is_empty());
        }
        assert_ne!(card.next(), card);
    }
    assert!(if_not(Card::Straight, &door)[0].contains("this surface"));
    let round: HashSet<Card> = std::iter::successors(Some(Card::Straight), |c| Some(c.next()))
        .take(4)
        .collect();
    assert_eq!(round.len(), 4, "Next goes through all of them");
}
