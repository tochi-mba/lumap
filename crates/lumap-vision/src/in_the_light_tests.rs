//! A drawn room: a wall that reads 20 in the room's own light and 200 under full projector
//! light, a side camera that misses the picture's left end, and somebody oval in the beam.

use super::*;

/// The camera's picture.
const CAM: (u32, u32) = (160, 90);
/// The places of the projector's picture, each two camera pixels wide and high.
const PLACES: (u32, u32) = (80, 45);
/// How many camera pixels of the picture's left end the camera does not see.
const MISSED: u32 = 20;
/// How far to the side of its shadow the camera sees a body.
const ASIDE: u32 = 14;
const BLACK: u8 = 20;

fn settings() -> ShadowSettings {
    ShadowSettings {
        min_area: 10,
        ..ShadowSettings::default()
    }
}

/// The place that camera column `x` and row `y` look at.
fn place(x: u32, y: u32) -> Option<(u32, u32)> {
    let p = ((x + MISSED) / 2, y / 2);
    (p.0 < PLACES.0 && p.1 < PLACES.1).then_some(p)
}

fn cells() -> Vec<Option<(u32, u32)>> {
    (0..PLACES.1)
        .flat_map(|y| (0..PLACES.0).map(move |x| (x, y)))
        .map(|(x, y)| Some(((2 * x + 1).checked_sub(MISSED)?, 2 * y + 1)))
        .collect()
}

/// True where somebody stands in the light of place `(x, y)`.
fn blocked((x, y): (u32, u32)) -> bool {
    let (dx, dy) = (f64::from(x) - 45.0, f64::from(y) - 28.0);
    (dx / 8.0).powi(2) + (dy / 16.0).powi(2) <= 1.0
}

/// The empty wall under `light`.
fn wall(light: u8) -> Gray {
    Gray::from_fn(CAM.0, CAM.1, |x, y| {
        let lift = place(x, y).map_or(0, |_| 180 * u16::from(light) / 255);
        BLACK + lift as u8
    })
}

/// Who is in the drawn room.
#[derive(Clone, Copy)]
enum Who {
    Nobody,
    /// Only the shadow is in the camera's view.
    Shadow,
    /// A body of this brightness, seen this many pixels beside its shadow.
    Body(u8, u32),
}

/// What the camera sees under `light` when the room is `brighter` than at its scan, with up to
/// three levels of noise either way.
fn photo(light: u8, who: Who, brighter: u8) -> Gray {
    let empty = wall(light);
    Gray::from_fn(CAM.0, CAM.1, |x, y| {
        let in_light = |x: u32| place(x, y).is_some_and(blocked);
        let v = match who {
            Who::Body(level, aside) if in_light(x + aside) => level,
            Who::Body(..) | Who::Shadow if in_light(x) => BLACK,
            _ => empty.get(x, y),
        };
        let noise = ((x * 7 + y * 13 + x * y) % 7) as i32 - 3;
        (i32::from(v) + i32::from(brighter) + noise).clamp(0, 255) as u8
    })
}

/// The answers for `observed` when the wall was lit by something from `least` to `most`: those
/// for the places somebody would block, and the others.
fn answers(observed: &Gray, least: u8, most: u8) -> (Vec<Seen>, Vec<Seen>) {
    let (dimmest, brightest, black) = (wall(least), wall(most), wall(0));
    let room = EmptyRoom {
        dimmest: &dimmest,
        brightest: &brightest,
        black: &black,
    };
    let all = judge(observed, &room, &cells(), &settings());
    assert_eq!(all.len(), (PLACES.0 * PLACES.1) as usize);
    let (mut theirs, mut others) = (Vec::new(), Vec::new());
    for (i, seen) in (0u32..).zip(all) {
        if blocked((i % PLACES.0, i / PLACES.0)) {
            theirs.push(seen);
        } else {
            others.push(seen);
        }
    }
    (theirs, others)
}

fn count(places: &[Seen], seen: Seen) -> usize {
    places.iter().filter(|p| **p == seen).count()
}

#[test]
fn a_lit_empty_room_is_empty_and_what_the_camera_misses_is_not() {
    let (theirs, others) = answers(&photo(255, Who::Nobody, 0), 255, 255);
    assert_eq!(count(&theirs, Seen::Nobody), theirs.len());
    assert!(!somebody_may_be_there(&theirs));
    // The ten columns at the left end.
    let missed = count(&others, Seen::CannotTell(Why::OutOfView));
    assert_eq!(missed, 10 * PLACES.1 as usize);
    assert_eq!(count(&others, Seen::Nobody), others.len() - missed);
    assert!(
        somebody_may_be_there(&others),
        "who stands there is not known"
    );
}

