use super::*;

/// An open hand from the front in millimetres, the wrist at nought: to the right, and up.
const OPEN: [(f64, f64); 21] = [
    (0.0, 0.0),
    (-25.0, 25.0),
    (-50.0, 50.0),
    (-60.0, 76.0),
    (-66.0, 100.0),
    (-25.0, 90.0),
    (-28.0, 135.0),
    (-30.0, 158.0),
    (-31.0, 178.0),
    (0.0, 92.0),
    (0.0, 142.0),
    (0.0, 168.0),
    (0.0, 190.0),
    (20.0, 87.0),
    (23.0, 133.0),
    (25.0, 158.0),
    (26.0, 178.0),
    (38.0, 78.0),
    (45.0, 114.0),
    (49.0, 133.0),
    (52.0, 150.0),
];
/// A camera's picture.
const HD: (u32, u32) = (1280, 720);
/// Seconds from one picture to the next at 30 a second.
const PICTURE: f64 = 1.0 / 30.0;

/// The open hand `tall` pixels high with its wrist at `(x, y)`.
fn hand(x: f64, y: f64, tall: f64, score: f64) -> HandPose {
    let size = tall / 190.0;
    HandPose {
        landmarks: OPEN.map(|(right, up)| Vec2::new(x + right * size, y - up * size)),
        handedness: 0.5,
        score,
        track: 0,
        carried: false,
    }
}

/// A room with hands in it, and what was asked about it.
#[derive(Default)]
struct Room {
    hands: Vec<HandPose>,
    /// Every palm is found twice.
    doubled: bool,
    looks: usize,
    reads: usize,
}

impl Room {
    fn with(hands: &[HandPose]) -> Self {
        Self {
            hands: hands.to_vec(),
            ..Self::default()
        }
    }
}

impl LookForHands for Room {
    /// A palm is found when it is at least 12 pixels large in the finder's 192.
    fn palms(&mut self, cut: &Cut) -> Vec<Palm> {
        self.looks += 1;
        let times = if self.doubled { 2 } else { 1 };
        let palms = self.hands.iter().map(Palm::of);
        palms
            .filter(|p| cut.holds(p.centre) && p.size[0].max(p.size[1]) / cut.side >= 12.0 / 192.0)
            .flat_map(|p| std::iter::repeat_n(p, times))
            .collect()
    }

    /// The hand nearest to the middle of the cut-out.
    fn points(&mut self, cut: &Cut) -> Option<HandPose> {
        self.reads += 1;
        let off = |h: &HandPose| Cut::points(&h.landmarks).map_or(f32::MAX, |c| c.apart(cut));
        let near = self.hands.iter().min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(near) <= cut.side / 2.0).then_some(*near)
    }
}

fn wrist(hand: &HandPose) -> f64 {
    hand.landmarks[0].x
}

#[test]
fn a_cut_from_the_last_points_is_the_palm_finders_for_the_same_hand() {
    let upright = hand(600.0, 400.0, 190.0, 0.9);
    let palm = Cut::hand(&Palm::of(&upright)).unwrap_or_else(|| panic!("a palm"));
    let next = Cut::points(&upright.landmarks).unwrap_or_else(|| panic!("a hand"));
    // Three palms of 92 pixels, and twice a hand of 142 to the fingers' middle joints.
    assert!((palm.side - 276.0).abs() < 0.1, "{palm:?}");
    assert!((next.side - 284.0).abs() < 0.5, "{next:?}");
    assert!(next.apart(&palm) < 4.0, "{next:?} {palm:?}");
    assert!((next.down[1] - 1.0).abs() < 0.001, "upright: {next:?}");
    assert!(next.shared(&palm) > 0.9);

    // Fingers to the right: the cut-out turns with the hand.
    let mut turned = upright;
    for p in &mut turned.landmarks {
        *p = Vec2::new(600.0 + (400.0 - p.y), 400.0 + (p.x - 600.0));
    }
    let next = Cut::points(&turned.landmarks).unwrap_or_else(|| panic!("a hand"));
    assert!((next.down[0] + 1.0).abs() < 0.001, "{next:?}");
    assert!((next.side - 284.0).abs() < 0.5 && next.centre[0] > 680.0);

    let mut broken = upright;
    broken.landmarks[7] = Vec2::new(f64::NAN, 0.0);
    assert!(Cut::points(&broken.landmarks).is_none());
    assert!(Cut::points(&[Vec2::new(5.0, 5.0); 21]).is_none());
}

