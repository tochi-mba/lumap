use super::spatial::one_pole_alpha;
use super::*;
use crate::audio::feed::Fed;
use lumap_core::project::ambient_sound::hearing;
use lumap_core::room_sound::place_on_wall;
use std::f64::consts::TAU;

fn dc_clip(frames: usize, value: f32) -> PcmClip {
    PcmClip {
        samples: Arc::new(vec![value; frames * CHANNELS]),
    }
}

fn sine_clip(frames: usize, hz: f64, amp: f32) -> PcmClip {
    let s: Vec<f32> = (0..frames)
        .flat_map(|k| {
            let v = amp * (TAU * hz * k as f64 / f64::from(SAMPLE_RATE)).sin() as f32;
            [v, v]
        })
        .collect();
    PcmClip::from_stereo(s)
}

#[test]
fn go_fade_out_ramps_smoothly_to_zero_without_clicks() {
    let mut mix = MixerEngine::default();
    let id = mix.add_clip(dc_clip(48_000, 0.8), true, 1.0, 0.0);
    let mut buf = Vec::new();
    mix.render_frames(480, &mut buf);
    mix.fade_out(id, 0.01);
    mix.render_frames(480, &mut buf);
    assert_eq!(mix.active_count(), 0);
    let max_delta = buf
        .chunks_exact(CHANNELS)
        .map(|c| c[0])
        .collect::<Vec<_>>()
        .windows(2)
        .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
        .max()
        .unwrap_or(0);
    assert!(max_delta < 100, "click detected: max step {max_delta}");
    assert!(buf.last().copied().unwrap().abs() < 200);
}

#[test]
fn live_volume_change_keeps_cursor_continuous_without_restart() {
    let out = MixedAudioOut::headless(Arc::new(|_| Ok(dc_clip(48_000, 0.5))));
    let play = Play {
        from: 0.0,
        end: f64::INFINITY,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: true,
        volume: 0.8,
    };
    let mut voice = out.start(Path::new("loop.wav"), &play).unwrap();
    let _ = out.render_block(2400);
    let pos_before = voice.position().unwrap();
    assert!(voice.set_volume(0.25));
    let _ = out.render_block(2400);
    assert!(voice.position().unwrap() > pos_before);
    assert_eq!(out.active_channels(), 1);
}

#[test]
fn the_mix_reports_its_left_and_right_peaks_and_silence_when_nothing_plays() {
    let samples: Vec<f32> = (0..4800).flat_map(|_| [0.5_f32, -0.25]).collect();
    let clip = PcmClip::from_stereo(samples);
    let out = MixedAudioOut::headless(Arc::new(move |_| Ok(clip.clone())));
    assert_eq!(out.levels(), Some([0.0, 0.0]));
    let play = Play {
        from: 0.0,
        end: f64::INFINITY,
        fade_in: 0.0,
        fade_out: 0.0,
        looping: true,
        volume: 1.0,
    };
    let voice = out.start(Path::new("song.wav"), &play).unwrap();
    let _ = out.render_block(480);
    let [left, right] = out.levels().unwrap();
    assert!((left - 0.5).abs() < 1e-6 && (right - 0.25).abs() < 1e-6);
    drop(voice);
    let _ = out.render_block(4800);
    assert_eq!(out.active_channels(), 0);
    assert_eq!(out.levels(), Some([0.0, 0.0]));
}

#[test]
fn the_mix_says_how_loud_each_band_of_it_is() {
    use crate::bands::BANDS;
    let mut mix = MixerEngine::default();
    assert!(mix.bands().iter().all(|v| *v < 1e-6));
    mix.add_clip(sine_clip(48_000, 80.0, 0.5), true, 1.0, 0.0);
    let mut buf = Vec::new();
    mix.render_frames(4096, &mut buf);
    let bands = mix.bands();
    assert_eq!(bands.len(), BANDS);
    assert!(bands[..4].iter().copied().fold(0.0, f32::max) > 0.5);
    assert!(bands[6..].iter().all(|v| *v < 0.05));
}

#[test]
fn day_part_crossfade_overlaps_outgoing_and_incoming_smoothly() {
    let mut mix = MixerEngine::default();
    let day = mix.add_clip(dc_clip(48_000, 0.5), true, 0.8, 0.0);
    let mut buf = Vec::new();
    mix.render_frames(480, &mut buf);
    mix.fade_out(day, 0.05);
    let night = mix.add_clip(dc_clip(48_000, 0.5), true, 0.8, 0.05);
    mix.render_frames(1200, &mut buf);
    assert!(mix.current_gain(day).unwrap() < 0.8 && mix.current_gain(night).unwrap() > 0.1);
    assert_eq!(mix.active_count(), 2);
    mix.render_frames(2400, &mut buf);
    assert_eq!(mix.active_count(), 1);
}

