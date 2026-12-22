use super::ambient::{Content, Put};
use super::keep::{kept_when_live, SETTLE_SECONDS};
use super::*;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Source};
use lumap_sources::live_input::camera::FakeCamera;

fn patch(a: &str, v: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(a).unwrap(),
        value: v,
    }
}

/// The demo show, saved, and an editor on it.
fn saved() -> (tempfile::TempDir, PathBuf, Editor) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room.lumap.toml");
    demo_project().save(&path).unwrap();
    let e = Editor::open(&path).unwrap();
    (dir, path, e)
}

fn on_disk(path: &Path) -> Project {
    Project::load(path).unwrap()
}

/// The phone is asleep: no camera answers at all.
fn asleep() -> Arc<FakeCamera> {
    Arc::new(FakeCamera::stepped(
        Vec::new(),
        Arc::new(|_| lumap_sources::Frame::solid(4, 4, [255; 4])),
    ))
}

const WIDTH: &str = "/output/left/blend/right/width";

#[test]
fn a_soft_edge_set_live_is_in_the_show_file_once_it_settles() {
    let (_dir, path, mut e) = saved();
    e.enter_show_mode();
    // a fader moved through several values: only the last is kept, and written once
    for (t, w) in [(10.0, 0.25), (10.5, 0.3), (11.0, 0.35)] {
        assert!(e.handle_control(&patch(WIDTH, ParamValue::Number(w)), t));
    }
    assert!(e.kept.waiting());
    assert!(!e.write_kept(11.0 + SETTLE_SECONDS - 0.1), "still moving");
    assert_eq!(on_disk(&path).outputs[0].blend.right.width, 0.2);
    assert!(e.write_kept(11.0 + SETTLE_SECONDS));
    assert!(!e.kept.waiting());
    assert_eq!(on_disk(&path).outputs[0].blend.right.width, 0.35);
    assert!(!e.dirty, "the file now holds everything the editor does");
    assert!(!e.write_kept(100.0), "nothing more to write");
    // what the show reopens with after a restart
    let again = Editor::open(&path).unwrap();
    assert_eq!(again.project.outputs[0].blend.right.width, 0.35);
}

#[test]
fn only_projector_settings_are_kept_and_unsaved_edits_stay_unsaved() {
    let (_dir, path, mut e) = saved();
    assert!(e.edit(|p| p.name = "not saved yet".into()));
    e.enter_show_mode();
    assert!(e.handle_control(&patch("/show/master", ParamValue::Number(0.4)), 1.0));
    assert!(!e.kept.waiting(), "the master is the moment, not the rig");
    assert!(e.handle_control(
        &patch("/output/right/brightness", ParamValue::Number(0.8)),
        1.0
    ));
    assert!(e.write_kept(f64::INFINITY));
    let file = on_disk(&path);
    assert_eq!(file.outputs[1].color.brightness, 0.8);
    assert_eq!(file.master, 1.0);
    assert_ne!(file.name, "not saved yet");
    assert!(e.dirty, "the editor still holds changes the file does not");
    assert!(kept_when_live(&patch(WIDTH, ParamValue::Number(0.1))));
    assert!(!kept_when_live(&patch(
        "/surface/logo/opacity",
        ParamValue::Number(0.1)
    )));
}

#[test]
fn edits_nobody_saved_are_offered_after_a_crash_in_a_show_with_what_was_changed_live() {
    let (_dir, path, mut e) = saved();
    assert!(e.edit(|p| p.name = "not saved yet".into()));
    e.enter_show_mode();
    assert!(e.handle_control(
        &patch("/output/right/brightness", ParamValue::Number(0.8)),
        1.0
    ));
    assert!(e.write_kept(f64::INFINITY));
    // lumap is gone without closing: the next start
    drop(e);
    let auto = autosave::recoverable(&path).unwrap();
    let mut back = Editor::open(&path).unwrap();
    assert_ne!(back.project.name, "not saved yet");
    back.recovery = Some(auto);
    assert!(back.recover());
    assert_eq!(back.project.name, "not saved yet");
    assert_eq!(back.project.outputs[1].color.brightness, 0.8);
}

#[test]
fn going_live_with_nothing_unsaved_leaves_no_autosave() {
    let (_dir, path, mut e) = saved();
    e.enter_show_mode();
    assert!(e.handle_control(&patch(WIDTH, ParamValue::Number(0.35)), 1.0));
    assert!(e.write_kept(f64::INFINITY));
    assert!(!autosave::autosave_path(&path).exists());
}

