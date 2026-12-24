//! The lamps standing in the room: where each sits in an effect's picture, what its light bar
//! shows and whether its trigger was just pulled. Any effect may be given none, one or many.
//!
//! [`Lamps`] is plain `Copy` data of a fixed size, so handing it to every effect each frame
//! allocates nothing. [`MAX_LAMPS`] of them fit in one picture; that many controllers is more
//! than one Bluetooth radio carries.

use std::ops::Deref;

/// The most lamps one picture answers to.
pub const MAX_LAMPS: usize = 16;

/// One lamp in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lamp {
    /// Which lamp it is, from 0: what [`super::RoomArcs::take_strikes`] names it by.
    pub number: u8,
    /// Where it stands, in the frame's pixels.
    pub pos: [f32; 2],
    /// The colour of its light bar, 0 to 1.
    pub rgb: [f32; 3],
    /// Its trigger was pulled: 1 the moment it is, dying away after.
    pub trigger: f32,
    /// How far its trigger is held down, 0 to 1.
    pub held: f32,
    /// How hard it is being shaken, 0 to 1.
    pub shake: f32,
}

/// The lamps in one picture.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Lamps {
    list: [Lamp; MAX_LAMPS],
    len: usize,
}

impl Deref for Lamps {
    type Target = [Lamp];

    fn deref(&self) -> &[Lamp] {
        &self.list[..self.len]
    }
}

impl FromIterator<Lamp> for Lamps {
    /// Keeps the first [`MAX_LAMPS`] whose place is a number.
    fn from_iter<I: IntoIterator<Item = Lamp>>(lamps: I) -> Self {
        let mut out = Self::default();
        let real = |l: &Lamp| l.pos.iter().all(|v| v.is_finite());
        for lamp in lamps.into_iter().filter(real).take(MAX_LAMPS) {
            out.list[out.len] = lamp;
            out.len += 1;
        }
        out
    }
}

impl Lamps {
    /// One lamp at `pos` whose light bar shows `rgb`.
    #[must_use]
    pub fn one(pos: [f32; 2], rgb: [f32; 3]) -> Self {
        Self::from_iter([Lamp {
            pos,
            rgb,
            ..Lamp::default()
        }])
    }

    /// Those somewhere in a frame of `w` by `h`.
    #[must_use]
    pub fn within(&self, w: u32, h: u32) -> Self {
        let inside = |l: &&Lamp| {
            l.pos[0] >= 0.0 && l.pos[1] >= 0.0 && l.pos[0] < w as f32 && l.pos[1] < h as f32
        };
        self.iter().filter(inside).copied().collect()
    }

    /// The one nearest `p`.
    #[must_use]
    pub fn nearest(&self, p: [f32; 2]) -> Option<&Lamp> {
        let far = |l: &Lamp| (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]);
        self.iter().min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// Whose turn it is: the one whose trigger was pulled hardest just now, else one after
    /// another, `turn` counting up.
    #[must_use]
    pub fn whose_turn(&self, turn: usize) -> Option<&Lamp> {
        let pulled = self
            .iter()
            .filter(|l| l.trigger > 0.5)
            .max_by(|a, b| a.trigger.total_cmp(&b.trigger));
        pulled.or_else(|| self.get(turn % self.len.max(1)))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn at(number: u8, x: f32) -> Lamp {
        Lamp {
            number,
            pos: [x, 5.0],
            ..Lamp::default()
        }
    }

    #[test]
    fn many_lamps_are_kept_and_a_broken_place_is_left_out() {
        let lamps: Lamps = (0..40).map(|i| at(i, f32::from(i))).collect();
        assert_eq!(lamps.len(), MAX_LAMPS);
        let odd: Lamps = [at(0, f32::NAN), at(1, 3.0)].into_iter().collect();
        assert_eq!((odd.len(), odd[0].number), (1, 1));
        assert_eq!(lamps.within(4, 10).len(), 4);
        assert!(lamps.within(40, 5).is_empty());
        assert_eq!(lamps.nearest([7.4, 0.0]).unwrap().number, 7);
        assert!(Lamps::default().nearest([0.0; 2]).is_none());
        assert_eq!(Lamps::one([1.0, 2.0], [1.0; 3])[0].rgb, [1.0; 3]);
    }

    #[test]
    fn lamps_take_turns_and_a_pulled_trigger_jumps_the_queue() {
        let mut list = [at(0, 1.0), at(1, 2.0), at(2, 3.0)];
        let lamps: Lamps = list.into_iter().collect();
        let turns: Vec<u8> = (0..4)
            .map(|t| lamps.whose_turn(t).unwrap().number)
            .collect();
        assert_eq!(turns, [0, 1, 2, 0]);
        list[1].trigger = 0.9;
        let lamps: Lamps = list.into_iter().collect();
        assert!((0..4).all(|t| lamps.whose_turn(t).unwrap().number == 1));
        assert!(Lamps::default().whose_turn(3).is_none());
    }
}
