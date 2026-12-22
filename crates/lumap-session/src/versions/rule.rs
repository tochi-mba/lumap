//! Which earlier versions are kept, decided from their days alone: the last [`LAST`], and one a
//! day for [`DAYS`] days.
//!
//! The one a day is the show that was played live that day, if one was. Otherwise it is the first
//! kept that day: what a day's first save writes over is the show as the working day before left
//! it, which is what a person means by yesterday's show. A later save of the same day never takes
//! its place, however many there are.

/// How many of the newest are kept, whatever their age.
pub const LAST: usize = 20;

/// For how many days one a day is kept.
pub const DAYS: i64 = 60;

/// One version, as the rule sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dated {
    /// The local day it was kept on, counted from 1970-01-01.
    pub day: i64,
    /// It is the show as it was played live.
    pub played: bool,
}

/// The places in `newest_first` of the versions to delete on the day `today`. The one kept for a
/// day still to come (a clock that was wrong) is never among them.
#[must_use]
pub fn to_go(newest_first: &[Dated], today: i64) -> Vec<usize> {
    (LAST..newest_first.len())
        .filter(|&i| {
            let day = newest_first[i].day;
            today - day >= DAYS || days_own(newest_first, day) != Some(i)
        })
        .collect()
}

/// The place of the one kept for `day`: the last played live, otherwise the first of the day.
fn days_own(newest_first: &[Dated], day: i64) -> Option<usize> {
    let mut of_the_day = (0..newest_first.len()).filter(|&i| newest_first[i].day == day);
    of_the_day
        .clone()
        .find(|&i| newest_first[i].played)
        .or_else(|| of_the_day.next_back())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version kept on `day`.
    fn on(day: i64) -> Dated {
        Dated { day, played: false }
    }

    /// `days` and the rule's answer taken off them, as pruning after every save does.
    fn after(mut kept: Vec<Dated>, today: i64) -> Vec<Dated> {
        for i in to_go(&kept, today).into_iter().rev() {
            kept.remove(i);
        }
        kept
    }

    #[test]
    fn the_last_twenty_stay_whatever_their_age() {
        let old: Vec<Dated> = (0..20).map(|i| on(100 - i)).collect();
        assert!(to_go(&old, 100_000).is_empty());
        let one_more: Vec<Dated> = (0..21).map(|i| on(100 - i)).collect();
        assert_eq!(to_go(&one_more, 100_000), vec![20]);
    }

    #[test]
    fn after_the_last_twenty_one_a_day_stays_for_sixty_days() {
        // Twenty today, then two on each of the 80 days before.
        let mut kept = vec![on(1000); 20];
        for back in 1..=80 {
            kept.extend([on(1000 - back), on(1000 - back)]);
        }
        let left = after(kept, 1000);
        let days: Vec<i64> = left.iter().map(|d| d.day).filter(|d| *d < 1000).collect();
        assert_eq!(days, (941..1000).rev().collect::<Vec<i64>>());
    }

    #[test]
    fn the_first_of_a_day_is_the_one_kept_and_a_busy_day_never_pushes_it_out() {
        // The evening before was kept by this morning's first save, then a hundred more.
        let mut kept: Vec<Dated> = Vec::new();
        let mut first = None;
        for n in 0..100 {
            kept.insert(0, on(500));
            if n == 0 {
                first = kept.first().copied();
            }
            kept = after(kept, 500);
        }
        assert_eq!(kept.len(), LAST + 1);
        assert_eq!(kept.last().copied(), first);
        // Seen from the list: of 25 on one day only the oldest is outside the last twenty.
        assert_eq!(to_go(&vec![on(500); 25], 500), vec![20, 21, 22, 23]);
    }

    #[test]
    fn the_show_played_live_is_the_days_own() {
        let mut kept = vec![on(1000); 20];
        kept.extend([
            on(999),
            Dated {
                day: 999,
                played: true,
            },
            on(999),
            Dated {
                day: 999,
                played: true,
            },
            on(999),
        ]);
        assert_eq!(to_go(&kept, 1000), vec![20, 22, 23, 24]);
    }

    #[test]
    fn a_wrong_clock_deletes_nothing_dated_ahead() {
        let kept: Vec<Dated> = (0..30).map(|i| on(9000 - i)).collect();
        assert!(to_go(&kept, 1000).is_empty());
    }
}
