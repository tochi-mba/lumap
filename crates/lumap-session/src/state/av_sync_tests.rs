//! Deterministic unit and editor-wiring tests for [`super::AvSyncCoordinator`].

use super::*;

fn input(
    now: f64,
    mode: ShowAvSyncMode,
    audio_pos: Option<f64>,
    audio_stalled: bool,
    buffering: &[&str],
) -> AvSyncInput {
    AvSyncInput {
        now,
        mode,
        active: true,
        audio_playing: true,
        audio_stalled,
        audio_position: audio_pos,
        buffering_videos: buffering.iter().map(|s| (*s).to_string()).collect(),
        failed_videos: Vec::new(),
    }
}

#[test]
fn strict_lock_video_stall_soft_pauses_audio_and_resumes_in_lockstep() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let s1 = sync.step(&input(
        1.0,
        ShowAvSyncMode::StrictLock,
        Some(1.0),
        false,
        &[],
    ));
    assert!(!s1.clock_frozen);
    assert!((s1.show_clock - 1.0).abs() < 1e-9);

    // Transient stall inside the 120 ms grace window does not pause audio.
    let s_grace = sync.step(&input(
        1.05,
        ShowAvSyncMode::StrictLock,
        Some(1.05),
        false,
        &["film_a"],
    ));
    assert!(!s_grace.soft_pause_audio);
    assert!(!s_grace.clock_frozen);

    // Past 120 ms grace window -> soft-pause audio and hold show clock.
    let s_hold = sync.step(&input(
        1.20,
        ShowAvSyncMode::StrictLock,
        Some(1.20),
        false,
        &["film_a"],
    ));
    assert!(s_hold.soft_pause_audio);
    assert!(s_hold.clock_frozen);
    assert_eq!(s_hold.status.as_deref(), Some("Waiting for film_a..."));
    let frozen_at = s_hold.show_clock;

    // Clock remains frozen while video buffers.
    let s_wait = sync.step(&input(
        2.50,
        ShowAvSyncMode::StrictLock,
        None,
        false,
        &["film_a"],
    ));
    assert!(s_wait.clock_frozen);
    assert!(!s_wait.soft_pause_audio, "pause edge emitted once");
    assert!((s_wait.show_clock - frozen_at).abs() < 1e-9);

    // Video recovers -> soft-resume audio in lockstep with no jump.
    let s_resume = sync.step(&input(2.60, ShowAvSyncMode::StrictLock, None, false, &[]));
    assert!(s_resume.soft_resume_audio);
    assert!(!s_resume.clock_frozen);
    assert!((s_resume.show_clock - frozen_at).abs() < 1e-9);
}

