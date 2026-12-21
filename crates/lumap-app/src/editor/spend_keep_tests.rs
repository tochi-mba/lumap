use super::*;

const SPEND: Spend = Spend {
    day: 20_000,
    usd: 0.0125,
};

#[test]
fn the_spend_goes_in_and_what_the_frame_saved_meanwhile_stays() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    // On the disk: a setting saved after the frame's copy was taken.
    let on_disk = Settings {
        show_grid: !Settings::default().show_grid,
        ..Settings::default()
    };
    on_disk.save_to(&path).unwrap();
    merge_into(&path, SPEND, &Settings::default()).unwrap();
    let saved = Settings::load_from(&path).unwrap();
    assert_eq!(saved.show_grid, on_disk.show_grid);
    assert_eq!(saved.assistant.today_day, SPEND.day);
    assert!((saved.assistant.today_cost_usd - SPEND.usd).abs() < 1e-12);
    assert!(!dir.path().join(ASIDE).exists());
}

#[test]
fn with_no_settings_file_yet_the_frames_settings_are_written() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let frame = Settings {
        snap: !Settings::default().snap,
        ..Settings::default()
    };
    merge_into(&path, SPEND, &frame).unwrap();
    let saved = Settings::load_from(&path).unwrap();
    assert_eq!(saved.snap, frame.snap);
    assert_eq!(saved.assistant.today_day, SPEND.day);
}

#[test]
fn a_settings_file_that_cannot_be_read_is_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    std::fs::write(&path, "this is = = not toml").unwrap();
    assert!(merge_into(&path, SPEND, &Settings::default()).is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "this is = = not toml"
    );
}

#[test]
fn keeping_never_waits_and_only_the_newest_waiting_spend_is_written() {
    use std::sync::mpsc::channel;
    let (go, gate) = channel::<()>();
    let gate = Mutex::new(gate);
    let (said, heard) = channel::<Spend>();
    let said = Mutex::new(said);
    let mut keep = SpendKeep::with_writer(Arc::new(move |spend, _: &Settings| {
        said.lock().unwrap().send(spend).unwrap();
        let _ = gate.lock().unwrap().recv_timeout(Duration::from_secs(30));
        Ok(())
    }));
    let settings = Settings::default();
    let started = Instant::now();
    keep.keep(Spend { day: 1, usd: 0.1 }, &settings);
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(10)).unwrap(),
        Spend { day: 1, usd: 0.1 }
    );
    keep.keep(Spend { day: 1, usd: 0.2 }, &settings);
    keep.keep(Spend { day: 1, usd: 0.3 }, &settings);
    assert!(started.elapsed() < Duration::from_secs(5));
    go.send(()).unwrap();
    assert_eq!(
        heard.recv_timeout(Duration::from_secs(10)).unwrap(),
        Spend { day: 1, usd: 0.3 }
    );
    go.send(()).unwrap();
    assert!(heard.recv_timeout(Duration::from_millis(200)).is_err());
}

#[test]
fn closing_lets_the_waiting_spend_be_written() {
    let written = Arc::new(Mutex::new(Vec::new()));
    let into = Arc::clone(&written);
    let mut keep = SpendKeep::with_writer(Arc::new(move |spend, _: &Settings| {
        into.lock().unwrap().push(spend);
        Ok(())
    }));
    keep.keep(SPEND, &Settings::default());
    drop(keep);
    assert_eq!(written.lock().unwrap().last(), Some(&SPEND));
}
