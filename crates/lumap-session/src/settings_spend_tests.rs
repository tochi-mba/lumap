use super::*;

const SPEND: Spend = Spend {
    day: 20_000,
    usd: 0.0125,
};

fn settings_file() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    (dir, path)
}

#[test]
fn the_spend_goes_in_and_what_the_frame_saved_meanwhile_stays() {
    let (dir, path) = settings_file();
    let on_disk = Settings {
        show_grid: !Settings::default().show_grid,
        ..Settings::default()
    };
    on_disk.save_to(&path).unwrap();
    assert_eq!(
        merge_into(&path, SPEND, &Settings::default()),
        Ok(Kept::Written)
    );
    let saved = Settings::load_from(&path).unwrap();
    assert_eq!(saved.show_grid, on_disk.show_grid);
    assert_eq!(Spend::of(&saved), SPEND);
    assert!(!dir.path().join(ASIDE).exists());
}

#[test]
fn a_held_settings_file_is_never_written_and_the_spend_goes_beside_it() {
    let (_dir, path) = settings_file();
    std::fs::write(&path, "show_grid = true\n").unwrap();
    salvage::hold(&path);
    assert_eq!(
        merge_into(&path, SPEND, &Settings::default()),
        Ok(Kept::Side)
    );
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "show_grid = true\n"
    );
    assert_eq!(read_side(&path), Some(SPEND));
    // The next start takes it.
    let mut next = Settings::default();
    take_side(&mut next, &path, SPEND.day);
    assert_eq!(Spend::of(&next), SPEND);
}

#[test]
fn a_spend_never_goes_back_on_the_same_day() {
    let (_dir, path) = settings_file();
    let mut on_disk = Settings::default();
    on_disk.assistant.today_day = SPEND.day;
    on_disk.assistant.today_cost_usd = 0.05;
    on_disk.save_to(&path).unwrap();
    assert_eq!(
        merge_into(&path, SPEND, &Settings::default()),
        Ok(Kept::AlreadyThere)
    );
    let saved = Settings::load_from(&path).unwrap();
    assert!((saved.assistant.today_cost_usd - 0.05).abs() < 1e-12);
    // A new day starts again from nothing, which is not going back.
    let tomorrow = Spend {
        day: SPEND.day + 1,
        usd: 0.001,
    };
    assert_eq!(
        merge_into(&path, tomorrow, &Settings::default()),
        Ok(Kept::Written)
    );
    assert_eq!(Spend::of(&Settings::load_from(&path).unwrap()), tomorrow);
}

#[test]
fn a_file_with_a_byte_order_mark_is_read_as_the_start_reads_it() {
    let (_dir, path) = settings_file();
    std::fs::write(&path, b"\xEF\xBB\xBFshow_grid = true\n").unwrap();
    assert_eq!(
        merge_into(&path, SPEND, &Settings::default()),
        Ok(Kept::Written)
    );
    let saved = Settings::load_from(&path).unwrap();
    assert!(saved.show_grid);
    assert_eq!(Spend::of(&saved), SPEND);
}

#[test]
fn a_settings_file_that_cannot_be_read_is_left_alone() {
    let (_dir, path) = settings_file();
    std::fs::write(&path, "this is = = not toml").unwrap();
    assert!(matches!(
        merge_into(&path, SPEND, &Settings::default()),
        Err(NotKept::Unreadable(_))
    ));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "this is = = not toml"
    );
}

#[test]
fn with_no_settings_file_yet_the_frames_settings_are_written() {
    let (_dir, path) = settings_file();
    let frame = Settings {
        snap: !Settings::default().snap,
        ..Settings::default()
    };
    assert_eq!(merge_into(&path, SPEND, &frame), Ok(Kept::Written));
    assert_eq!(Settings::load_from(&path).unwrap().snap, frame.snap);
}

#[test]
fn the_side_file_loses_to_more_spent_in_the_settings() {
    let (_dir, path) = settings_file();
    write_side(&path, SPEND).unwrap();
    let mut settings = Settings::default();
    settings.assistant.today_day = SPEND.day;
    settings.assistant.today_cost_usd = 0.5;
    take_side(&mut settings, &path, SPEND.day);
    assert!((settings.assistant.today_cost_usd - 0.5).abs() < 1e-12);
}

#[test]
fn save_to_still_refuses_a_held_file() {
    let (_dir, path) = settings_file();
    std::fs::write(&path, "x = 1\n").unwrap();
    salvage::hold(&path);
    assert!(Settings::default().save_to(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "x = 1\n");
}

#[test]
fn a_rename_that_fails_leaves_the_settings_file_as_it_was() {
    let (_dir, path) = settings_file();
    std::fs::write(&path, "show_grid = true\n").unwrap();
    let tmp = write_temp(&path, b"show_grid = false\n").unwrap();
    // As a file another program holds open on Windows: the rename is refused.
    let refused = place_with(&tmp, &path, |_, _| {
        Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    });
    assert!(refused.is_err());
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "show_grid = true\n"
    );
    assert!(!tmp.exists());
}

#[test]
fn a_day_left_from_a_clock_set_forward_does_not_stop_the_spend_being_written() {
    let (_dir, path) = settings_file();
    let mut on_disk = Settings::default();
    on_disk.assistant.today_day = SPEND.day + 5;
    on_disk.assistant.today_cost_usd = 0.9;
    on_disk.save_to(&path).unwrap();
    assert_eq!(
        merge_into(&path, SPEND, &Settings::default()),
        Ok(Kept::Written)
    );
    assert_eq!(Spend::of(&Settings::load_from(&path).unwrap()), SPEND);
}

#[test]
fn a_side_file_from_a_future_day_is_never_taken() {
    let (_dir, path) = settings_file();
    let future = Spend {
        day: SPEND.day + 3,
        usd: 0.01,
    };
    write_side(&path, future).unwrap();
    let mut settings = Settings::default();
    settings.assistant.today_day = SPEND.day;
    settings.assistant.today_cost_usd = 0.04;
    take_side(&mut settings, &path, SPEND.day);
    assert_eq!(
        Spend::of(&settings),
        Spend {
            day: SPEND.day,
            usd: 0.04
        }
    );
}

#[test]
fn a_side_file_older_than_the_settings_day_is_never_taken() {
    let (_dir, path) = settings_file();
    write_side(
        &path,
        Spend {
            day: SPEND.day - 1,
            usd: 0.5,
        },
    )
    .unwrap();
    let mut settings = Settings::default();
    settings.assistant.today_day = SPEND.day;
    settings.assistant.today_cost_usd = 0.01;
    take_side(&mut settings, &path, SPEND.day);
    assert!((settings.assistant.today_cost_usd - 0.01).abs() < 1e-12);
}
