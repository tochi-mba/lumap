use super::*;
use lumap_core::project::demo_project;
use std::sync::Mutex;

#[derive(Default)]
struct FakeOut(Mutex<Vec<(PathBuf, Play)>>);
struct FakeVoice;
impl Voice for FakeVoice {
    fn position(&self) -> Option<f64> {
        None
    }
    fn finished(&mut self) -> bool {
        false
    }
}
impl AudioOut for FakeOut {
    fn start(&self, path: &Path, play: &Play) -> Result<Box<dyn Voice>, String> {
        self.0.lock().unwrap().push((path.to_path_buf(), *play));
        Ok(Box::new(FakeVoice))
    }
    fn available(&self) -> bool {
        true
    }
}

#[test]
fn it_says_whether_it_can_play_and_reads_the_meter_of_a_player_that_has_one() {
    let plain = AmbientSound::new(
        Arc::new(FakeOut::default()),
        Arc::new(|_| Ok(())),
        PathBuf::from("."),
    );
    assert!(plain.can_play());
    assert_eq!(plain.levels(), None);
    let mixed = AmbientSound::new(
        Arc::new(MixedAudioOut::headless(Arc::new(|_| {
            Err("nothing to decode".to_string())
        }))),
        Arc::new(|_| Ok(())),
        PathBuf::from("."),
    );
    assert!(mixed.can_play());
    assert_eq!(mixed.levels(), Some([0.0, 0.0]));
    let none = AmbientSound::new(
        Arc::new(crate::audio::player::FakeOut::broken("no ffplay")),
        Arc::new(|_| Ok(())),
        PathBuf::from("."),
    );
    assert!(!none.can_play());
}

fn put_sound(p: &mut Project, id: &str, path: &Path, level: f64) {
    let sid = p.surfaces[0].id.clone();
    let src = p.sources[0].id.clone();
    let mut piece = Piece::new(id, &sid, &src);
    let mut ps = PieceSound::new(path);
    ps.level = level;
    piece.sound = Some(ps);
    p.ambient.put(piece);
}

#[test]
fn preview_once_plays_at_piece_and_room_level() {
    let out = Arc::new(FakeOut::default());
    let mut mgr = AmbientSound::new(out.clone(), Arc::new(|_| Ok(())), PathBuf::from("."));
    let mut p = demo_project();
    p.ambient.sound_level = 0.5;
    put_sound(&mut p, "bird", Path::new("sounds/chirp.wav"), 0.8);

    mgr.preview_once(&p, "bird", Path::new("/show")).unwrap();
    let started = out.0.lock().unwrap();
    assert_eq!(started.len(), 1);
    assert!(!started[0].1.looping);
    assert!((started[0].1.volume - 0.4).abs() < 1e-6);
    assert!(started[0].0.ends_with("chirp.wav"));
}

fn dummy_mgr(out: Arc<dyn AudioOut>, cache: PathBuf) -> AmbientSound {
    AmbientSound::new(
        out,
        Arc::new(|j| {
            if let Some(p) = j.output.parent() {
                std::fs::create_dir_all(p).unwrap();
            }
            std::fs::write(&j.output, b"RIFF").unwrap();
            Ok(())
        }),
        cache,
    )
}

fn start_sounding(
    mgr: &mut AmbientSound,
    out: &crate::audio::player::FakeOut,
    p: &Project,
    base: &Path,
) {
    mgr.tick_mix(p, base, 1.0, false, 1.0, None, None);
    for _ in 0..50 {
        if !out.started().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        mgr.tick_mix(p, base, 1.0, false, 1.0, None, None);
    }
}