#[test]
fn leaving_show_mode_writes_at_once_and_editing_keeps_nothing_by_itself() {
    let (_dir, path, mut e) = saved();
    assert!(e.handle_control(&patch(WIDTH, ParamValue::Number(0.5)), 1.0));
    assert!(
        !e.kept.waiting(),
        "outside show mode a value is an unsaved change"
    );
    e.enter_show_mode();
    assert!(e.handle_control(&patch(WIDTH, ParamValue::Number(0.45)), 2.0));
    e.exit_show_mode();
    assert_eq!(on_disk(&path).outputs[0].blend.right.width, 0.45);

    // a show with no file has nowhere to keep it
    let mut untitled = Editor::new(demo_project(), None);
    untitled.enter_show_mode();
    assert!(untitled.handle_control(&patch(WIDTH, ParamValue::Number(0.45)), 2.0));
    assert!(!untitled.kept.waiting());
}

#[test]
fn a_show_file_that_cannot_be_written_says_so_and_drops_nothing_else() {
    let (dir, path, mut e) = saved();
    e.enter_show_mode();
    assert!(e.handle_control(&patch(WIDTH, ParamValue::Number(0.3)), 1.0));
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(!e.write_kept(f64::INFINITY));
    assert!(e.status.contains("not saved"), "{}", e.status);
    assert!(e.show_mode);
    drop(dir);
}

#[test]
fn starting_with_the_computer_goes_live_with_the_ambient_scene_and_never_waits_for_the_camera() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("room.lumap.toml");
    let mut show = demo_project();
    show.camera.device = "Phone".into();
    show.sources.push(Source {
        id: "phone".into(),
        kind: SourceKind::Camera {
            device: "Phone".into(),
        },
    });
    show.save(&path).unwrap();
    let mut e = Editor::open_with(&path, asleep()).unwrap();
    e.ambient_put(Put {
        id: String::new(),
        surface: "wall-left".into(),
        content: Content::Source("phone".into()),
        opacity: None,
        blend: None,
        hours: None,
        sound: None,
    })
    .unwrap();
    e.save().unwrap();
    let mut e = Editor::open_with(&path, asleep()).unwrap();
    assert!(
        !e.project.ambient.enabled,
        "a scene that does not come by itself"
    );

    e.start_up();
    assert!(e.show_mode);
    assert_eq!(e.open_outputs, ["left", "right"]);
    assert!(e.status.contains("started with the computer"));
    let started = Instant::now();
    let mut t = 0.0;
    while t < 10.0 {
        e.sources.poll_at(t);
        e.tick_show(t);
        t += 0.1;
    }
    assert!(
        started.elapsed() < std::time::Duration::from_secs(5),
        "nothing waited"
    );
    assert_eq!(e.ambient_mix(), 1.0, "the scene is up without the camera");
    assert!(
        e.sources.standby("phone").is_some(),
        "the camera is still being tried"
    );
}

#[test]
fn an_ambient_piece_put_live_is_in_the_show_file_after_a_restart() {
    let (_dir, path, mut e) = saved();
    e.enter_show_mode();
    let piece = e
        .ambient_put(Put {
            id: "wind".into(),
            surface: "wall-left".into(),
            content: Content::Kind(SourceKind::Clock {
                face: lumap_core::project::ClockFace::Digital,
                seconds: false,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            }),
            opacity: Some(0.7),
            blend: None,
            hours: None,
            sound: Some(Some(lumap_core::project::ambient_sound::PieceSound::new(
                "wind.wav",
            ))),
        })
        .unwrap();
    assert!(e.kept.waiting());
    assert!(e.write_kept(f64::INFINITY));
    let after = Editor::open(&path).unwrap();
    let kept = after.project.ambient.piece(&piece).unwrap();
    assert_eq!(kept.opacity, 0.7);
    assert_eq!(kept.sound.as_ref().unwrap().path, Path::new("wind.wav"));
    assert!(
        after.project.source(&kept.source).is_some(),
        "the clock made for the piece is kept with it"
    );
    // Muting live is kept too.
    e.ambient_settings(|a| a.sound = false);
    assert!(e.write_kept(f64::INFINITY));
    assert!(!on_disk(&path).ambient.sound);
}

#[test]
fn hands_turned_off_live_are_off_after_a_restart() {
    let (_dir, path, mut e) = saved();
    e.enter_show_mode();
    assert!(e.toggle_hands(10.0));
    assert!(!e.hands_on());
    assert!(!e.history.can_undo(), "nothing for Undo to bring back");
    assert!(e.write_kept(10.0 + SETTLE_SECONDS));
    assert!(on_disk(&path).camera.hands_off);
    let mut again = Editor::open(&path).unwrap();
    assert!(!again.hands_on());
    // On again, live, is kept the same way.
    again.enter_show_mode();
    assert!(again.toggle_hands(1.0));
    assert!(again.write_kept(f64::INFINITY));
    assert!(!on_disk(&path).camera.hands_off);
}
