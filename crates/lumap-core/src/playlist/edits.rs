//! Taking shows out of a setlist and moving them while it runs.
//!
//! One rule keeps a running setlist from skipping a show or playing one twice: **nothing moves
//! past the show that is on**. What has been stays above it and what is still to come stays
//! below it, so the place the setlist has reached is never in doubt. A show taken out while it
//! is on plays on to its end, and the one that stood after it comes next.

use super::{PlaylistPhase, PlaylistRunner};

/// Why the first show does not go earlier.
pub const FIRST_ALREADY: &str = "It is the first show already.";
/// Why the last show does not go later.
pub const LAST_ALREADY: &str = "It is the last show already.";
/// Why the show that is on is not moved.
pub const IS_ON: &str = "This show is on. Shows move above it or below it, never past it.";
/// Why a show is not moved past the one that is on, or past the place the setlist has reached.
pub const PAST_THE_ONE_ON: &str =
    "The setlist has got to here. A show moved past this place would be skipped or played twice.";

impl PlaylistRunner {
    /// Why the show at `index` cannot be moved one place now (`later`: down the list), in words
    /// for the screen; `None` when it can.
    #[must_use]
    pub fn move_blocked(&self, index: usize, later: bool) -> Option<&'static str> {
        let above = if later {
            index
        } else {
            let Some(above) = index.checked_sub(1) else {
                return Some(FIRST_ALREADY);
            };
            above
        };
        // The two shows that would change places are `above` and the one after it.
        let below = above + 1;
        if below >= self.playlist.entries.len() {
            return Some(LAST_ALREADY);
        }
        match self.phase {
            PlaylistPhase::Idle | PlaylistPhase::Finished => None,
            PlaylistPhase::Playing { index: on } if on == index => Some(IS_ON),
            PlaylistPhase::Playing { index: on } => {
                (on == above || on == below).then_some(PAST_THE_ONE_ON)
            }
            PlaylistPhase::Countdown { index: next, .. }
            | PlaylistPhase::Gap {
                next_index: next, ..
            }
            | PlaylistPhase::PlayingRemoved {
                next_index: next, ..
            } => (next == below).then_some(PAST_THE_ONE_ON),
        }
    }

    /// Moves the show at `index` one place earlier. False when [`Self::move_blocked`] says why
    /// not.
    pub fn move_up(&mut self, index: usize) -> bool {
        if self.move_blocked(index, false).is_some() || !self.playlist.move_up(index) {
            return false;
        }
        self.another_show_at(index - 1);
        true
    }

    /// Moves the show at `index` one place later. False when [`Self::move_blocked`] says why
    /// not.
    pub fn move_down(&mut self, index: usize) -> bool {
        if self.move_blocked(index, true).is_some() || !self.playlist.move_down(index) {
            return false;
        }
        self.another_show_at(index);
        true
    }

    /// Takes the show at `index` off the list. The place the setlist has reached goes with its
    /// show; one that is on plays on to its end. False when there is no such show.
    pub fn remove(&mut self, index: usize) -> bool {
        let gap_seconds = self
            .playlist
            .entries
            .get(index)
            .map_or(0.0, |e| e.gap_seconds.max(0.0));
        if !self.playlist.remove_entry(index) {
            return false;
        }
        if self.phase == (PlaylistPhase::Playing { index }) {
            self.phase = PlaylistPhase::PlayingRemoved {
                next_index: index,
                gap_seconds,
            };
            return true;
        }
        match &mut self.phase {
            PlaylistPhase::Playing { index: at }
            | PlaylistPhase::Countdown { index: at, .. }
            | PlaylistPhase::Gap { next_index: at, .. }
            | PlaylistPhase::PlayingRemoved { next_index: at, .. } => {
                if *at > index {
                    *at -= 1;
                    return true;
                }
            }
            PlaylistPhase::Idle | PlaylistPhase::Finished => return true,
        }
        self.another_show_at(index);
        true
    }

    /// The show at `place` is another one now. A countdown was that show's own: the new one
    /// waits what was left of it, so it never starts sooner than was said, and then counts down
    /// for itself if it has a countdown.
    fn another_show_at(&mut self, place: usize) {
        if let PlaylistPhase::Countdown { index, remaining } = self.phase {
            if index == place {
                self.phase = PlaylistPhase::Gap {
                    next_index: index,
                    remaining,
                };
            }
        }
    }

    /// The show that comes after the one that is on, or the one waited for; `None` when the
    /// setlist does not run or nothing comes after.
    #[must_use]
    pub fn coming(&self) -> Option<&super::PlaylistEntry> {
        let next = match self.phase {
            PlaylistPhase::Idle | PlaylistPhase::Finished => return None,
            PlaylistPhase::Playing { index } => index + 1,
            PlaylistPhase::Countdown { index: next, .. }
            | PlaylistPhase::Gap {
                next_index: next, ..
            }
            | PlaylistPhase::PlayingRemoved {
                next_index: next, ..
            } => next,
        };
        self.playlist.entries.get(next)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::{Playlist, PlaylistCommand, PlaylistEntry};
    use super::*;

    /// A setlist of shows named by the letters of `names`, with no gaps.
    fn runner(names: &str) -> PlaylistRunner {
        let mut list = Playlist::default();
        for name in names.chars() {
            let mut entry = PlaylistEntry::new(name.to_string());
            entry.gap_seconds = 0.0;
            list.add_entry(entry);
        }
        PlaylistRunner::new(list)
    }

    fn order(r: &PlaylistRunner) -> String {
        r.playlist.entries.iter().map(|e| e.path.as_str()).collect()
    }

    fn opened(command: Option<PlaylistCommand>) -> String {
        match command {
            Some(PlaylistCommand::LoadAndPlay { path, .. }) => path,
            Some(PlaylistCommand::ReturnToAmbient) => "end".into(),
            None => "nothing".into(),
        }
    }

    /// The shows that open from here to the end, each one finishing at once.
    fn rest(r: &mut PlaylistRunner) -> String {
        let mut played = String::new();
        for _ in 0..100 {
            match r.tick(1.0, true) {
                Some(PlaylistCommand::LoadAndPlay { path, .. }) => played.push_str(&path),
                Some(PlaylistCommand::ReturnToAmbient) => return played,
                None => {}
            }
        }
        panic!("the setlist never ended: {played}, {:?}", r.phase);
    }

    #[test]
    fn taking_out_a_show_that_has_been_does_not_skip_the_next() {
        let mut r = runner("abcd");
        r.start_from(1);
        assert!(r.remove(0));
        assert_eq!(r.phase, PlaylistPhase::Playing { index: 0 });
        assert_eq!(rest(&mut r), "cd");
    }

    #[test]
    fn taking_out_the_show_that_is_on_lets_it_end_and_the_next_one_comes() {
        let mut r = runner("abc");
        r.playlist.entries[0].gap_seconds = 3.0;
        r.start_from(0);
        assert!(r.remove(0));
        assert_eq!(r.tick(1.0, false), None, "it plays on");
        assert_eq!(r.coming().unwrap().path, "b");
        // Its own gap is kept after it.
        assert_eq!(r.tick(1.0, true), None);
        assert_eq!(
            r.phase,
            PlaylistPhase::Gap {
                next_index: 0,
                remaining: 3.0
            }
        );
        assert_eq!(rest(&mut r), "bc");
        // The last one, taken out while it is on, ends the setlist.
        let mut r = runner("ab");
        r.start_from(1);
        assert!(r.remove(1));
        assert_eq!(r.coming(), None);
        assert_eq!(opened(r.tick(0.1, true)), "end");
        // Skipped, the one after it comes.
        let mut r = runner("abc");
        r.start_from(1);
        r.remove(1);
        r.remove(0);
        assert_eq!(opened(r.skip_next()), "c");
    }

    #[test]
    fn taking_out_the_show_that_is_waited_for_brings_the_one_after_it() {
        let mut r = runner("abc");
        r.playlist.entries[0].gap_seconds = 5.0;
        r.start_from(0);
        r.tick(0.1, true);
        assert!(r.remove(1));
        assert_eq!(rest(&mut r), "c");
        // Nothing left to wait for: the setlist ends rather than waiting for ever.
        let mut r = runner("ab");
        r.playlist.entries[0].gap_seconds = 5.0;
        r.start_from(0);
        r.tick(0.1, true);
        assert!(r.remove(1));
        assert_eq!(opened(r.tick(0.1, false)), "end");
        assert_eq!(r.phase, PlaylistPhase::Finished);
    }

    #[test]
    fn a_countdown_goes_with_its_show_and_never_starts_the_next_one_early() {
        let mut r = runner("abc");
        r.playlist.entries[1].countdown_seconds = 10.0;
        r.start_from(1);
        r.tick(4.0, false);
        assert!(r.remove(1));
        assert_eq!(
            r.phase,
            PlaylistPhase::Gap {
                next_index: 1,
                remaining: 6.0
            }
        );
        assert_eq!(r.tick(5.0, false), None);
        assert_eq!(opened(r.tick(1.5, false)), "c");
        // Another show moved into its place waits the rest of it too.
        let mut r = runner("ab");
        r.playlist.entries[0].countdown_seconds = 10.0;
        r.start_from(0);
        assert!(r.move_up(1));
        assert_eq!(order(&r), "ba");
        assert_eq!(r.tick(9.0, false), None);
        assert_eq!(opened(r.tick(1.5, false)), "b");
    }

    #[test]
    fn nothing_moves_past_the_show_that_is_on() {
        let mut r = runner("abcde");
        r.start_from(2);
        for (index, later, why) in [
            (2, true, IS_ON),
            (2, false, IS_ON),
            (1, true, PAST_THE_ONE_ON),
            (3, false, PAST_THE_ONE_ON),
            (0, false, FIRST_ALREADY),
            (4, true, LAST_ALREADY),
        ] {
            assert_eq!(r.move_blocked(index, later), Some(why), "{index} {later}");
            let moved = if later {
                r.move_down(index)
            } else {
                r.move_up(index)
            };
            assert!(!moved);
        }
        assert_eq!(order(&r), "abcde");
        // On either side of it they move freely.
        assert!(r.move_down(0) && r.move_up(4));
        assert_eq!(order(&r), "baced");
        assert_eq!(rest(&mut r), "ed");
        // Stopped, everything moves.
        r.stop();
        assert!(r.move_up(2));
    }

    #[test]
    fn in_a_gap_what_has_been_stays_above_and_the_next_can_be_swapped() {
        let mut r = runner("abc");
        r.playlist.entries[0].gap_seconds = 5.0;
        r.start_from(0);
        r.tick(0.1, true);
        assert_eq!(r.move_blocked(1, false), Some(PAST_THE_ONE_ON));
        assert_eq!(r.move_blocked(0, true), Some(PAST_THE_ONE_ON));
        assert!(r.move_up(2));
        assert_eq!(r.coming().unwrap().path, "c");
        assert_eq!(rest(&mut r), "cb");
    }

    #[test]
    fn every_edit_at_every_moment_plays_each_show_still_to_come_once() {
        // Whatever is taken out or moved while any show is on, what is still to come plays once
        // each, in the order of the list.
        for on in 0..4 {
            for index in 0..4 {
                for edit in 0..3 {
                    let mut r = runner("abcd");
                    r.start_from(on);
                    let before: Vec<char> = "abcd".chars().skip(on + 1).collect();
                    let taken = "abcd".chars().nth(index).unwrap();
                    match edit {
                        0 => assert!(r.remove(index)),
                        1 => {
                            r.move_up(index);
                        }
                        _ => {
                            r.move_down(index);
                        }
                    }
                    let mut expected: Vec<char> = before
                        .into_iter()
                        .filter(|c| edit != 0 || *c != taken)
                        .collect();
                    let list = order(&r);
                    let played = rest(&mut r);
                    assert!(list.ends_with(&played), "{on} {index} {edit}: {played}");
                    let mut got: Vec<char> = played.chars().collect();
                    got.sort_unstable();
                    expected.sort_unstable();
                    assert_eq!(got, expected, "{on} {index} {edit}");
                }
            }
        }
    }

    #[test]
    fn an_edit_of_nothing_changes_nothing() {
        let mut r = runner("ab");
        r.start_from(0);
        assert!(!r.remove(7) && !r.move_up(7) && !r.move_down(7));
        assert_eq!(r.phase, PlaylistPhase::Playing { index: 0 });
        assert_eq!(runner("ab").coming(), None);
    }
}