#[test]
fn two_people_crossing_keep_their_numbers() {
    let mut follower = Follower::new();
    let mut numbers = None;
    for k in 0..34u32 {
        let by = f64::from(k) * 20.0;
        let mut room = Room::with(&[
            hand(300.0 + by, 500.0, 190.0, 0.9),
            hand(980.0 - by, 500.0, 190.0, 0.8),
        ]);
        let seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
        assert_eq!(seen.len(), 2, "picture {k}");
        let now = (seen[0].track, seen[1].track);
        assert_ne!(now.0, now.1);
        assert_eq!(*numbers.get_or_insert(now), now, "picture {k}");
        // The main hand is never given up for the one that passes it.
        assert!(!seen[0].carried, "picture {k}");
        assert!((wrist(&seen[0]) - (300.0 + by)).abs() < 0.01, "picture {k}");
        if !(15..=19).contains(&k) {
            assert!(!seen[1].carried, "picture {k}");
            assert!((wrist(&seen[1]) - (980.0 - by)).abs() < 0.01, "picture {k}");
        }
    }
}

#[test]
fn a_hand_missed_for_a_moment_is_the_same_and_after_longer_another() {
    let there = hand(640.0, 500.0, 190.0, 0.9);
    let mut follower = Follower::new();
    let first = follower.follow(&mut Room::with(&[there]), HD, 0.0);
    assert_eq!(first.len(), 1);
    assert!(first[0].track > 0 && !first[0].carried);
    for t in [0.1, 0.2] {
        let missed = follower.follow(&mut Room::default(), HD, t);
        assert_eq!(missed.len(), 1);
        assert!(missed[0].carried);
        assert_eq!(missed[0].track, first[0].track);
        assert_eq!(missed[0].landmarks, there.landmarks, "where it was seen");
    }
    // Back after 0.3 s, a hand's width to the side: too far for the cut-out, near enough to
    // look for.
    let back = follower.follow(&mut Room::with(&[hand(800.0, 500.0, 190.0, 0.9)]), HD, 0.3);
    assert_eq!(back.len(), 1);
    assert_eq!((back[0].track, back[0].carried), (first[0].track, false));

    for t in [0.4, 0.5, 0.6] {
        assert_eq!(follower.follow(&mut Room::default(), HD, t).len(), 1);
    }
    assert!(follower.follow(&mut Room::default(), HD, 0.7).is_empty());
    // A lost hand's place is looked at every other picture, so it is found within two.
    let mut new = Vec::new();
    for t in [0.8, 0.9] {
        new = follower.follow(&mut Room::with(&[hand(800.0, 500.0, 190.0, 0.9)]), HD, t);
        if !new.is_empty() {
            break;
        }
    }
    assert_eq!(new.len(), 1);
    assert_ne!(new[0].track, first[0].track);
}

#[test]
fn the_main_hand_stays_main_when_another_looks_surer() {
    let mut follower = Follower::new();
    let main = hand(400.0, 500.0, 190.0, 0.6);
    follower.notice(&wall(&[]));
    let first = follower.follow(&mut Room::with(&[main]), HD, 0.0);
    let mut room = Room::with(&[hand(900.0, 500.0, 190.0, 0.99), main]);
    let mut seen = Vec::new();
    for k in 1..=15u32 {
        follower.notice(&wall(&[(900, 470)]));
        seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
        assert_eq!(seen[0].track, first[0].track, "picture {k}");
        assert!((wrist(&seen[0]) - 400.0).abs() < 0.01);
    }
    assert_eq!(seen.len(), 2, "the other is found within half a second");
    // Missed for a picture, it is still the main hand; the other does not step in.
    room.hands.pop();
    let seen = follower.follow(&mut room, HD, 16.0 * PICTURE);
    assert_eq!((seen[0].track, seen[0].carried), (first[0].track, true));
    assert!(!seen[1].carried);
}

