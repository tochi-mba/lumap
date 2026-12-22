//! Files that are dropped, picked or pasted go where they were let go, in one undo step, and
//! say so.

use super::*;
use lumap_core::project::{demo_project, FitMode};

struct Rig {
    e: Editor,
    dir: tempfile::TempDir,
}

/// The demo show (`left`: wall-left; `right`: wall-right and logo) and a folder of its own.
fn rig() -> Rig {
    Rig {
        e: Editor::new(demo_project(), None),
        dir: tempfile::tempdir().unwrap(),
    }
}

impl Rig {
    fn photo(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        // No alpha: a JPEG cannot be written with one.
        image::RgbImage::from_pixel(40, 30, image::Rgb([9, 80, 200]))
            .save(&path)
            .unwrap();
        path
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn shows(&self, surface: &str) -> String {
        self.e.project.surface(surface).unwrap().source.clone()
    }
}

fn on(surface: &str) -> Place {
    Place::Surface(surface.into())
}

#[test]
fn a_photo_goes_on_the_surface_it_was_let_go_on_and_one_undo_brings_the_old_picture_back() {
    let mut r = rig();
    let photo = r.photo("beach.jpg");
    let before = r.e.project.clone();
    let steps = r.e.history.undo_len();
    // What is selected does not matter: the place does.
    r.e.selection = Selection::Output("left".into());
    assert_eq!(
        r.e.put_files(&[photo], &on("logo"), Several::OneAfterAnother),
        1
    );
    assert_eq!(r.shows("logo"), "beach");
    assert_eq!(
        r.e.project.surfaces.len(),
        3,
        "no new surface over the wall"
    );
    let logo = r.e.project.surface("logo").unwrap();
    assert_eq!(logo.fit.mode, FitMode::Fill, "it keeps its shape");
    assert_eq!(logo.warp, before.surface("logo").unwrap().warp);
    assert_eq!(r.e.selected_surfaces(), ["logo"]);
    assert_eq!(
        r.e.status,
        "beach is on logo, in place of bars. Undo brings that back."
    );
    assert_eq!(r.e.history.undo_len(), steps + 1);
    assert!(r.e.undo());
    assert_eq!(r.e.project, before);
}

#[test]
fn a_locked_surface_takes_a_photo_and_keeps_its_place() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    r.e.project.surface_mut("logo").unwrap().locked = true;
    let warp = r.e.project.surface("logo").unwrap().warp.clone();
    r.e.put_files(&[photo], &on("logo"), Several::OneAfterAnother);
    assert_eq!(r.e.would_go(&on("logo")), "onto logo");
    let logo = r.e.project.surface("logo").unwrap();
    assert_eq!(logo.source, "beach");
    assert!(logo.locked && logo.warp == warp);
}

#[test]
fn between_the_surfaces_a_new_one_is_made_there() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    let place = Place::Between {
        output: "right".into(),
        at: Vec2::new(0.5, 0.4),
    };
    assert_eq!(r.e.would_go(&place), "onto a new surface here");
    r.e.put_files(
        std::slice::from_ref(&photo),
        &place,
        Several::OneAfterAnother,
    );
    let made = r.e.project.surface("beach-surface").unwrap();
    assert_eq!(made.output, "right");
    assert!(made.warp.centre().distance(Vec2::new(0.5, 0.4)) < 1e-9);
    let corners = made.warp.outer_corners();
    assert!(corners[1].x - corners[0].x < 0.5, "not the whole projector");
    // In a corner it is moved in, not cut off.
    let out = r.e.project.output("right").unwrap();
    for c in around(Vec2::new(0.0, 1.0), out) {
        assert!((-1e-9..=1.0 + 1e-9).contains(&c.x) && (-1e-9..=1.0 + 1e-9).contains(&c.y));
    }
    // A projector with nothing on it gives a photo all of its picture.
    r.e.edit(|p| p.surfaces.clear());
    assert_eq!(r.e.would_go(&place), "over all of right");
    r.e.put_files(&[photo], &place, Several::OneAfterAnother);
    let made = &r.e.project.surfaces[0];
    assert_eq!(made.warp, WarpKind::default());
}

