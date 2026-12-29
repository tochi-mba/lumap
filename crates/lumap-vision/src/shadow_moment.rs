//! What somebody's shadow was at one moment, and how well it filled a shape.
//!
//! A game that judges a pose judges one moment, the end of its count. The camera shows that
//! moment late, by anything from nothing to a second and a half, so the newest picture is the
//! wrong one. [`ShadowMemory`] keeps the last two seconds of shadow masks by when each picture
//! was *taken*, and answers for a moment once the camera has got that far: a late camera costs
//! the player a wait, never the round. [`fit`] then says how much of the shape that shadow
//! filled and how much of it spilled over.
//!
//! The masks live in memory only. They are forgotten as newer pictures come in ([`KEEP_SECS`]);
//! when no more come, the caller has to say [`ShadowMemory::clear`].

use crate::Gray;
use std::collections::VecDeque;
use std::sync::Arc;

/// Seconds of shadows kept, counted back from when the newest picture was taken.
pub const KEEP_SECS: f64 = 2.0;
/// How far from the asked moment, in seconds, a picture may have been taken and still answer
/// for it: a camera at ten pictures a second may lose two and still be judged.
const NEAR_SECS: f64 = 0.15;

/// What [`ShadowMemory::at`] knows of a moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Moment {
    /// The camera has not got that far yet: ask again when the next picture is in.
    NotYet,
    /// No picture was taken near that moment, or it is forgotten by now.
    Missed,
    /// The shadow then (`255` in it, `0` elsewhere).
    Seen(Arc<Gray>),
}

/// The last [`KEEP_SECS`] seconds of one projector's shadow masks.
#[derive(Debug, Clone, Default)]
pub struct ShadowMemory {
    /// When each picture was taken, in seconds, and its mask; oldest first.
    masks: VecDeque<(f64, Arc<Gray>)>,
}

impl ShadowMemory {
    /// Remembers `mask`, from the camera picture taken at `taken` seconds (when the camera
    /// took it, not when it arrived), and forgets what is too old. When the clock steps back
    /// (for example after a fresh delay estimate or a restarted stream), only pictures dated
    /// at or after `taken` are dropped so earlier frames remain usable.
    pub fn push(&mut self, taken: f64, mask: Arc<Gray>) {
        if !taken.is_finite() {
            return;
        }
        while self
            .masks
            .back()
            .is_some_and(|(newest, _)| *newest >= taken)
        {
            self.masks.pop_back();
        }
        self.masks.push_back((taken, mask));
        while self
            .masks
            .front()
            .is_some_and(|(oldest, _)| taken - *oldest > KEEP_SECS)
        {
            self.masks.pop_front();
        }
    }

    /// Forgets every shadow: the game ended, or its camera stopped.
    pub fn clear(&mut self) {
        self.masks.clear();
    }

    /// The shadow at `moment`, in seconds on the clock of [`Self::push`]: the one of the picture
    /// taken nearest to it.
    #[must_use]
    pub fn at(&self, moment: f64) -> Moment {
        if self.masks.back().is_none_or(|(newest, _)| *newest < moment) {
            return Moment::NotYet;
        }
        self.masks
            .iter()
            .map(|(taken, mask)| ((taken - moment).abs(), mask))
            .filter(|(off, _)| *off <= NEAR_SECS)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or(Moment::Missed, |(_, mask)| Moment::Seen(Arc::clone(mask)))
    }
}

/// How a shadow fits a shape. Both numbers are shares of the shape's own area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// How much of the shape is in shadow, `0..=1`.
    pub filled: f64,
    /// How much shadow lies outside the shape; above 1 when more spills over than the shape
    /// is big.
    pub spilled: f64,
}

impl Fit {
    /// The score, 0 to 100: what is filled less what spills over.
    #[must_use]
    pub fn score(&self) -> u8 {
        ((self.filled - self.spilled) * 100.0)
            .round()
            .clamp(0.0, 100.0) as u8
    }
}

