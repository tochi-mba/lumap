//! A pack holds what the show plays and nothing else, is whole or not there, and is never
//! written over or outside what it was told.

use super::*;
use crate::state::Editor;
use lumap_core::beatmap::SongBeat;
use lumap_core::project::ambient_sound::PieceSound;
use lumap_core::project::{demo_project, WidgetConfig};
use lumap_core::soundtrack::Track;

fn put(at: &Path, what: &str) -> String {
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(at, what).unwrap();
    at.to_string_lossy().into_owned()
}

fn image(id: &str, path: &str) -> Source {
    Source {
        id: id.into(),
        kind: SourceKind::Image { path: path.into() },
    }
}

fn show(project: Project, file: &Path) -> Show {
    Show {
        project,
        file: Some(file.to_path_buf()),
        newer: None,
    }
}

/// Every file under `dir`, named from it, in order, with what it says.
fn everything(dir: &Path) -> Vec<(String, String)> {
    fn walk(dir: &Path, inside: &str, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = format!("{inside}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out);
            } else {
                let what = std::fs::read(entry.path()).unwrap();
                out.push((name, String::from_utf8_lossy(&what).into_owned()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, "", &mut out);
    out.sort();
    out
}

fn path_of(project: &Project, id: &str) -> String {
    let kind = &project.source(id).unwrap().kind;
    kind.path().unwrap().to_string()
}

#[test]
fn everything_a_show_plays_goes_and_is_named_from_the_pack() {
    let dir = tempfile::tempdir().unwrap();
    let (home, elsewhere) = (dir.path().join("home"), dir.path().join("elsewhere"));
    put(&home.join("clips/a.png"), "one");
    let outside = put(&elsewhere.join("a.png"), "two");
    put(&elsewhere.join("run/f1.png"), "frame 1");
    put(&elsewhere.join("run/f2.jpg"), "frame 2");
    put(&elsewhere.join("run/notes.txt"), "private");
    let song = put(&elsewhere.join("song.mp3"), "la");
    let bird = put(&elsewhere.join("bird.wav"), "tweet");
    let track = put(&elsewhere.join("bird.json"), "[]");

    let mut project = demo_project();
    project.name = "Bedroom show".into();
    project.sources.extend([
        image("near", "clips/a.png"),
        image("far", &outside),
        image("again", "../elsewhere/a.png"),
        Source {
            id: "run".into(),
            kind: SourceKind::Sequence {
                path: elsewhere.join("run").to_string_lossy().into_owned(),
                fps: 25.0,
                playback: lumap_core::project::Playback::default(),
            },
        },
    ]);
    project.soundtrack.tracks.push(Track {
        path: song.clone(),
        title: String::new(),
        seconds: 9.0,
    });
    project.beatmap.set(SongBeat {
        path: song.clone(),
        bpm: 120.0,
        ..SongBeat::default()
    });
    project.beatmap.made_from = Some(project.beatmap.fingerprint(&project.soundtrack));
    let mut heard = Piece::new("bird", "s", "near");
    let mut sound = PieceSound::new(bird.as_str());
    sound.track = Some(track.into());
    heard.sound = Some(sound);
    let mut hearth = Piece::new("hearth", "s", "near");
    hearth.sound = Some(PieceSound::new("soundscape:hearth"));
    project.ambient.pieces = vec![heard, hearth];
    let file = home.join("gala.lumap.toml");
    project.save(&file).unwrap();
    let before = everything(dir.path());

    let plan = Plan::of(&show(project, &file), false);
    assert_eq!(plan.missing, Vec::<String>::new());
    assert!(
        plan.summary().starts_with("Bedroom show: 8 files, "),
        "{}",
        plan.summary()
    );
    assert_eq!(everything(dir.path()), before, "looking writes nothing");
    let to = dir.path().join("out");
    let progress = Progress::default();
    write(&plan, &to, &progress).unwrap();
    assert_eq!(progress.done.load(Ordering::Relaxed), plan.bytes());

    let packed: Vec<(String, String)> = everything(&to)
        .into_iter()
        .filter(|(name, _)| name != "gala.lumap.toml")
        .collect();
    let want = [
        ("media/a (2).png", "two"),
        ("media/a.png", "one"),
        ("media/bird.json", "[]"),
        ("media/bird.wav", "tweet"),
        ("media/run/f1.png", "frame 1"),
        ("media/run/f2.jpg", "frame 2"),
        ("media/song.mp3", "la"),
    ]
    .map(|(name, what)| (name.to_string(), what.to_string()));
    assert_eq!(packed, want);

    let sent = Project::load(&to.join("gala.lumap.toml")).unwrap();
    assert_eq!(path_of(&sent, "near"), "media/a.png");
    assert_eq!(path_of(&sent, "far"), "media/a (2).png");
    assert_eq!(path_of(&sent, "again"), "media/a (2).png", "one copy of it");
    assert_eq!(path_of(&sent, "run"), "media/run");
    assert_eq!(sent.soundtrack.tracks[0].path, "media/song.mp3");
    let sounds: Vec<_> = sent
        .ambient
        .pieces
        .iter()
        .map(|p| p.sound.clone().unwrap())
        .collect();
    assert_eq!(sounds[0].path, Path::new("media/bird.wav"));
    assert_eq!(
        sounds[0].track.as_deref(),
        Some(Path::new("media/bird.json"))
    );
    assert_eq!(sounds[1].path, Path::new("soundscape:hearth"));
    // The song's beat still belongs to it, and the made show is not called out of date.
    let beat = sent.beatmap.song("media/song.mp3").unwrap();
    assert!((beat.bpm - 120.0).abs() < 1e-9);
    assert!(!sent.beatmap.stale(&sent.soundtrack));
    // The show that was packed, and all beside it, is as it was.
    std::fs::remove_dir_all(&to).unwrap();
    assert_eq!(everything(dir.path()), before);
}

#[test]
fn a_pack_never_goes_over_something_that_is_there() {
    let dir = tempfile::tempdir().unwrap();
    let plan = Plan::of(
        &show(demo_project(), &dir.path().join("gala.lumap.toml")),
        false,
    );
    let first = plan.free_folder(dir.path());
    assert_eq!(first, dir.path().join("gala pack"));
    put(&first.join("mine.txt"), "mine");
    let why = write(&plan, &first, &Progress::default()).unwrap_err();
    assert!(why.contains("something at"), "{why}");
    // An empty folder and a file are something too.
    std::fs::create_dir(dir.path().join("empty")).unwrap();
    put(&dir.path().join("file"), "mine");
    for there in ["empty", "file"] {
        assert!(write(&plan, &dir.path().join(there), &Progress::default()).is_err());
    }
    let want = [("file", "mine"), ("gala pack/mine.txt", "mine")]
        .map(|(name, what)| (name.to_string(), what.to_string()));
    assert_eq!(everything(dir.path()), want);
    // The next free name is offered instead, and a folder that is not there is not made.
    assert_eq!(
        plan.free_folder(dir.path()),
        dir.path().join("gala pack (2)")
    );
    assert!(write(&plan, &dir.path().join("no/such"), &Progress::default()).is_err());
    assert!(!dir.path().join("no").exists());
}

#[test]
fn a_pack_that_is_stopped_or_fails_leaves_nothing_behind() {
    let dir = tempfile::tempdir().unwrap();
    let photo = put(&dir.path().join("a.png"), "one");
    let other = put(&dir.path().join("b.png"), "two");
    let mut project = demo_project();
    project
        .sources
        .extend([image("a", &photo), image("b", &other)]);
    let out = dir.path().join("out");
    std::fs::create_dir(&out).unwrap();
    let plan = Plan::of(&show(project, &dir.path().join("x.lumap.toml")), false);

    let progress = Progress::default();
    progress.stop.store(true, Ordering::Relaxed);
    let why = write(&plan, &out.join("pack"), &progress).unwrap_err();
    assert_eq!(why, STOPPED);
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);

    // Gone since the summary: the first file is copied already when this one fails.
    std::fs::remove_file(&other).unwrap();
    let progress = Progress::default();
    let why = write(&plan, &out.join("pack"), &progress).unwrap_err();
    assert!(why.contains("b.png cannot be packed"), "{why}");
    assert_eq!(progress.done.load(Ordering::Relaxed), 3, "a.png was copied");
    assert_eq!(std::fs::read_dir(&out).unwrap().count(), 0);
}

#[test]
fn no_name_in_a_show_leads_out_of_the_pack() {
    for (name, want) in [
        ("..", "file"),
        ("../../x", ".._.._x"),
        ("..\\x.png", ".._x.png"),
        ("/etc/x", "_etc_x"),
        ("C:\\x", "C__x"),
        ("CON", "_CON"),
        ("nul.png", "_nul.png"),
        ("a.png. .", "a.png"),
        (" ", "file"),
        ("a\u{0}b\n.png", "a_b_.png"),
    ] {
        assert_eq!(plain_name(name), want, "{name:?}");
    }
    assert!(plain_name(&"x".repeat(900)).len() <= LONGEST);

    // A show whose own name, projectors and missing media all climb.
    let dir = tempfile::tempdir().unwrap();
    let canary = dir.path().join("Pictures");
    put(&canary.join("mine.txt"), "mine");
    put(&dir.path().join("sent/s/scan.toml"), "scan");
    let mut project = demo_project();
    project.name = "../../Pictures".into();
    for output in &mut project.outputs {
        output.scan = Some("s".into());
    }
    project.outputs[0].id = "../../Pictures".into();
    let good = project.outputs[1].id.clone();
    project.sources.push(image("up", "../../../Pictures"));
    let mut sent = show(project, &dir.path().join("sent/gala.lumap.toml"));
    let plan = Plan::of(&sent, true);
    let to = dir.path().join("deep/er/pack");
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    write(&plan, &to, &Progress::default()).unwrap();
    let names: Vec<String> = everything(dir.path()).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "Pictures/mine.txt".to_string(),
            "deep/er/pack/gala.lumap.toml".to_string(),
            format!("deep/er/pack/gala.scan/{good}/scan.toml"),
            "sent/s/scan.toml".to_string(),
        ]
    );
    assert!(plan.missing.iter().any(|m| m.contains("the scan of ../")));
    // Never saved: its name is all there is to call the file by.
    sent.file = None;
    assert_eq!(
        Plan::of(&sent, false).show_file(),
        ".._.._Pictures.lumap.toml"
    );

    // Nor would one get out that was not made here.
    let mut bad = plan;
    bad.files = vec![Copying {
        from: canary.join("mine.txt"),
        to: "../stolen.txt".into(),
        bytes: 4,
    }];
    let to = dir.path().join("bad");
    let why = write(&bad, &to, &Progress::default()).unwrap_err();
    assert!(why.contains("not a name"), "{why}");
    assert!(!to.exists() && !dir.path().join("stolen.txt").exists());
}

