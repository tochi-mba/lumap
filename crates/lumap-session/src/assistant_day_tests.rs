//! The spending day turns over at local midnight, whatever zone the machine running the tests
//! is in (the zone is passed in, never read from the system).

use super::*;

/// 2026-12-21 00:00:00 UTC.
const DEC_21_UTC: i64 = 1_797_811_200;

#[test]
fn the_day_turns_at_local_midnight_not_utc_midnight() {
    let new_york = -5 * 3600;
    let tokyo = 9 * 3600;
    // 23:30 UTC on the 20th is 18:30 in New York (still the 20th) and 08:30 on the 21st in Tokyo.
    let t = DEC_21_UTC - 30 * 60;
    let utc_day = local_day(t, 0);
    assert_eq!(local_day(t, new_york), utc_day);
    assert_eq!(local_day(t, tokyo), utc_day + 1);
    // 04:59 UTC on the 21st is 23:59 on the 20th in New York; a minute later it is the 21st.
    let ny_before = local_day(DEC_21_UTC + 4 * 3600 + 59 * 60, new_york);
    let ny_after = local_day(DEC_21_UTC + 5 * 3600, new_york);
    assert_eq!(ny_before, utc_day);
    assert_eq!(ny_after, utc_day + 1);
    // UTC midnight itself is no new day in New York.
    assert_eq!(local_day(DEC_21_UTC, new_york), utc_day);
    assert_eq!(local_day(DEC_21_UTC, 0), utc_day + 1);
}

#[test]
fn days_before_1970_and_odd_offsets_do_not_panic() {
    assert_eq!(local_day(-10, 0), 0);
    assert_eq!(
        local_day(i64::MAX, i32::MAX),
        u64::try_from(i64::MAX.div_euclid(86_400)).unwrap()
    );
    assert_eq!(local_day(0, 5 * 3600 + 45 * 60), 0);
}