#[test]
fn live_level_changes_without_restart_and_go_fades_out_smoothly() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("loop.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out.clone(), dir.path().join("cache"));
    let mut p = demo_project();
    p.ambient.sound_level = 0.8;
    put_sound(&mut p, "bird", &wav, 1.0);

    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(out.started().len(), 1);
    assert_eq!(mgr.sounding(), vec!["bird"]);

    p.ambient.sound_level = 0.35;
    mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
    assert_eq!(out.started().len(), 1);
    assert!(out
        .volume_changes()
        .iter()
        .any(|v| (*v - 0.35).abs() < 1e-4));

    mgr.tick_mix(&p, dir.path(), 0.0, false, 0.5, None, None);
    assert!(mgr.sounding().is_empty());
    assert_eq!(out.stopped(), 0);
    assert!(out.volume_changes().contains(&0.0));
}

#[test]
fn a_leave_fade_that_is_not_a_number_still_fades_the_sounds_out() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("loop.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out.clone(), dir.path().join("cache"));
    let mut p = demo_project();
    put_sound(&mut p, "bird", &wav, 1.0);
    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(mgr.sounding(), vec!["bird"]);
    // Blackout with a leave time that is not a number: the sounds go, lumap keeps running.
    mgr.tick_mix(&p, dir.path(), 1.0, true, f64::NAN, None, None);
    assert!(mgr.sounding().is_empty());
    start_sounding(&mut mgr, &out, &p, dir.path());
    mgr.fade_out_all(f64::INFINITY);
    assert!(mgr.sounding().is_empty());
}

#[test]
fn a_built_in_soundscape_is_computed_into_the_cache_then_placed_and_played() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let cache = dir.path().join("cache");
    let jobs: Arc<Mutex<Vec<Job>>> = Arc::default();
    let seen = Arc::clone(&jobs);
    let mut mgr = AmbientSound::new(
        out.clone(),
        Arc::new(move |j| {
            if !j.input.is_file() {
                return Err("the loop was not written first".to_string());
            }
            seen.lock().unwrap().push(j.clone());
            std::fs::write(&j.output, b"RIFF").map_err(|e| e.to_string())
        }),
        cache.clone(),
    );
    let mut p = demo_project();
    put_sound(&mut p, "fire", &Soundscape::Hearth.path(), 1.0);

    let base = dir.path().join("no-such-folder");
    mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
    for _ in 0..1500 {
        if !out.started().is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
    }
    assert_eq!(out.started().len(), 1);
    assert_eq!(mgr.sounding(), vec!["fire"]);
    {
        let jobs = jobs.lock().unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].built_in, Some(Soundscape::Hearth));
        assert_eq!(jobs[0].input, cache.join(Soundscape::Hearth.file_name()));
        assert!(jobs[0].output.starts_with(&cache));
    }
    mgr.tick_mix(&p, &base, 1.0, false, 1.0, None, None);
    assert_eq!(jobs.lock().unwrap().len(), 1);
    assert_eq!(out.started().len(), 1);

    mgr.preview_once(&p, "fire", &base).unwrap();
    assert_eq!(out.started().len(), 2);
}

#[test]
fn presence_proximity_lifts_volume_live_and_empty_room_fades_out() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("purr.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out.clone(), dir.path().join("cache"));
    let mut p = demo_project();
    p.ambient.sound_level = 0.6;
    let c = p.surfaces[0].warp.centre();
    put_sound(&mut p, "mote", &wav, 1.0);

    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(out.started().len(), 1);

    mgr.set_presence(1.0, Some([c.x, c.y]));
    mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
    assert_eq!(out.started().len(), 1);
    assert!(out.volume_changes().iter().any(|v| *v > 0.7));

    mgr.set_presence(0.0, None);
    mgr.tick_mix(&p, dir.path(), 1.0, false, 0.5, None, None);
    assert!(mgr.sounding().is_empty());
    assert!(out.volume_changes().contains(&0.0));
}

#[test]
fn voice_ducking_attenuates_ambient_to_35_percent_and_returns_smoothly() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("rain.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out.clone(), dir.path().join("cache"));
    let mut p = demo_project();
    p.ambient.sound_level = 1.0;
    put_sound(&mut p, "rain", &wav, 1.0);

    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(out.started().len(), 1);
    mgr.set_voice_duck(true);
    assert!(out
        .volume_changes()
        .iter()
        .any(|v| (*v - crate::voice::DUCK_SCALE).abs() < 0.02));
    mgr.set_voice_duck(false);
    assert!(out.volume_changes().iter().any(|v| (*v - 1.0).abs() < 0.02));
}