#[test]
fn only_media_goes_and_what_cannot_is_said_without_telling_where_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let key = put(&dir.path().join("secret/id_rsa"), "PRIVATE");
    let list = put(&dir.path().join("secret/todo.txt"), "PRIVATE");
    let photos = dir.path().join("secret").to_string_lossy().into_owned();
    let gone = dir.path().join("secret/holiday.mp4");
    let gone = gone.to_string_lossy().into_owned();
    let mut project = demo_project();
    let widget = |id: &str, path: &str| Source {
        id: id.into(),
        kind: SourceKind::Widget(WidgetConfig {
            path: path.into(),
            ..WidgetConfig::default()
        }),
    };
    project.sources.extend([
        image("key", &key),
        image("gone", &gone),
        image("web", "https://me:pw@example.invalid/x.png?token=abc"),
        image("share", "\\\\nas\\films\\y.png"),
        widget("todo", &list),
        widget("photos", &photos),
    ]);
    project.companion.avatar_path.clone_from(&key);
    project.followers.grab.custom_grab_sound = Some(key.clone());
    project.followers.grab.gyro_audio.custom_loop_path = Some(key.clone());
    let mut piece = Piece::new("clock", "s", "todo");
    piece.audio.custom_chime_path = Some(key.clone());
    project.ambient.pieces.push(piece);
    // A saved room keeps pieces of its own.
    let room = lumap_core::ambient_snapshots::capture_custom_atmosphere(&project, "Mine", &[]);
    write_custom_atmospheres(&mut project, &[room]);

    let plan = Plan::of(&show(project, &dir.path().join("x.lumap.toml")), true);
    assert_eq!(plan.files, []);
    let missing = plan.missing_words().unwrap();
    assert!(missing.starts_with("4 files cannot be packed"), "{missing}");
    for name in ["id_rsa (", "holiday.mp4 (not found)", "x.png (", "y.png ("] {
        assert!(missing.contains(name), "{missing}");
    }
    let left = plan.left_out.join(" ");
    for what in [
        "files of todo",
        "files of photos",
        "companion's face",
        "clock",
        "controller",
    ] {
        assert!(left.contains(what), "{what}: {left}");
    }
    let to = dir.path().join("pack");
    write(&plan, &to, &Progress::default()).unwrap();
    let packed = everything(&to);
    assert_eq!(packed.len(), 1, "only the show file");
    let secret = dir.path().to_string_lossy().into_owned();
    for told in [
        secret.as_str(),
        "secret",
        "PRIVATE",
        "token=",
        "pw@",
        "films",
    ] {
        assert!(!packed[0].1.contains(told), "{told} is in the pack");
        assert!(!missing.contains(told), "{told} is in {missing}");
    }
    let sent = Project::load(&to.join("x.lumap.toml")).unwrap();
    assert_eq!(path_of(&sent, "gone"), "media/holiday.mp4");
}