#[test]
fn add_media_goes_on_the_selection_and_with_none_into_the_library() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    let one = Several::OneAfterAnother;
    r.e.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    r.e.extra_selected = vec!["logo".into()];
    r.e.put_files(std::slice::from_ref(&photo), &Place::Selected, one);
    assert_eq!(r.shows("wall-left"), "beach");
    assert_eq!(r.shows("logo"), "beach");
    assert_eq!(r.e.status, "beach is on wall-left, logo.");
    assert_eq!(r.e.selected_surfaces(), ["wall-left", "logo"]);

    // Nothing selected and the wall is mapped: nothing on it changes.
    r.e.selection = Selection::None;
    r.e.extra_selected.clear();
    let surfaces = r.e.project.surfaces.clone();
    assert_eq!(r.e.would_go(&Place::Selected), "into the Library");
    r.e.put_files(std::slice::from_ref(&photo), &Place::Selected, one);
    assert_eq!(r.e.project.surfaces, surfaces);
    assert_eq!(
        r.e.status,
        "beach-2 is in the Library. Drag from there onto a surface."
    );

    // A selected projector gives it all of its picture, as it always did.
    r.e.selection = Selection::Output("right".into());
    r.e.put_files(&[photo], &Place::Selected, one);
    let made = r.e.project.surface("beach-3-surface").unwrap();
    assert_eq!(
        (made.output.as_str(), &made.warp),
        ("right", &WarpKind::default())
    );
}

#[test]
fn several_files_take_turns_in_one_place() {
    let mut r = rig();
    let files = ["a.png", "b.png", "c.png"].map(|n| r.photo(n));
    let steps = r.e.history.undo_len();
    assert_eq!(
        r.e.put_files(&files, &on("logo"), Several::OneAfterAnother),
        3
    );
    let shown = r.shows("logo");
    assert_eq!(shown, "a-and-2-more");
    let SourceKind::Turns(turns) = &r.e.project.source(&shown).unwrap().kind else {
        panic!("{shown} takes no turns");
    };
    assert_eq!(turns.of, ["a", "b", "c"]);
    let now = r.e.sources.time();
    assert_eq!(
        r.e.project.turn_at(&shown, now).now,
        "a",
        "the first is first"
    );
    assert_eq!(
        r.e.status,
        "3 files are on logo, one after another, in place of bars. Undo brings that back."
    );
    assert_eq!(r.e.history.undo_len(), steps + 1);
    assert!(r.e.project.validate().iter().all(|i| !i.error));
}

#[test]
fn one_on_each_starts_where_they_were_let_go_and_goes_from_left_to_right() {
    let mut r = rig();
    assert_eq!(r.e.one_on_each(&on("logo")), ["logo", "wall-right"]);
    assert_eq!(r.e.one_on_each(&on("wall-left")), ["wall-left"]);
    let files = ["a.png", "b.png", "c.png"].map(|n| r.photo(n));
    let left = r.shows("wall-left");
    r.e.put_files(&files, &on("logo"), Several::OneOnEach);
    assert_eq!(r.shows("logo"), "a");
    assert_eq!(r.shows("wall-right"), "b");
    assert_eq!(
        r.shows("wall-left"),
        left,
        "the other projector is left alone"
    );
    assert!(r.e.project.source("c").is_some(), "in the Library");
    assert_eq!(
        r.e.status,
        "2 files are on 2 surfaces. The other one is in the Library."
    );
    assert!(r.e.undo());
    assert!(r.e.project.source("a").is_none(), "one step");

    // A hidden surface is not given one.
    r.e.project.surface_mut("wall-right").unwrap().visible = false;
    assert_eq!(r.e.one_on_each(&on("logo")), ["logo"]);
}