#[test]
fn a_hand_lost_at_the_edge_comes_back() {
    let mut follower = Follower::new();
    let mut t = 0.0;
    let mut number = 0;
    for k in 0..5u32 {
        let out = hand(1080.0 + f64::from(k) * 40.0, 500.0, 190.0, 0.9);
        t = f64::from(k) / 15.0;
        number = follower.follow(&mut Room::with(&[out]), HD, t)[0].track;
    }
    for _ in 0..3 {
        t += 1.0 / 15.0;
        assert!(follower.follow(&mut Room::default(), HD, t)[0].carried);
    }
    let edge = hand(1240.0, 500.0, 190.0, 0.9);
    t += 1.0 / 15.0;
    let seen = follower.follow(&mut Room::with(&[edge]), HD, t);
    assert_eq!((seen[0].track, seen[0].carried), (number, false));
    // Gone for a second, it is found again as a new hand.
    for _ in 0..15 {
        t += 1.0 / 15.0;
        follower.follow(&mut Room::default(), HD, t);
    }
    let seen = follower.follow(&mut Room::with(&[edge]), HD, t + 1.0 / 15.0);
    assert_eq!(seen.len(), 1);
    assert_ne!(seen[0].track, number);
}

/// A picture of a bare wall with something at each of `places`, 40 pixels wide and tall.
fn wall(places: &[(u32, u32)]) -> Rgba {
    Rgba::from_fn(HD.0, HD.1, |x, y| {
        let on = |(px, py): &(u32, u32)| x.abs_diff(*px) < 20 && y.abs_diff(*py) < 20;
        if places.iter().any(on) {
            [200, 160, 140, 255]
        } else {
            [60, 60, 60, 255]
        }
    })
}

#[test]
fn a_hand_across_the_room_is_found_and_no_picture_costs_more_than_one_look() {
    // 60 pixels tall: too small for the whole picture, large enough for a third of it.
    for (x, y) in [(200.0, 300.0), (640.0, 650.0), (1100.0, 200.0)] {
        let mut room = Room::with(&[hand(x, y, 60.0, 0.9)]);
        let whole = room.palms(&Cut::whole(HD));
        assert!(whole.is_empty(), "too far for the whole picture");
        let mut follower = Follower::new();
        let mut found = None;
        for k in 0..9u32 {
            (room.looks, room.reads) = (0, 0);
            let seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
            assert!(room.looks <= 1 && room.reads <= 2, "picture {k}");
            found = found.or(seen.first().map(|h| h.track));
        }
        assert!(found.is_some(), "a hand at {x}, {y}");
    }
}

#[test]
fn a_hand_that_is_held_is_not_slowed_by_looking_for_another() {
    let two = [
        hand(300.0, 500.0, 190.0, 0.9),
        hand(900.0, 500.0, 190.0, 0.9),
    ];
    // Two hands cost two readings a picture and no looking at all; one costs one, and five looks
    // a second however much moves.
    for (count, most) in [(2, 0), (1, 5)] {
        let mut follower = Follower::new();
        let mut room = Room::with(&two[..count]);
        assert_eq!(follower.follow(&mut room, HD, 0.0).len(), count);
        (room.looks, room.reads) = (0, 0);
        for k in 1..=30u32 {
            follower.notice(&wall(&[(100 + k * 30, 100)]));
            let seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
            assert_eq!(seen.len(), count);
        }
        assert!(room.looks <= most, "{} looks", room.looks);
        assert_eq!(room.reads, 30 * count);
    }
}

#[test]
fn the_piece_where_something_moved_is_looked_at_first() {
    let mut follower = Follower::new();
    for k in 0..4u32 {
        follower.notice(&wall(&[]));
        follower.follow(&mut Room::default(), HD, f64::from(k) * PICTURE);
    }
    let mut room = Room::with(&[hand(1100.0, 200.0, 60.0, 0.9)]);
    follower.notice(&wall(&[(1100, 170)]));
    let seen = follower.follow(&mut room, HD, 4.0 * PICTURE);
    assert_eq!((seen.len(), room.looks), (1, 1));
}