#[test]
fn track_updates_live_place_and_lowpass_without_restarting_or_rebaking() {
    let out = Arc::new(crate::audio::player::FakeOut::new(0.0));
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("steps.wav");
    let track_path = dir.path().join("track.json");
    std::fs::write(&wav, b"RIFF").unwrap();
    std::fs::write(
        &track_path,
        r#"[{"t":0.0,"x":0.0,"y":500.0,"scale":1.0,"visible":true},{"t":1.0,"x":1920.0,"y":500.0,"scale":0.42,"visible":false}]"#,
    )
    .unwrap();
    let bakes = Arc::new(Mutex::new(0usize));
    let bakes_c = Arc::clone(&bakes);
    let mut mgr = AmbientSound::new(
        out.clone(),
        Arc::new(move |j| {
            *bakes_c.lock().unwrap() += 1;
            std::fs::create_dir_all(j.output.parent().unwrap()).unwrap();
            std::fs::write(&j.output, b"RIFF").unwrap();
            Ok(())
        }),
        dir.path().join("cache"),
    );
    let mut p = demo_project();
    let mut piece = Piece::new("pet", &p.surfaces[0].id, &p.sources[0].id);
    let mut ps = PieceSound::new(&wav);
    ps.track = Some(track_path);
    piece.sound = Some(ps);
    p.ambient.put(piece);

    out.set_now(0.0);
    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(out.started().len(), 1);
    assert_eq!(*bakes.lock().unwrap(), 1);
    assert!(out.places().first().is_some_and(|pl| pl.round < 0.0));

    out.set_now(0.8);
    mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
    assert_eq!(out.started().len(), 1);
    assert_eq!(*bakes.lock().unwrap(), 1);
    assert!(out.places().last().is_some_and(|pl| pl.round > 0.0));
}

#[test]
fn part_cross_minutes_scales_day_part_fade_duration() {
    let out = Arc::new(crate::audio::player::FakeOut::default());
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("rain.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out.clone(), dir.path().join("cache"));
    let mut p = demo_project();
    p.ambient.part_cross_minutes = 2.0;
    put_sound(&mut p, "rain", &wav, 0.9);
    start_sounding(&mut mgr, &out, &p, dir.path());
    assert_eq!(out.started().len(), 1);

    p.ambient.pieces.clear();
    mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
    assert_eq!(mgr.sounding().len(), 0);
}

#[test]
fn a_sound_that_cannot_be_decoded_is_said_on_the_status_line_once() {
    // The system mixer decodes a sound on a thread of its own, after `start` has returned.
    let out = Arc::new(
        MixedAudioOut::headless(Arc::new(|_| {
            Err("ffmpeg decode failed: Invalid data found when processing input".to_string())
        }))
        .decoding_aside(),
    );
    let dir = tempfile::tempdir().unwrap();
    let wav = dir.path().join("hum.wav");
    std::fs::write(&wav, b"RIFF").unwrap();
    let mut mgr = dummy_mgr(out, dir.path().join("cache"));
    let mut p = demo_project();
    p.ambient.sound_level = 1.0;
    put_sound(&mut p, "hum", &wav, 1.0);

    // What the status line is given, frame after frame, as the editor takes it.
    let mut said = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(20);
    while mgr.died.get("hum").copied().unwrap_or(0) < TRIES {
        assert!(Instant::now() < deadline, "the sound was never given up");
        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        said.extend(mgr.trouble.take());
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..20 {
        mgr.tick_mix(&p, dir.path(), 1.0, false, 1.0, None, None);
        said.extend(mgr.trouble.take());
    }
    assert_eq!(
        said,
        vec!["ffmpeg decode failed: Invalid data found when processing input".to_string()],
        "said once, in the decoder's words, though the sound was tried {TRIES} times"
    );
}