#[test]
fn a_hidden_surface_or_a_projector_that_is_off_takes_it_and_says_the_wall_does_not() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    let one = Several::OneAfterAnother;
    r.e.project.surface_mut("logo").unwrap().visible = false;
    r.e.put_files(std::slice::from_ref(&photo), &on("logo"), one);
    assert!(r
        .e
        .status
        .ends_with("logo is hidden, so the wall does not show it yet."));
    r.e.project.output_mut("left").unwrap().enabled = false;
    r.e.put_files(&[photo], &on("wall-left"), one);
    assert!(r
        .e
        .status
        .ends_with("The projector left is switched off, so the wall does not show it yet."));
}

#[test]
fn a_live_show_changes_nothing_and_says_why() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    r.e.show_mode = true;
    let before = r.e.project.clone();
    assert_eq!(
        r.e.put_files(
            std::slice::from_ref(&photo),
            &on("logo"),
            Several::OneAfterAnother
        ),
        0
    );
    assert!(!r.e.relink("bars", &photo));
    assert_eq!(r.e.project, before);
    assert_eq!(r.e.problem.as_deref(), Some(LIVE));
}

#[test]
fn what_lumap_cannot_show_is_named_with_the_reason_and_the_rest_is_kept() {
    let r = rig();
    let good = r.photo("good.png");
    let files = [
        good.clone(),
        r.file("notes.docx", b"words"),
        r.file("phone.HEIC", b"picture"),
        r.file("broken.jpg", b"not a picture at all"),
        r.file("empty.mp4", b""),
        r.dir.path().join("gone.png"),
        r.file("song.mp3", b"la"),
    ];
    let handed = Handed::sort(&files);
    assert_eq!(handed.media, [good]);
    assert_eq!(handed.songs.len(), 1);
    let names: Vec<&str> = handed.refused.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "notes.docx",
            "phone.HEIC",
            "broken.jpg",
            "empty.mp4",
            "gone.png"
        ]
    );
    let why = |i: usize| handed.refused[i].1.as_str();
    assert!(why(0).contains("not a kind of file"));
    assert!(why(1).contains("Save it as JPEG"));
    assert!(why(2).contains("does not hold a picture"));
    assert!(why(3).contains("empty"));
    assert!(why(4).contains("could not be opened"));
    let said = handed.left_out().unwrap();
    assert!(
        said.starts_with("\"notes.docx\" is not a kind of file"),
        "{said}"
    );
    assert!(said.ends_with("2 other files were left out too."), "{said}");
}

#[test]
fn a_file_on_another_computer_is_not_even_looked_at() {
    let handed = Handed::sort(&[PathBuf::from("//nowhere/photos/a.png")]);
    assert!(handed.media.is_empty());
    assert!(handed.left_out().unwrap().contains("a network share"));
}

/// The header of a PNG that says it is `w` by `h`, and nothing after it.
fn huge_png(w: u32, h: u32) -> Vec<u8> {
    let mut small = Vec::new();
    image::RgbaImage::new(1, 1)
        .write_to(
            &mut std::io::Cursor::new(&mut small),
            image::ImageFormat::Png,
        )
        .unwrap();
    // Signature, then the length, name, 13 bytes and checksum of the first chunk.
    small[16..20].copy_from_slice(&w.to_be_bytes());
    small[20..24].copy_from_slice(&h.to_be_bytes());
    let crc = crc32(&small[12..29]);
    small[29..33].copy_from_slice(&crc.to_be_bytes());
    small
}

fn crc32(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, &b| {
        (0..8).fold(crc ^ u32::from(b), |c, _| {
            (c >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(c & 1))
        })
    })
}

#[test]
fn a_huge_photo_is_refused_from_its_header_with_its_size() {
    let r = rig();
    let handed = Handed::sort(&[r.file("wall.png", &huge_png(30_000, 20_000))]);
    assert!(handed.media.is_empty());
    let said = handed.left_out().unwrap();
    assert!(said.contains("30000 by 20000"), "{said}");
}