#[test]
fn placed_voices_pan_smoothly_over_20ms_without_clicks_across_layouts() {
    let out =
        MixedAudioOut::headless(Arc::new(|_| Ok(dc_clip(48_000, 0.6)))).with_layout(Layout::quad());
    let mut voice =
        out.start_placed_clip(dc_clip(48_000, 0.6), true, Place::at(-45.0, 0.0), 1.0, None);
    let b0 = out.render_block(256);
    assert_eq!(b0.len(), 256 * 4);
    let end0 = &b0[b0.len() - 4..];
    assert!(end0[0] > 18_000 && end0[1] == 0 && end0[2] == 0 && end0[3] == 0);

    assert!(voice.set_place(Place::at(45.0, 0.0)));
    let b1 = out.render_block(1024);
    let ch0: Vec<i16> = b1.chunks_exact(4).map(|c| c[0]).collect();
    let ch1: Vec<i16> = b1.chunks_exact(4).map(|c| c[1]).collect();
    let max_s0 = ch0
        .windows(2)
        .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
        .max()
        .unwrap();
    let max_s1 = ch1
        .windows(2)
        .map(|w| (i32::from(w[1]) - i32::from(w[0])).abs())
        .max()
        .unwrap();
    assert!(max_s0 < 100 && max_s1 < 100);
    assert!(*ch1.last().unwrap() > 18_000 && *ch0.last().unwrap() < 100);
}

#[test]
fn live_and_baked_stereo_agree_within_one_db_for_distance_and_lowpass() {
    let clip = sine_clip(9600, 2000.0, 0.6);
    let (x, depth, hidden) = (0.0, 0.5, true);
    let h = hearing(x, depth, hidden);
    let (place, gain, lp_hz) = place_on_wall(x, depth, hidden);
    let alpha = one_pole_alpha(h.lowpass_hz);
    let (mut lp, mut ref_sq) = (0.0_f32, 0.0_f64);
    for f in 0..clip.frames() {
        lp += alpha * (clip.samples[f * 2] - lp);
        let out_l = f64::from(lp) * h.gain;
        ref_sq += out_l * out_l;
    }
    let ref_rms = (ref_sq / clip.frames() as f64).sqrt();

    let out = MixedAudioOut::headless(Arc::new(|_| Err("unused".into())));
    out.play_placed_clip_filtered(&clip, place, gain as f32, lp_hz);
    let rendered = out.render_block(clip.frames());
    let live_sq: f64 = rendered
        .chunks_exact(2)
        .map(|c| {
            let v = f64::from(c[0]) / 32767.0;
            v * v
        })
        .sum();
    let live_rms = (live_sq / clip.frames() as f64).sqrt();
    let diff_db = (20.0 * (live_rms / ref_rms).log10()).abs();
    assert!(diff_db <= 1.0, "live vs baked diff {diff_db:.3} dB");
}

#[test]
fn placed_voices_preempt_quietest_first_above_cap() {
    let mut mix = MixerEngine::default();
    let quiet_id =
        mix.add_placed_clip(dc_clip(48_000, 0.5), true, Place::center(), 0.05, None, 0.0);
    let loud_ids: Vec<u64> = (0..MAX_PLACED_VOICES)
        .map(|i| {
            mix.add_placed_clip(
                dc_clip(48_000, 0.5),
                true,
                Place::at(-20.0 + i as f64, 0.0),
                0.8,
                None,
                0.0,
            )
        })
        .collect();
    assert_eq!(mix.active_placed_count(), MAX_PLACED_VOICES);
    assert!(mix.is_finished(quiet_id));
    assert!(loud_ids.iter().all(|&id| !mix.is_finished(id)));
}

struct SweepFeed;
impl PcmFeed for SweepFeed {
    fn read(&mut self, out: &mut [f32]) -> Fed {
        let frames = out.len() / CHANNELS;
        out.fill(0.5);
        Fed {
            frames,
            ended: false,
        }
    }
}

#[test]
fn live_placed_feed_updates_spatial_place_frame_by_frame() {
    let out = MixedAudioOut::headless(Arc::new(|_| Err("unused".into())));
    let mut voice = out.start_placed_feed(Box::new(SweepFeed), Place::at(-30.0, 0.0), 1.0, None);
    let b_left = out.render_block(256);
    assert!(b_left[0] > 10_000 && b_left[1].abs() < 50);
    assert!(voice.set_place(Place::at(30.0, 0.0)));
    let b_right = out.render_block(1200);
    let last = &b_right[b_right.len() - 2..];
    assert!(last[1] > 10_000 && last[0].abs() < 200);
}