#[test]
fn stalled_audio_freezes_cue_clock_and_video_until_audio_advances() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let _ = sync.step(&input(
        5.0,
        ShowAvSyncMode::StrictLock,
        Some(5.0),
        false,
        &[],
    ));

    // Audio underrun freezes clock even when wall time advances.
    let s_stall = sync.step(&input(5.5, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(s_stall.clock_frozen);
    assert!((s_stall.show_clock - 5.0).abs() < 1e-9);
    assert_eq!(s_stall.status.as_deref(), Some("Waiting for audio..."));

    let s_still = sync.step(&input(8.0, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(s_still.clock_frozen);
    assert!((s_still.show_clock - 5.0).abs() < 1e-9);

    // Audio resumes advancing from 5.02 s.
    let s_back = sync.step(&input(
        8.02,
        ShowAvSyncMode::StrictLock,
        Some(5.02),
        false,
        &[],
    ));
    assert!(!s_back.clock_frozen);
    assert!((s_back.show_clock - 5.02).abs() < 1e-9);
}

#[test]
fn a_song_that_stays_silent_holds_the_show_for_eight_seconds_at_most() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let _ = sync.step(&input(
        5.0,
        ShowAvSyncMode::StrictLock,
        Some(5.0),
        false,
        &[],
    ));
    // The player goes silent and stays so: the show waits, but not for ever.
    let held = sync.step(&input(5.5, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(held.clock_frozen);
    let still = sync.step(&input(13.4, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(still.clock_frozen, "inside the limit it still waits");
    assert!(still.warning.is_none());
    let on = sync.step(&input(13.5, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(!on.clock_frozen, "after the limit the show plays on");
    assert!(!sync.is_holding());
    assert_eq!(on.status.as_deref(), Some(STATUS_WITHOUT_MUSIC));
    assert!(on.warning.as_deref().is_some_and(|w| w.contains("music")));
    assert!((on.show_clock - 5.0).abs() < 1e-9, "no jump on letting go");
    // While the song stays silent the clock runs by the wall, with no second hold or warning,
    // even with a stale position from the player.
    let later = sync.step(&input(
        15.5,
        ShowAvSyncMode::StrictLock,
        Some(5.0),
        true,
        &[],
    ));
    assert!(!later.clock_frozen);
    assert!(later.warning.is_none());
    assert!((later.show_clock - 7.0).abs() < 1e-9);
    // The song plays again from where its player stopped, the whole outage behind: the show
    // clock stays where it is (no jump back, no video seeking back, the cues stay with it) and
    // the song is moved to the show.
    let back = sync.step(&input(
        16.0,
        ShowAvSyncMode::StrictLock,
        Some(5.0),
        false,
        &[],
    ));
    assert!(!back.clock_frozen);
    assert_eq!(back.status.as_deref(), Some("Playing on."));
    assert!(
        (back.show_clock - 7.5).abs() < 1e-9,
        "the show clock runs on, it is not dragged back to the stale song: {}",
        back.show_clock
    );
    assert_eq!(
        back.seek_audio_to,
        Some(7.5),
        "the song is brought to the show"
    );
    assert!(back.align_audio_to.is_none());
    // Once moved, the song leads the clock again, and a later stall is waited for once more.
    let led = sync.step(&input(
        16.2,
        ShowAvSyncMode::StrictLock,
        Some(7.7),
        false,
        &[],
    ));
    assert!((led.show_clock - 7.7).abs() < 1e-9);
    assert!(led.seek_audio_to.is_none());
    let again = sync.step(&input(16.5, ShowAvSyncMode::StrictLock, None, true, &[]));
    assert!(again.clock_frozen);
}

#[test]
fn ten_minute_simulated_show_stays_within_twenty_ms_drift() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let mut max_drift = 0.0_f64;
    // 12 minutes at ~59.94 fps with jittery frame delta; audio runs at true 1.0x rate.
    let mut wall = 0.0_f64;
    let mut audio_pos = 0.0_f64;
    for frame in 0..43_200_u32 {
        let jitter = if frame % 7 == 0 { 0.019 } else { 0.016 };
        wall += jitter;
        audio_pos += 1.0 / 60.0;
        let step = sync.step(&input(
            wall,
            ShowAvSyncMode::StrictLock,
            Some(audio_pos),
            false,
            &[],
        ));
        let drift = (step.show_clock - audio_pos).abs();
        if drift > max_drift {
            max_drift = drift;
        }
    }
    assert!(
        max_drift <= MAX_SYNC_DRIFT_SECS,
        "max drift {max_drift:.6} s exceeded 20 ms"
    );
}

#[test]
fn never_pause_audio_keeps_audio_running_and_resyncs_video_on_recovery() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let _ = sync.step(&input(
        2.0,
        ShowAvSyncMode::NeverPauseAudio,
        Some(2.0),
        false,
        &[],
    ));

    // Video stalls for 3 seconds: audio MUST keep running, clock MUST advance.
    let s_stall = sync.step(&input(
        5.0,
        ShowAvSyncMode::NeverPauseAudio,
        Some(5.0),
        false,
        &["bg_clip"],
    ));
    assert!(!s_stall.soft_pause_audio);
    assert!(!s_stall.clock_frozen);
    assert!((s_stall.show_clock - 5.0).abs() < 1e-9);
    assert!(s_stall.resync_videos.is_empty());

    // Video recovers at 5.5 s -> re-seek it to the live audio clock.
    let s_rec = sync.step(&input(
        5.5,
        ShowAvSyncMode::NeverPauseAudio,
        Some(5.5),
        false,
        &[],
    ));
    assert!(!s_rec.soft_pause_audio);
    assert_eq!(s_rec.resync_videos, vec![("bg_clip".to_string(), 5.5)]);
}

#[test]
fn broken_video_trips_bounded_safety_cap_instead_of_deadlocking() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(0.0, 0.0, vec![]);
    let _ = sync.step(&input(
        1.0,
        ShowAvSyncMode::StrictLock,
        Some(1.0),
        false,
        &[],
    ));

    // Stall starts at 1.0 s, enters hold past 1.12 s.
    let _ = sync.step(&input(
        1.0,
        ShowAvSyncMode::StrictLock,
        Some(1.0),
        false,
        &["broken_clip"],
    ));
    let hold = sync.step(&input(
        1.2,
        ShowAvSyncMode::StrictLock,
        Some(1.2),
        false,
        &["broken_clip"],
    ));
    assert!(hold.soft_pause_audio);
    assert!(hold.clock_frozen);

    // Past bounded safety timeout (8.0 s) -> resume with warning and stop waiting on broken file.
    let cap = sync.step(&input(
        9.1,
        ShowAvSyncMode::StrictLock,
        Some(1.2),
        false,
        &["broken_clip"],
    ));
    assert!(cap.soft_resume_audio);
    assert!(!cap.clock_frozen);
    let warn = cap
        .warning
        .unwrap_or_else(|| panic!("expected safety-cap warning"));
    assert!(warn.contains("broken_clip"), "{warn}");
    assert!(warn.contains("8 s"), "{warn}");

    // Next frame still reporting broken_clip buffering does NOT deadlock again.
    let after = sync.step(&input(
        10.0,
        ShowAvSyncMode::StrictLock,
        Some(2.1),
        false,
        &["broken_clip"],
    ));
    assert!(!after.clock_frozen);
    assert!(!after.soft_pause_audio);
}

#[test]
fn preroll_barrier_holds_audio_until_videos_ready_or_timeout() {
    let mut sync = AvSyncCoordinator::new();
    sync.begin_preroll(10.0, 0.0, vec!["v1".into()]);

    let s1 = sync.step(&input(
        10.0,
        ShowAvSyncMode::StrictLock,
        Some(0.0),
        false,
        &["v1"],
    ));
    assert!(s1.clock_frozen);
    assert!(s1.soft_pause_audio);
    assert_eq!(s1.status.as_deref(), Some(STATUS_PREROLL));

    // Ready before 2.0 s -> release together on frame 0.
    let s2 = sync.step(&input(10.4, ShowAvSyncMode::StrictLock, None, false, &[]));
    assert!(!s2.clock_frozen);
    assert!(s2.soft_resume_audio);
    assert!((s2.show_clock - 0.0).abs() < 1e-9);

    // Slow source hits bounded 2.0 s pre-roll timeout and releases with warning.
    sync.begin_preroll(20.0, 0.0, vec!["slow".into()]);
    let _ = sync.step(&input(
        20.0,
        ShowAvSyncMode::StrictLock,
        Some(0.0),
        false,
        &["slow"],
    ));
    let t_out = sync.step(&input(
        22.1,
        ShowAvSyncMode::StrictLock,
        None,
        false,
        &["slow"],
    ));
    assert!(!t_out.clock_frozen);
    assert!(t_out.soft_resume_audio);
    assert!(t_out.warning.unwrap().contains("slow"));
}

#[test]
fn mode_persists_in_project_extra_with_default_omitted() {
    let mut extra = toml::Table::new();
    assert_eq!(read_av_sync_mode(&extra), ShowAvSyncMode::StrictLock);
    write_av_sync_mode(&mut extra, ShowAvSyncMode::NeverPauseAudio);
    assert_eq!(read_av_sync_mode(&extra), ShowAvSyncMode::NeverPauseAudio);
    assert!(extra.contains_key(AV_SYNC_EXTRA_KEY));
    write_av_sync_mode(&mut extra, ShowAvSyncMode::StrictLock);
    assert!(!extra.contains_key(AV_SYNC_EXTRA_KEY));
}

#[test]
#[allow(clippy::too_many_lines)]
fn editor_wiring_handles_video_stall_audio_stall_live_dj_and_safety_cap() {
    use crate::state::Editor;
    use lumap_core::cues::Cue;
    use lumap_core::params::ParamValue;
    use lumap_core::project::{demo_project, Playback, Source, SourceKind};
    use lumap_core::soundtrack::Track;
    use lumap_sources::audio::player::FakeOut;
    use lumap_sources::jukebox::Jukebox;
    use lumap_sources::{Frame, FrameSource};
    use std::collections::BTreeMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    struct StubVideo {
        buffering: Arc<AtomicBool>,
        seeks: Arc<Mutex<Vec<f64>>>,
    }
    impl FrameSource for StubVideo {
        fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
            Some(Arc::new(Frame::solid(4, 4, [0, 0, 0, 255])))
        }
        fn is_live(&self) -> bool {
            true
        }
        fn is_buffering(&self) -> bool {
            self.buffering.load(Ordering::Relaxed)
        }
        fn seek(&mut self, seconds: f64) -> Option<f64> {
            self.seeks.lock().unwrap().push(seconds);
            Some(seconds)
        }
    }

    let out = FakeOut::new(0.0);
    let mut p = demo_project();
    p.sources.push(Source {
        id: "vid1".into(),
        kind: SourceKind::Video {
            path: "missing_ignored.mp4".into(),
            playback: Playback::default(),
        },
    });
    if let Some(surf) = p.surfaces.first_mut() {
        surf.source = "vid1".into();
        surf.visible = true;
        surf.opacity = 1.0;
    }
    p.soundtrack.tracks = vec![Track {
        path: "song.flac".into(),
        title: String::new(),
        seconds: 120.0,
    }];
    let mut vals = BTreeMap::new();
    vals.insert("/surface/logo/opacity".into(), ParamValue::Number(1.0));
    p.cues = vec![
        Cue {
            id: "c1".into(),
            name: "Open".into(),
            fade_seconds: 2.0,
            follow_seconds: Some(10.0),
            wait_for_go: false,
            role: None,
            values: vals,
        },
        Cue {
            id: "c2".into(),
            name: "Next".into(),
            fade_seconds: 0.0,
            follow_seconds: None,
            wait_for_go: false,
            role: None,
            values: BTreeMap::new(),
        },
    ];

    let mut e = Editor::new(p, None);
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    let buffering = Arc::new(AtomicBool::new(false));
    let seeks = Arc::new(Mutex::new(Vec::new()));
    e.sources.insert(
        "vid1".into(),
        Box::new(StubVideo {
            buffering: Arc::clone(&buffering),
            seeks: Arc::clone(&seeks),
        }),
    );

    // Start cue 0 at t=10.0; video is ready so no pre-roll hold.
    out.set_now(10.0);
    assert!(e.cue_go(0, 10.0));
    e.tick_show(10.0);
    out.set_now(11.0);
    e.tick_show(11.0);
    assert!(!e.av_sync.is_holding());
    assert!(!e.jukebox.paused());

    // 1) Video stalls past grace window in StrictLock -> soft-pause with 12 ms micro-fade.
    e.sources.set_time(11.0);
    buffering.store(true, Ordering::Relaxed);
    out.set_now(11.05);
    e.tick_show(11.05);
    assert!(!e.jukebox.soft_paused(), "inside grace window");
    out.set_now(11.25);
    e.sources.set_time(11.25);
    e.tick_show(11.25);
    assert!(e.jukebox.soft_paused(), "past grace window");
    assert_eq!(e.status, "Waiting for vid1...");
    let held_src = e.sources.time();
    assert!(out
        .soft_pauses()
        .iter()
        .any(|&(paused, fade)| paused && (fade - SOFT_PAUSE_FADE_SECS).abs() < 1e-9));

    // Frame time stays frozen while holding.
    out.set_now(12.0);
    e.sources.set_time(12.0);
    e.tick_show(12.0);
    assert!((e.sources.time() - held_src).abs() < 1e-9);

    // Video recovers -> soft-resume in lockstep.
    buffering.store(false, Ordering::Relaxed);
    out.set_now(12.1);
    e.tick_show(12.1);
    assert!(!e.jukebox.soft_paused());
    assert!(!e.av_sync.is_holding());

    // 2) Audio stalls -> cue clock and source time freeze until audio advances.
    out.set_stalled(true);
    e.sources.set_time(12.5);
    out.set_now(12.5);
    e.tick_show(12.5);
    assert!(e.av_sync.is_holding());
    assert_eq!(e.status, "Waiting for audio...");
    assert!(e.av_sync.cues_held);
    out.set_stalled(false);
    out.set_now(13.0);
    e.tick_show(13.0);
    assert!(!e.av_sync.is_holding());
    assert!(!e.av_sync.cues_held);

    // 3) NeverPauseAudio keeps audio running on video stall and re-seeks on recovery.
    assert!(e.set_show_av_sync_mode(ShowAvSyncMode::NeverPauseAudio));
    seeks.lock().unwrap().clear();
    buffering.store(true, Ordering::Relaxed);
    out.set_now(14.0);
    e.tick_show(14.0);
    assert!(!e.jukebox.paused());
    buffering.store(false, Ordering::Relaxed);
    out.set_now(15.0);
    e.tick_show(15.0);
    assert!(!e.jukebox.paused());
    assert!(
        !seeks.lock().unwrap().is_empty(),
        "video re-synced on recovery"
    );

    // 4) StrictLock safety cap unblocks a permanently stalled video with a warning.
    assert!(e.set_show_av_sync_mode(ShowAvSyncMode::StrictLock));
    e.problem = None;
    buffering.store(true, Ordering::Relaxed);
    out.set_now(16.0);
    e.tick_show(16.0);
    out.set_now(16.2);
    e.tick_show(16.2);
    assert!(e.jukebox.soft_paused());
    out.set_now(24.2);
    e.tick_show(24.2);
    assert!(!e.jukebox.soft_paused());
    assert!(e.problem.as_deref().is_some_and(|w| w.contains("vid1")));

    // 5) A song whose player goes silent for good holds the cues for eight seconds at most,
    // then the show plays on and says why.
    buffering.store(false, Ordering::Relaxed);
    out.set_now(25.0);
    e.tick_show(25.0);
    e.problem = None;
    out.set_stalled(true);
    out.set_now(25.5);
    e.tick_show(25.5);
    assert!(e.av_sync.cues_held);
    out.set_now(33.0);
    e.tick_show(33.0);
    assert!(e.av_sync.cues_held, "still inside the limit");
    out.set_now(33.6);
    e.tick_show(33.6);
    assert!(!e.av_sync.is_holding());
    assert!(!e.av_sync.cues_held, "the cues run on");
    assert_eq!(e.status, STATUS_WITHOUT_MUSIC);
    assert!(e.problem.as_deref().is_some_and(|w| w.contains("music")));
    out.set_now(35.0);
    e.tick_show(35.0);
    assert!(
        !e.av_sync.cues_held,
        "and are not held again by the same silence"
    );

    // 6) The player comes back long after, from where it stopped (its own clock stood still
    // through the outage): the show does not jump back; the song is moved to the show.
    e.tick_show(75.0);
    let show_before = e.av_sync.master_clock();
    let seeks_before = out.seeks().len();
    out.set_stalled(false);
    out.set_now(25.5);
    let stale = e.jukebox.authoritative_position().unwrap();
    e.tick_show(75.1);
    let show_after = e.av_sync.master_clock();
    assert!(
        show_after >= show_before,
        "the show clock is not dragged back to the stale song: {show_before} then {show_after}"
    );
    assert!(
        show_after - stale > 30.0,
        "the outage really left the song behind"
    );
    let seeks = out.seeks();
    assert!(seeks.len() > seeks_before, "the song is moved to the show");
    assert!(
        seeks.last().is_some_and(|&to| to - stale > 30.0),
        "the song is moved forward to the show, not left {:.0} s behind: {seeks:?}",
        show_after - stale
    );
}
