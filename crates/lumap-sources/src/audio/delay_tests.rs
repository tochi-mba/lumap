//! Finding the test sound again in made-up rooms: late, noisy, echoing and humming.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;

const RATE: u32 = 48_000;

/// Four seconds of a room whose noise is `noise` strong (its standard deviation), the same
/// every time for one `seed`.
fn room(rate: u32, noise: f64, seed: u64) -> Vec<f32> {
    let mut state = seed;
    (0..rate as usize * 4)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let even = (state >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0;
            (even * noise * 3.0_f64.sqrt()) as f32
        })
        .collect()
}

/// Adds the test sound to `room`, `late` seconds after its start, `level` loud.
fn play_into(room: &mut [f32], rate: u32, late: f64, level: f32) {
    let from = (late * f64::from(rate)).round() as usize;
    for (sample, value) in room[from..].iter_mut().zip(test_signal(rate, level)) {
        *sample += value;
    }
}

fn found_at(measured: Result<Measured, Unsure>, late: f64) {
    let found = measured.unwrap();
    let off_ms = (found.seconds - late) * 1000.0;
    assert!(off_ms.abs() < 5.0, "{late} s: {off_ms} ms off, {found:?}");
}

#[test]
fn a_speakers_delay_is_found_in_noise_within_five_thousandths() {
    // The noise is nearly as strong as the chirps' loudest sample.
    for (seed, late) in [(1, 0.0), (2, 0.034), (3, 0.19), (4, 0.4)] {
        let mut heard = room(RATE, 0.2, seed);
        play_into(&mut heard, RATE, late, 0.25);
        let measured = measure(&heard, RATE, 0.0);
        found_at(measured, late);
        assert_eq!(measured.unwrap().heard, 5);
    }
}

#[test]
fn a_louder_echo_does_not_pass_for_the_sound_itself() {
    let mut heard = room(RATE, 0.01, 5);
    play_into(&mut heard, RATE, 0.19, 0.2);
    play_into(&mut heard, RATE, 0.202, 0.26);
    play_into(&mut heard, RATE, 0.235, 0.12);
    found_at(measure(&heard, RATE, 0.0), 0.19);
}

#[test]
fn a_room_too_loud_or_a_speaker_that_is_off_gets_no_answer() {
    for seed in 10..14 {
        let quiet = measure(&room(RATE, 0.05, seed), RATE, 0.0);
        assert!(matches!(quiet, Err(Unsure::NotHeard { .. })), "{quiet:?}");
        let mut loud = room(RATE, 2.0, seed);
        play_into(&mut loud, RATE, 0.19, 0.25);
        let loud = measure(&loud, RATE, 0.0);
        assert!(matches!(loud, Err(Unsure::NotHeard { .. })), "{loud:?}");
    }
    let silence = measure(&vec![0.0; RATE as usize * 4], RATE, 0.0);
    assert_eq!(silence, Err(Unsure::NotHeard { heard: 0 }));
}

#[test]
fn three_chirps_are_enough_and_two_are_not() {
    let late = 0.19;
    let lost = |chirps: &[usize]| {
        let mut heard = vec![0.0; RATE as usize * 4];
        play_into(&mut heard, RATE, late, 0.25);
        for &chirp in chirps {
            let from = ((STARTS[chirp] + late - 0.01) * f64::from(RATE)) as usize;
            heard[from..from + RATE as usize / 10].fill(0.0);
        }
        for (sample, noise) in heard.iter_mut().zip(room(RATE, 0.02, 6)) {
            *sample += noise;
        }
        measure(&heard, RATE, 0.0)
    };
    let all = lost(&[]).unwrap();
    let three = lost(&[0, 3]).unwrap();
    found_at(Ok(three), late);
    assert_eq!((all.heard, three.heard), (5, 3));
    assert!(three.confidence < all.confidence && all.confidence <= 1.0);
    assert_eq!(lost(&[0, 2, 3]), Err(Unsure::NotHeard { heard: 2 }));
}

#[test]
fn hum_other_rates_and_a_recording_begun_early_make_no_difference() {
    for rate in [16_000, 44_100, 48_000] {
        let mut heard = room(rate, 0.01, 7);
        // Begun 0.25 s before the sound was, in a room that hums six times as loud as it.
        play_into(&mut heard, rate, 0.25 + 0.12, 0.05);
        for (i, sample) in heard.iter_mut().enumerate() {
            *sample += (TAU * 50.0 * i as f64 / f64::from(rate)).sin() as f32 * 0.3;
        }
        // A sample that is no number is passed over.
        heard[100] = f32::NAN;
        found_at(measure(&heard, rate, 0.25), 0.12);
    }
}

#[test]
fn a_recording_that_cannot_hold_the_answer_is_refused() {
    let mut heard = room(RATE, 0.01, 8);
    play_into(&mut heard, RATE, 0.0, 0.25);
    assert_eq!(
        measure(&heard[..RATE as usize * 3], RATE, 0.0),
        Err(Unsure::TooShort)
    );
    assert_eq!(measure(&heard, 6000, 0.0), Err(Unsure::TooShort));
    assert_eq!(measure(&heard, 0, 0.0), Err(Unsure::TooShort));
    assert_eq!(measure(&heard, RATE, f64::NAN), Err(Unsure::TooShort));
    assert_eq!(measure(&heard, RATE, -1.0), Err(Unsure::TooShort));
}

#[test]
fn the_light_waits_for_the_speaker_less_what_the_projector_takes() {
    let outputs = BTreeMap::from([(String::new(), 20), ("JBL Flip".to_string(), 190)]);
    let ms = |output: &str, projector| (light_waits(&outputs, output, projector) * 1000.0).round();
    assert_eq!(ms("JBL Flip", 0), 190.0);
    assert_eq!(ms("JBL Flip", 50), 140.0);
    assert_eq!(ms("", 50), -30.0, "the projector is the slower one");
    assert_eq!(ms("never measured", 0), 0.0);
    assert_eq!(
        ms("never measured", 90_000),
        -500.0,
        "at most half a second"
    );
}