#[test]
fn a_scan_goes_only_when_asked_and_never_with_its_photos() {
    let dir = tempfile::tempdir().unwrap();
    let scan = dir.path().join("gala.scan/left");
    put(&scan.join("scan.toml"), "scan");
    put(&scan.join("black.png"), "dark room");
    put(&scan.join("tape/one.png"), "photo of the room");
    put(&dir.path().join("gala.scan/walkaround/a.png"), "photo");
    let mut project = demo_project();
    project.outputs[0].id = "left".into();
    project.outputs[0].scan = Some("gala.scan/left".into());
    project.outputs[1].scan = None;
    project.walkaround = Some("gala.scan/walkaround".into());
    let show = show(project, &dir.path().join("gala.lumap.toml"));

    let without = Plan::of(&show, false);
    assert_eq!(without.scan_bytes, Some(13));
    assert_eq!(without.files, []);
    write(&without, &dir.path().join("a"), &Progress::default()).unwrap();
    let sent = Project::load(&dir.path().join("a/gala.lumap.toml")).unwrap();
    assert_eq!((&sent.outputs[0].scan, &sent.walkaround), (&None, &None));

    let with = Plan::of(&show, true);
    let to = dir.path().join("b");
    write(&with, &to, &Progress::default()).unwrap();
    let names: Vec<String> = everything(&to).into_iter().map(|(n, _)| n).collect();
    assert_eq!(
        names,
        [
            "gala.lumap.toml",
            "gala.scan/left/black.png",
            "gala.scan/left/scan.toml"
        ]
    );
    let sent = Project::load(&to.join("gala.lumap.toml")).unwrap();
    assert_eq!(sent.outputs[0].scan.as_deref(), Some("gala.scan/left"));
    assert_eq!(sent.walkaround, None);
}

