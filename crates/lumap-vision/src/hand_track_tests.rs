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
    let new = follower.follow(&mut Room::with(&[hand(800.0, 500.0, 190.0, 0.9)]), HD, 0.8);
    assert_eq!(new.len(), 1);
    assert_ne!(new[0].track, first[0].track);
}

#[test]
fn the_main_hand_stays_main_when_another_looks_surer() {
    let mut follower = Follower::new();
    let main = hand(400.0, 500.0, 190.0, 0.6);
    let first = follower.follow(&mut Room::with(&[main]), HD, 0.0);
    let mut room = Room::with(&[hand(900.0, 500.0, 190.0, 0.99), main]);
    let mut seen = Vec::new();
    for k in 1..=4u32 {
        seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
        assert_eq!(seen[0].track, first[0].track, "picture {k}");
        assert!((wrist(&seen[0]) - 400.0).abs() < 0.01);
    }
    assert_eq!(seen.len(), 2, "the other is found within a few pictures");
    // Missed for a picture, it is still the main hand; the other does not step in.
    room.hands.pop();
    let seen = follower.follow(&mut room, HD, 5.0 * PICTURE);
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

#[test]
fn a_hand_across_the_room_is_found_in_pieces_and_the_looking_is_bounded() {
    // 60 pixels tall: too small for the whole picture, large enough for a third of it.
    for (x, y) in [(200.0, 300.0), (640.0, 650.0), (1100.0, 200.0)] {
        let mut room = Room::with(&[hand(x, y, 60.0, 0.9)]);
        let whole = room.palms(&Cut::whole(HD));
        assert!(whole.is_empty(), "too far for the whole picture");
        let mut follower = Follower::new();
        let mut found = None;
        for k in 0..4u32 {
            (room.looks, room.reads) = (0, 0);
            let seen = follower.follow(&mut room, HD, f64::from(k) * PICTURE);
            assert!(room.looks <= 3 && room.reads <= 2, "picture {k}");
            found = found.or(seen.first().map(|h| h.track));
        }
        assert!(found.is_some(), "a hand at {x}, {y}");
    }
    // Two hands followed cost two readings and no looking at all, one costs one of each.
    let two = [
        hand(300.0, 500.0, 190.0, 0.9),
        hand(900.0, 500.0, 190.0, 0.9),
    ];
    for (count, looks) in [(2, 0), (1, 1)] {
        let mut follower = Follower::new();
        let mut room = Room::with(&two[..count]);
        assert_eq!(follower.follow(&mut room, HD, 0.0).len(), count);
        (room.looks, room.reads) = (0, 0);
        assert_eq!(follower.follow(&mut room, HD, PICTURE).len(), count);
        assert_eq!((room.looks, room.reads), (looks, count));
    }
}

#[test]
fn the_piece_where_something_moved_is_looked_at_first() {
    let still = Rgba::from_fn(HD.0, HD.1, |_, _| [60, 60, 60, 255]);
    let stirred = Rgba::from_fn(HD.0, HD.1, |x, y| {
        if (1060..1140).contains(&x) && (140..200).contains(&y) {
            [200, 160, 140, 255]
        } else {
            [60, 60, 60, 255]
        }
    });
    let mut follower = Follower::new();
    follower.follow(&mut Room::default(), HD, 0.0);
    follower.notice(&still);
    follower.follow(&mut Room::default(), HD, PICTURE);
    follower.notice(&stirred);
    let mut room = Room::with(&[hand(1100.0, 200.0, 60.0, 0.9)]);
    let seen = follower.follow(&mut room, HD, 2.0 * PICTURE);
    assert_eq!(seen.len(), 1);
    assert_eq!(room.looks, 2, "the whole picture, then that piece");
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

#[test]
fn a_small_picture_has_no_pieces_and_a_wide_one_is_covered() {
    assert!(pieces((160, 90)).is_empty());
    let hd = pieces(HD);
    assert_eq!(hd.len(), 8);
    for p in [[1.0, 1.0], [1279.0, 719.0], [640.0, 360.0], [430.0, 300.0]] {
        assert!(hd.iter().any(|piece| piece.cut.holds(p)), "{p:?}");
    }
}