#[test]
fn a_hand_that_is_lost_is_looked_for_where_it_was() {
    // 60 pixels tall and nothing in the picture says where: only its last place does.
    let there = hand(1100.0, 200.0, 60.0, 0.9);
    let mut follower = Follower::new();
    let mut t = 0.0;
    while follower.follow(&mut Room::with(&[there]), HD, t).is_empty() {
        t += PICTURE;
        assert!(t < 1.0);
    }
    for gone in [0.5, 1.5] {
        for _ in 0..(gone / PICTURE) as u32 {
            t += PICTURE;
            follower.follow(&mut Room::default(), HD, t);
        }
        // Two pictures at the most, though the pieces are nine.
        let back = (0..2).any(|_| {
            t += PICTURE;
            let seen = follower.follow(&mut Room::with(&[there]), HD, t);
            seen.iter().any(|h| !h.carried)
        });
        assert!(back, "gone for {gone} s");
    }
}

#[test]
fn one_hand_in_two_pieces_is_one_hand() {
    // Where four pieces of the picture overlap.
    let mut room = Room::with(&[hand(500.0, 380.0, 60.0, 0.9)]);
    room.doubled = true;
    let mut follower = Follower::new();
    let mut numbers = Vec::new();
    for k in 0..90u32 {
        let seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
        assert!(seen.len() <= 1, "picture {k}");
        numbers.extend(seen.first().map(|h| h.track));
    }
    numbers.dedup();
    assert_eq!(numbers.len(), 1, "{numbers:?}");
}

#[test]
fn a_still_room_is_looked_through_slowly_and_one_that_stirs_is_not() {
    let mut follower = Follower::new();
    let looks = |follower: &mut Follower, from: u32, moving: bool| {
        let mut room = Room::default();
        for k in from..from + 60 {
            let x = if moving { 100 + (k % 20) * 40 } else { 100 };
            follower.notice(&wall(&[(x, 100)]));
            follower.follow(&mut room, HD, f64::from(k) * PICTURE);
        }
        room.looks
    };
    assert_eq!(looks(&mut follower, 0, true), 60, "one in every picture");
    looks(&mut follower, 60, false);
    looks(&mut follower, 120, false);
    // Two seconds, five looks in each.
    let quiet = looks(&mut follower, 180, false);
    assert!((8..=11).contains(&quiet), "{quiet}");
    assert_eq!(looks(&mut follower, 240, true), 60, "at once again");
}

#[test]
fn a_palm_too_small_to_read_is_told_of() {
    struct Far;
    impl LookForHands for Far {
        fn palms(&mut self, _: &Cut) -> Vec<Palm> {
            vec![Palm::of(&hand(640.0, 400.0, 30.0, 0.6))]
        }
        fn points(&mut self, _: &Cut) -> Option<HandPose> {
            None
        }
    }
    let mut follower = Follower::new();
    assert_eq!(follower.glimpse(), None);
    assert!(follower.follow(&mut Far, HD, 0.0).is_empty());
    // From the wrist to the middle knuckle: 92 of 190.
    let long = follower.glimpse().unwrap_or_default();
    assert!((long - 30.0 * 92.0 / 190.0).abs() < 0.1, "{long}");
    for k in 1..=40u32 {
        follower.follow(&mut Room::default(), HD, f64::from(k) * PICTURE);
    }
    assert_eq!(follower.glimpse(), None, "a second later it is over");
}

#[test]
fn another_camera_starts_afresh_and_one_hand_is_followed_once() {
    let mut room = Room::with(&[hand(640.0, 500.0, 190.0, 0.9)]);
    room.doubled = true;
    let mut follower = Follower::new();
    let mut numbers = Vec::new();
    let mut look = |follower: &mut Follower, size: (u32, u32), t: f64| {
        let seen = follower.follow(&mut room, size, t);
        assert_eq!(seen.len(), 1, "one hand, however many palms");
        numbers.push(seen[0].track);
    };
    look(&mut follower, HD, 0.0);
    look(&mut follower, HD, PICTURE);
    follower.reset();
    look(&mut follower, HD, 2.0 * PICTURE);
    // A picture of another size is another camera's too, and so is one after a long silence.
    look(&mut follower, (1280, 960), 3.0 * PICTURE);
    look(&mut follower, (1280, 960), 5.0);
    assert_eq!(numbers[0], numbers[1]);
    numbers.dedup();
    assert_eq!(numbers.len(), 4, "{numbers:?}");
    let mut once = numbers.clone();
    once.sort_unstable();
    once.dedup();
    assert_eq!(once.len(), 4, "no number is given twice");
}