/// How `shadow` fits `shape`, two masks of the same projector pixels (see
/// [`crate::shadow::to_projector`] and [`crate::room_fields::Distance::polygon_mask`]). `None`
/// when their sizes differ or the shape is empty.
#[must_use]
pub fn fit(shadow: &Gray, shape: &Gray) -> Option<Fit> {
    if (shadow.width, shadow.height) != (shape.width, shape.height)
        || !shadow.is_consistent()
        || !shape.is_consistent()
    {
        return None;
    }
    let (mut area, mut filled, mut spilled) = (0_u32, 0_u32, 0_u32);
    for (&dark, &inside) in shadow.data.iter().zip(&shape.data) {
        match (inside > 0, dark > 0) {
            (true, true) => {
                area += 1;
                filled += 1;
            }
            (true, false) => area += 1,
            (false, true) => spilled += 1,
            (false, false) => {}
        }
    }
    (area > 0).then(|| Fit {
        filled: f64::from(filled) / f64::from(area),
        spilled: f64::from(spilled) / f64::from(area),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::room_fields::Distance;
    use crate::shadow::{expected, mask, to_projector, ShadowSettings};
    use lumap_core::geom::Vec2;

    /// The projector's frame. The camera sees all of it, twice as fine.
    const FRAME: (u32, u32) = (80, 60);

    /// Somebody with their arms out.
    const ARMS_OUT: &[(u32, u32)] = &[
        (36, 15),
        (44, 15),
        (44, 20),
        (60, 20),
        (60, 28),
        (44, 28),
        (44, 55),
        (36, 55),
        (36, 28),
        (20, 28),
        (20, 20),
        (36, 20),
    ];
    /// The same person with their arms down.
    const ARMS_DOWN: &[(u32, u32)] = &[(36, 15), (44, 15), (44, 55), (36, 55)];
    /// Somebody crouching.
    const CROUCH: &[(u32, u32)] = &[(30, 35), (50, 35), (50, 55), (30, 55)];

    /// The mask of `corners`, given in the frame's pixels.
    fn shape(corners: &[(u32, u32)]) -> Gray {
        let (w, h) = FRAME;
        let corners: Vec<[f32; 2]> = corners
            .iter()
            .map(|&(x, y)| [x as f32 / w as f32, y as f32 / h as f32])
            .collect();
        Distance::polygon_mask(w, h, &corners)
    }

    /// The shadow mask, in the frame's pixels, found in a camera picture of a softly lit wall
    /// with `body` standing in the light.
    fn shadow_of(body: &Gray) -> Arc<Gray> {
        let (w, h) = (FRAME.0 * 2, FRAME.1 * 2);
        let white = Gray::from_fn(w, h, |_, _| 200);
        let black = Gray::from_fn(w, h, |_, _| 20);
        let soft = Gray::from_fn(w, h, |_, _| 180);
        let wall = expected(&white, &black, &soft);
        let seen = Gray::from_fn(w, h, |x, y| {
            if body.get(x / 2, y / 2) > 0 {
                black.get(x, y)
            } else {
                wall.get(x, y)
            }
        });
        let found = mask(&seen, &wall, &ShadowSettings::default());
        Arc::new(to_projector(&found, FRAME.0, FRAME.1, &|p| {
            Some(Vec2::new(p.x * 2.0, p.y * 2.0))
        }))
    }

    /// Plays one count to 3.0 s in front of a camera `delay` seconds late: the player crouches,
    /// makes `pose` from 2.7 s to 3.3 s, and crouches again. Gives the score against
    /// [`ARMS_OUT`], and how long after the count it came.
    fn play(pose: &[(u32, u32)], delay: f64) -> (u8, f64) {
        let wanted = shape(ARMS_OUT);
        let (posed, crouched) = (shadow_of(&shape(pose)), shadow_of(&shape(CROUCH)));
        let mut memory = ShadowMemory::default();
        for k in 0..=120 {
            let now = f64::from(k) * 0.05;
            let taken = now - delay;
            let there = if (2.7..=3.3).contains(&taken) {
                &posed
            } else {
                &crouched
            };
            memory.push(taken, Arc::clone(there));
            match memory.at(3.0) {
                Moment::NotYet => {}
                Moment::Missed => panic!("{delay} s late: the moment was missed at {now:.2}"),
                Moment::Seen(shadow) => return (fit(&shadow, &wanted).unwrap().score(), now - 3.0),
            }
        }
        panic!("{delay} s late: never answered");
    }

    #[test]
    fn the_right_pose_scores_in_full_however_late_the_camera_is() {
        for delay in [0.0, 0.3, 1.5] {
            let (score, waited) = play(ARMS_OUT, delay);
            assert_eq!(score, 100, "{delay} s late");
            assert!(
                (delay - 0.01..=delay + 0.06).contains(&waited),
                "{delay} s late: answered {waited:.2} s after the count"
            );
            assert!(play(CROUCH, delay).0 < 20, "{delay} s late, wrong pose");
        }
    }

    #[test]
    fn what_is_missing_and_what_spills_over_both_cost() {
        let wanted = shape(ARMS_OUT);
        // The body without its arms is 320 of the shape's 576 pixels.
        let down = fit(&shape(ARMS_DOWN), &wanted).unwrap();
        assert_eq!(down.score(), 56);
        assert!(down.spilled.abs() < 1e-9, "{down:?}");
        // Darkening the whole wall fills the shape, and wins nothing.
        let all = fit(&Gray::from_fn(80, 60, |_, _| 255), &wanted).unwrap();
        assert!((all.filled - 1.0).abs() < 1e-9 && all.spilled > 1.0);
        assert_eq!(all.score(), 0);
        // Nobody there.
        assert_eq!(fit(&Gray::new(80, 60), &wanted).unwrap().score(), 0);
        // Nothing to compare.
        assert_eq!(fit(&wanted, &Gray::new(80, 60)), None);
        assert_eq!(fit(&Gray::new(40, 30), &wanted), None);
    }

    #[test]
    fn a_moment_the_camera_skipped_is_missed_and_not_guessed() {
        let shadow = Arc::new(shape(CROUCH));
        let mut memory = ShadowMemory::default();
        assert_eq!(memory.at(0.0), Moment::NotYet, "no picture at all yet");
        memory.push(0.5, Arc::clone(&shadow));
        assert_eq!(memory.at(1.0), Moment::NotYet);
        memory.push(1.6, Arc::clone(&shadow));
        assert_eq!(memory.at(1.0), Moment::Missed);
        assert_eq!(memory.at(1.5), Moment::Seen(shadow));
    }

    #[test]
    fn shadows_are_gone_after_two_seconds_and_when_told() {
        let first = Arc::new(shape(CROUCH));
        let kept = Arc::downgrade(&first);
        let mut memory = ShadowMemory::default();
        memory.push(1.0, first);
        memory.push(2.9, Arc::new(shape(ARMS_OUT)));
        assert!(kept.upgrade().is_some());
        memory.push(3.1, Arc::new(shape(ARMS_OUT)));
        assert!(kept.upgrade().is_none(), "nothing holds the old picture");
        assert_eq!(memory.at(1.0), Moment::Missed);
        memory.clear();
        assert_eq!(memory.at(3.0), Moment::NotYet);
        // A clock that starts again does not leave the old evening's shadows behind.
        memory.push(9.0, Arc::new(shape(ARMS_OUT)));
        memory.push(0.2, Arc::new(shape(CROUCH)));
        assert_eq!(memory.at(9.0), Moment::NotYet);
        // A small backward step (delay estimate growing) drops only newer frames.
        let earlier = Arc::new(shape(ARMS_OUT));
        memory.push(1.0, Arc::clone(&earlier));
        memory.push(1.2, Arc::new(shape(CROUCH)));
        memory.push(1.15, Arc::new(shape(ARMS_DOWN)));
        assert_eq!(memory.at(1.0), Moment::Seen(earlier));
        assert_eq!(memory.at(1.2), Moment::NotYet);
    }
}