#[test]
fn a_body_or_a_shadow_unlike_the_wall_is_somebody() {
    let people = [
        Who::Shadow,
        Who::Body(30, ASIDE),
        Who::Body(110, ASIDE),
        Who::Body(250, ASIDE),
        Who::Body(30, 0),
        Who::Body(110, 0),
        Who::Body(250, 0),
    ];
    for who in people {
        let (theirs, others) = answers(&photo(255, who, 0), 255, 255);
        assert!(theirs.iter().all(|p| p.treat_as_there()));
        assert!(count(&theirs, Seen::Somebody) * 10 > theirs.len() * 9);
        // The room round them stays judged: at most the body's own size of it is taken too.
        assert!(count(&others, Seen::Nobody) > 2400);
    }
    // A shirt as bright as the lit wall hides part of its own shadow and passes for the wall
    // there. From the side the rest of the shadow still tells that somebody is in the light.
    let (theirs, _) = answers(&photo(255, Who::Body(190, ASIDE), 0), 255, 255);
    assert!(count(&theirs, Seen::Somebody) > 150);
}

#[test]
fn a_shadow_too_faint_to_see_is_never_called_nobody() {
    let black = wall(0);
    for light in (0..=255).step_by(15).chain(30..=60) {
        let empty = wall(light);
        let observed = photo(light, Who::Shadow, 0);
        let (theirs, _) = answers(&observed, light, light);
        assert!(theirs.iter().all(|p| p.treat_as_there()), "light {light}");
        // Whatever the shadow finder alone sees is somebody here too.
        let found = shadow::outside(&observed, &empty, &empty, &settings());
        let room = EmptyRoom {
            dimmest: &empty,
            brightest: &empty,
            black: &black,
        };
        let all = judge(&observed, &room, &cells(), &settings());
        for (cell, seen) in cells().iter().zip(all) {
            if cell.is_some_and(|(x, y)| found.get(x, y) > 0) {
                assert_eq!(seen, Seen::Somebody);
            }
        }
    }
    // Under 8 % light the shadow finder alone says that the room is empty.
    let (dim, observed) = (wall(20), photo(20, Who::Shadow, 0));
    let found = shadow::outside(&observed, &dim, &dim, &settings());
    assert!(found.data.iter().all(|v| *v == 0));
    let (theirs, _) = answers(&observed, 20, 20);
    assert_eq!(count(&theirs, Seen::CannotTell(Why::TooDark)), theirs.len());
}

#[test]
fn a_room_a_little_brighter_than_its_scan_hides_no_shadow() {
    // Any more than this and the noise already puts parts of the empty wall a margin off.
    for brighter in [0, 7, 14] {
        for light in 30..=70 {
            let (theirs, _) = answers(&photo(light, Who::Shadow, brighter), light, light);
            let safe = theirs.iter().all(|p| p.treat_as_there());
            assert!(safe, "light {light}, room {brighter} brighter");
        }
    }
}

#[test]
fn a_picture_that_changes_too_much_to_tell_is_not_an_empty_one() {
    // A body as bright as something the wall may have shown.
    let (theirs, others) = answers(&photo(255, Who::Body(130, 0), 0), 100, 255);
    let changing = Seen::CannotTell(Why::Changing);
    assert_eq!(count(&theirs, changing), theirs.len());
    assert_eq!(count(&others, Seen::Nobody), 0);
    // The show cuts from black to white, and the picture may be from before the cut.
    let (theirs, others) = answers(&photo(0, Who::Shadow, 0), 0, 255);
    assert_eq!(count(&theirs, Seen::CannotTell(Why::TooDark)), theirs.len());
    assert_eq!(count(&others, Seen::Nobody), 0);
    // A small change is still judged.
    let (theirs, _) = answers(&photo(250, Who::Nobody, 0), 220, 255);
    assert_eq!(count(&theirs, Seen::Nobody), theirs.len());
}

#[test]
fn pictures_that_do_not_belong_together_and_no_places_are_not_an_empty_room() {
    let (lit, black, small) = (wall(255), wall(0), Gray::new(4, 4));
    let mut torn = lit.clone();
    torn.data.pop();
    for (observed, dimmest, brightest, black) in [
        (&small, &lit, &lit, &black),
        (&lit, &small, &lit, &black),
        (&lit, &lit, &small, &black),
        (&lit, &lit, &lit, &small),
        (&torn, &lit, &lit, &black),
    ] {
        let room = EmptyRoom {
            dimmest,
            brightest,
            black,
        };
        let all = judge(observed, &room, &cells(), &settings());
        assert_eq!(all, vec![Seen::CannotTell(Why::OutOfView); cells().len()]);
    }
    let room = EmptyRoom {
        dimmest: &lit,
        brightest: &lit,
        black: &black,
    };
    // A camera pixel outside the picture is one it does not see.
    let outside = [Some((CAM.0, 0)), Some((0, CAM.1))];
    let all = judge(&lit, &room, &outside, &settings());
    assert_eq!(all, [Seen::CannotTell(Why::OutOfView); 2]);
    assert!(somebody_may_be_there(&[]));
}