#[test]
fn an_unsaved_change_goes_along_and_the_open_show_stays_as_it_is() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("gala.lumap.toml");
    demo_project().save(&file).unwrap();
    let on_disk = std::fs::read(&file).unwrap();
    let mut e = Editor::open(&file).unwrap();
    e.edit(|p| p.name = "Later".into());
    let before = e.project.clone();
    let to = dir.path().join("pack");
    let plan = Plan::of(&e.show_to_send().unwrap(), false);
    write(&plan, &to, &Progress::default()).unwrap();
    let sent = Project::load(&to.join("gala.lumap.toml")).unwrap();
    assert_eq!(sent.name, "Later");
    assert_eq!(e.project, before);
    assert_eq!(e.path.as_deref(), Some(file.as_path()));
    assert!(e.dirty);
    assert_eq!(std::fs::read(&file).unwrap(), on_disk);
}

#[test]
fn a_scan_that_names_the_shows_own_folder_takes_nothing_along() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    put(&dir.path().join("scan.toml"), "scan");
    put(&home.join("scan.toml"), "scan");
    put(&home.join("diary.txt"), "private");
    for name in [".", "..", "../home"] {
        let mut project = demo_project();
        project.outputs[0].scan = Some(name.into());
        let plan = Plan::of(&show(project, &home.join("gala.lumap.toml")), true);
        assert_eq!(plan.files, [], "{name}");
        assert_eq!(plan.missing.len(), 1, "{name}: {:?}", plan.missing);
    }
}