#[test]
fn a_handful_of_photos_in_a_folder_are_photos_and_numbered_frames_are_a_film() {
    let r = rig();
    let holiday = r.dir.path().join("holiday");
    let frames = r.dir.path().join("frames");
    let empty = r.dir.path().join("empty");
    for dir in [&holiday, &frames, &empty] {
        std::fs::create_dir(dir).unwrap();
    }
    let source = r.photo("one.png");
    for i in 1..=3 {
        std::fs::copy(&source, holiday.join(format!("IMG_{i}.png"))).unwrap();
    }
    for i in 0..FRAMES_FROM {
        std::fs::copy(&source, frames.join(format!("f{i:03}.png"))).unwrap();
    }
    assert_eq!(Handed::sort(&[holiday]).media.len(), 3);
    assert_eq!(
        Handed::sort(std::slice::from_ref(&frames)).media,
        std::slice::from_ref(&frames)
    );
    // One missing number, and they are photos: the most that are taken in one go, and it says so.
    std::fs::remove_file(frames.join("f007.png")).unwrap();
    let photos = Handed::sort(&[frames]);
    assert_eq!((photos.media.len(), photos.too_many), (MOST, 4));
    assert!(photos.left_out().unwrap().contains("left 4"));
    assert_eq!(Handed::sort(&[empty]).refused.len(), 1);
}

#[test]
fn a_photo_pointed_at_a_film_becomes_a_film_and_keeps_how_it_plays() {
    let mut r = rig();
    let photo = r.photo("beach.png");
    let film = r.file("waves.mp4", b"not empty");
    let gif = r.file("wave.gif", b"GIF89a");
    r.e.put_files(&[photo], &on("logo"), Several::OneAfterAnother);
    assert!(r.e.relink("beach", &film));
    let kind = |r: &Rig| r.e.project.source("beach").unwrap().kind.clone();
    assert!(matches!(kind(&r), SourceKind::Video { ref path, .. } if path.ends_with("waves.mp4")));
    r.e.edit_source("beach", |k| k.playback_mut().unwrap().speed = 0.5);
    assert!(r.e.relink("beach", &gif));
    let SourceKind::Sequence { playback, .. } = kind(&r) else {
        panic!("{:?}", kind(&r));
    };
    assert!((playback.speed - 0.5).abs() < 1e-9);
    // One lumap cannot show changes nothing.
    let notes = r.file("notes.txt", b"words");
    let before = kind(&r);
    assert!(!r.e.relink("beach", &notes));
    assert_eq!(kind(&r), before);
    assert!(r.e.problem.as_deref().unwrap().starts_with("\"notes.txt\""));
}

#[test]
fn a_new_surface_that_nothing_goes_on_is_not_made_and_a_live_show_makes_none() {
    let mut e = Editor::new(demo_project(), None);
    let (before, undo) = (e.project.clone(), e.history.undo_len());
    let place = ("left", Vec2::new(0.5, 0.5));
    let refused = e.put_on_new_surface("Try", "bars", place, |p, _| {
        p.sources.clear();
        false
    });
    assert_eq!(refused, None);
    assert_eq!((&e.project, e.history.undo_len()), (&before, undo));

    let show = |p: &mut Project, id: &str| p.put_on(id, "bars");
    e.show_mode = true;
    assert_eq!(e.put_on_new_surface("Live", "bars", place, show), None);
    assert_eq!(e.project, before);
    e.show_mode = false;
    let made = e.put_on_new_surface("Put", "bars", place, show).unwrap();
    assert_eq!(e.project.surface(&made).unwrap().source, "bars");
    assert_eq!(e.history.undo_len(), undo + 1);
    assert!(e.undo());
    assert_eq!(e.project, before);
}
