//! Files dragged onto lumap, picked and pasted: each ends on the surface it was meant for.

#![allow(clippy::unwrap_used)]
use super::*;
use crate::editor::panels::file_sheet::{
    ADD_SOUND, DISMISS_FILM, ONE_AFTER_ANOTHER, ONE_ON_EACH, PASTE,
};
use lumap_core::project::SourceKind;
use lumap_session::state::dropped::LIVE;
use lumap_sources::live_input::clipboard::{Copied, FakeClipboard};
use lumap_sources::live_input::input_inject::{LineHelper, OsInputInjector};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Ui = Harness<'static, LumapApp>;

#[derive(Debug)]
struct Let(PathBuf);

impl egui::DroppedFile for Let {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn photo(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    image::RgbaImage::from_pixel(4, 3, image::Rgba([90, 60, 30, 255]))
        .save(&path)
        .unwrap();
    path
}

/// Design with the right projector on the canvas, `logo` over `wall-right` on it; `logo` is
/// selected.
fn on_the_right() -> (Ui, Mapping) {
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    click(&mut h, "right");
    click(&mut h, "logo");
    let rect = h.state().canvas.last_rect.unwrap();
    (h, Mapping { rect })
}

fn drag_over(h: &mut Ui, files: &[PathBuf]) {
    h.input_mut().hovered_files = files
        .iter()
        .map(|f| egui::HoveredFile {
            path: Some(f.clone()),
            mime: String::new(),
        })
        .collect();
    h.run_steps(2);
}

fn let_go(h: &mut Ui, files: &[PathBuf]) {
    h.input_mut().hovered_files.clear();
    for f in files {
        h.input_mut().dropped_files.push(Arc::new(Let(f.clone())));
    }
    settle(h);
}

fn shown_on(h: &Ui, surface: &str) -> String {
    h.state()
        .editor
        .project
        .surface(surface)
        .unwrap()
        .source
        .clone()
}

/// What the show has and what shows it.
fn content(h: &Ui) -> (usize, Vec<(String, String)>) {
    let project = &h.state().editor.project;
    let on = (project.surfaces.iter())
        .map(|s| (s.id.clone(), s.source.clone()))
        .collect();
    (project.sources.len(), on)
}

/// Runs frames until `done`, for work on another thread.
fn wait(h: &mut Ui, what: &str, done: impl Fn(&Ui) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(h) {
        assert!(Instant::now() < deadline, "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(2));
        h.run_steps(1);
    }
}

#[test]
fn a_photo_let_go_on_a_surface_is_on_that_surface_and_one_undo_takes_it_off() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let files = [photo(dir.path(), "beach.png")];
    let (mut h, map) = on_the_right();
    // Another surface is selected: the pointer decides, not the selection.
    click(&mut h, "wall-right");
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    drag_over(&mut h, &files);
    assert_eq!(h.state().files.says, "beach.png onto logo");
    let surfaces = h.state().editor.project.surfaces.len();
    let_go(&mut h, &files);

    assert_eq!(shown_on(&h, "logo"), "beach");
    assert_eq!(shown_on(&h, "wall-right"), "grid");
    assert_eq!(h.state().editor.project.surfaces.len(), surfaces);
    let said = h.state().editor.status.clone();
    assert!(
        said.contains("beach is on logo, in place of bars"),
        "{said}"
    );
    assert!(h.state_mut().editor.undo());
    assert_eq!(shown_on(&h, "logo"), "bars");
    assert!(h.state().editor.project.source("beach").is_none());
}

#[test]
fn a_photo_let_go_between_surfaces_gets_a_surface_there() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let files = [photo(dir.path(), "beach.png")];
    let (mut h, map) = on_the_right();
    h.state_mut()
        .editor
        .edit(|p| p.surfaces.retain(|s| s.id != "wall-right"));
    settle(&mut h);
    h.hover_at(map.to_screen(Vec2::new(0.3, 0.3)));
    drag_over(&mut h, &files);
    assert_eq!(h.state().files.says, "beach.png onto a new surface here");
    let_go(&mut h, &files);
    let centre = surface_warp(&h, "beach-surface").centre();
    assert!(centre.distance(Vec2::new(0.3, 0.3)) < 0.02, "{centre:?}");
    assert_eq!(shown_on(&h, "logo"), "bars");
}

/// Windows tells a window nothing of the pointer while a file is dragged from another program:
/// the place comes from the system, in the pixels of the displays.
#[test]
fn the_place_comes_from_the_system_when_the_window_does_not_hear_the_pointer() {
    struct At(egui::Pos2);
    impl LineHelper for At {
        fn exchange(&mut self, line: &str) -> Result<String, String> {
            if line != "PX" {
                return Ok("DESK USER".into());
            }
            Ok(format!("POS {:.0} {:.0}", self.0.x, self.0.y))
        }
    }
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let files = [photo(dir.path(), "beach.png")];
    let (mut h, map) = on_the_right();
    let corner = egui::Vec2::new(300.0, 120.0);
    let pointer = map.to_screen(surface_warp(&h, "logo").centre()) + corner;
    h.state_mut().editor.input_injector = OsInputInjector::with_helper(Arc::new(move || {
        Ok(Box::new(At(pointer)) as Box<dyn LineHelper>)
    }));
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .inner_rect = Some(egui::Rect::from_min_size(
        corner.to_pos2(),
        egui::Vec2::new(1400.0, 900.0),
    ));
    h.remove_cursor();
    settle(&mut h);
    // Let go before anything is known: it waits for the answer, then goes there.
    let_go(&mut h, &files);
    wait(&mut h, "the photo on the wall", |h| {
        h.state().editor.project.source("beach").is_some()
    });
    assert_eq!(shown_on(&h, "logo"), "beach");
}

#[test]
fn a_live_show_takes_no_files_and_says_why() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let files = [photo(dir.path(), "beach.png")];
    let (mut h, map) = on_the_right();
    h.hover_at(map.to_screen(Vec2::new(0.5, 0.5)));
    h.state_mut().editor.show_mode = true;
    settle(&mut h);
    let before = content(&h);
    drag_over(&mut h, &files);
    assert_eq!(h.state().files.says, LIVE);
    let_go(&mut h, &files);
    assert_eq!(content(&h), before);
    assert_eq!(h.state().editor.status, LIVE);
}

#[test]
fn several_photos_ask_whether_they_take_turns_or_each_get_a_surface() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let files = [photo(dir.path(), "one.png"), photo(dir.path(), "two.png")];
    let (mut h, map) = on_the_right();
    let logo = map.to_screen(surface_warp(&h, "logo").centre());
    let before = content(&h);

    // Escape: none of them.
    h.hover_at(logo);
    let_go(&mut h, &files);
    assert!(h.query_by_label(ONE_AFTER_ANOTHER).is_some());
    assert_eq!(content(&h), before, "nothing before the answer");
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label(ONE_AFTER_ANOTHER).is_none());
    assert_eq!(content(&h), before);

    h.hover_at(logo);
    let_go(&mut h, &files);
    assert!(h.query_by_label("one.png on logo").is_some());
    assert!(h.query_by_label("two.png on wall-right").is_some());
    click(&mut h, ONE_ON_EACH);
    assert_eq!(shown_on(&h, "logo"), "one");
    assert_eq!(shown_on(&h, "wall-right"), "two");
    assert!(h.state_mut().editor.undo(), "one step for both");
    assert_eq!(shown_on(&h, "logo"), "bars");
    assert_eq!(shown_on(&h, "wall-right"), "grid");
    settle(&mut h);

    h.hover_at(logo);
    let_go(&mut h, &files);
    click(&mut h, ONE_AFTER_ANOTHER);
    let shown = shown_on(&h, "logo");
    let project = &h.state().editor.project;
    assert!(matches!(
        &project.source(&shown).unwrap().kind,
        SourceKind::Turns(t) if t.of == ["one", "two"]
    ));
    assert_eq!(shown_on(&h, "wall-right"), "grid");
}

#[test]
fn ctrl_v_and_the_menu_put_what_was_copied_on_the_selected_surface() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let (mut h, _) = on_the_right();
    let copied = Arc::new(FakeClipboard::default());
    h.state_mut().files.clipboard = copied.clone();

    copied.copy(Some(Copied::Picture(photo(dir.path(), "pasted.png"))));
    // What a window hears of Ctrl+V when lumap itself copied nothing: only that V is let go.
    h.key_up_modifiers(Modifiers::COMMAND, Key::V);
    settle(&mut h);
    wait(&mut h, "the pasted picture", |h| {
        shown_on(h, "logo") == "pasted"
    });

    copied.copy(Some(Copied::Files(vec![photo(dir.path(), "door.png")])));
    menu(&mut h, "Menu", PASTE);
    wait(&mut h, "the pasted file", |h| shown_on(h, "logo") == "door");

    copied.copy(None);
    menu(&mut h, "Menu", PASTE);
    wait(&mut h, "the reason", |h| {
        h.state()
            .editor
            .status
            .contains("no picture or file to paste")
    });
    assert_eq!(shown_on(&h, "logo"), "door");
}

#[test]
fn add_media_goes_on_the_selected_surface() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let file = photo(dir.path(), "beach.png");
    let (mut h, _) = on_the_right();
    fake(&mut h, |d| d.media = vec![file]);
    menu(&mut h, "Menu", "Add media…");
    assert_eq!(shown_on(&h, "logo"), "beach");
}

/// A film in `dir`, `size` large and with sound when it is `loud`. `None` on a machine without
/// ffmpeg that need not have one.
fn film(dir: &Path, name: &str, size: &str, loud: bool) -> Option<PathBuf> {
    let tools = lumap_sources::video::Tools::from_env();
    if !tools.available() {
        assert!(
            std::env::var_os("LUMAP_REQUIRE_FFMPEG").is_none_or(|v| v.is_empty()),
            "LUMAP_REQUIRE_FFMPEG is set but ffmpeg does not run"
        );
        return None;
    }
    let path = dir.join(name);
    let mut ffmpeg = std::process::Command::new(&tools.ffmpeg);
    ffmpeg.args(["-v", "error", "-y", "-f", "lavfi", "-i"]);
    ffmpeg.arg(format!("testsrc=size={size}:rate=5:duration=1"));
    if loud {
        ffmpeg.args(["-f", "lavfi", "-i", "sine=duration=1", "-c:a", "aac"]);
    }
    ffmpeg.args(["-c:v", "mjpeg", "-pix_fmt", "yuvj420p"]);
    assert!(ffmpeg.arg(&path).status().unwrap().success());
    Some(path)
}

#[test]
fn a_film_with_sound_says_it_is_silent_and_one_press_puts_the_sound_in_the_music() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let Some(clip) = film(dir.path(), "clip.mov", "64x36", true) else {
        return;
    };
    let (mut h, map) = on_the_right();
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    let_go(&mut h, &[clip]);
    wait(&mut h, "the film", |h| shown_on(h, "logo") == "clip");
    // egui measures a new card in its first frame and draws it from the next.
    settle(&mut h);
    let says = "\"clip.mov\" plays without its sound.";
    assert!(h.query_by_label(says).is_some());
    assert!(h.state().editor.project.soundtrack.is_empty());

    click(&mut h, ADD_SOUND);
    wait(&mut h, "the sound in the music", |h| {
        !h.state().editor.project.soundtrack.is_empty()
    });
    let project = &h.state().editor.project;
    let SourceKind::Video { path, .. } = &project.source("clip").unwrap().kind else {
        panic!("clip is a film");
    };
    assert_eq!(&project.soundtrack.tracks[0].path, path);
    assert!(h.query_by_label(says).is_none(), "the card has gone");
}

#[test]
fn a_4k_film_says_it_is_shown_at_1080p_until_it_is_put_away_or_undone() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let Some(clip) = film(dir.path(), "big.mov", "3840x2160", false) else {
        return;
    };
    let (mut h, map) = on_the_right();
    let logo = map.to_screen(surface_warp(&h, "logo").centre());
    let says = "\"big.mov\" is shown at 1080p, smaller than its own 3840 by 2160.";
    h.hover_at(logo);
    let_go(&mut h, std::slice::from_ref(&clip));
    wait(&mut h, "the film", |h| shown_on(h, "logo") == "big");
    settle(&mut h);
    assert!(h.query_by_label(says).is_some());
    assert!(h.query_by_label(ADD_SOUND).is_none(), "it has no sound");
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    assert!(h.query_by_label(says).is_none(), "the film is not there");

    h.hover_at(logo);
    let_go(&mut h, &[clip]);
    wait(&mut h, "the film again", |h| shown_on(h, "logo") == "big");
    settle(&mut h);
    click(&mut h, DISMISS_FILM);
    assert!(h.query_by_label(says).is_none());
    assert_eq!(shown_on(&h, "logo"), "big");
}

/// The card says it as the film goes up, and its row in the Library for as long as it is so.
/// The film plays, so nothing calls it a picture that is missing.
#[test]
fn a_film_whose_file_was_cut_off_says_so_on_the_card_and_in_the_library() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let Some(made) = film(dir.path(), "made.mov", "64x36", false) else {
        return;
    };
    // Its length goes to the front of the file, so what is left still plays.
    let clip = dir.path().join("clip.mov");
    let tools = lumap_sources::video::Tools::from_env();
    let status = std::process::Command::new(&tools.ffmpeg)
        .args(["-v", "error", "-y", "-i"])
        .arg(&made)
        .args(["-c", "copy", "-movflags", "+faststart"])
        .arg(&clip)
        .status();
    assert!(status.unwrap().success());
    let bytes = std::fs::read(&clip).unwrap();
    std::fs::write(&clip, &bytes[..bytes.len() * 6 / 10]).unwrap();

    let (mut h, map) = on_the_right();
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    let_go(&mut h, &[clip]);
    wait(&mut h, "the film", |h| shown_on(h, "logo") == "clip");
    settle(&mut h);
    let says = "The file of \"clip.mov\" looks cut off, so the film ends too soon. Copy it again.";
    assert!(h.query_by_label(says).is_some());
    click(&mut h, DISMISS_FILM);
    assert!(h.query_by_label(says).is_none());

    design_library(&mut h);
    wait(&mut h, "its row", |h| {
        h.state().editor.sources.cut_short("clip").is_some()
    });
    settle(&mut h);
    let row =
        "clip: The file of this film looks cut off, so the film ends too soon. Copy it again.";
    assert!(h.query_by_label(row).is_some());
    assert!(h.query_by_label("Relink file of clip").is_some());
    assert!(h.query_by_label("No picture: clip").is_none());

    h.state_mut().editor.selection = Selection::Source("clip".into());
    settle(&mut h);
    assert!(h
        .query_by_label(
            "The file of this film looks cut off, so the film ends too soon. Copy it again."
        )
        .is_some());
}

#[test]
fn a_film_lumap_cannot_read_never_takes_the_place_of_what_a_surface_shows() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let Some(odd) = film(dir.path(), "odd.mov", "64x36", false) else {
        return;
    };
    // A kind of film no ffmpeg knows: its size can be read and its pictures cannot.
    let mut bytes = std::fs::read(&odd).unwrap();
    let stsd = bytes.windows(4).position(|w| w == b"stsd").unwrap();
    let kind = bytes[stsd..].windows(4).position(|w| w == b"jpeg").unwrap();
    bytes[stsd + kind..][..4].copy_from_slice(b"zzzz");
    std::fs::write(&odd, bytes).unwrap();

    let (mut h, map) = on_the_right();
    let before = content(&h);
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    let_go(&mut h, &[odd]);
    wait(&mut h, "the reason", |h| h.state().panels.error.is_some());
    let said = h.state().panels.error.clone().unwrap();
    assert!(
        said.starts_with("\"odd.mov\" is a kind of film lumap cannot play"),
        "{said}"
    );
    settle(&mut h);
    assert_eq!(content(&h), before);
}

#[test]
fn the_question_about_several_files_says_what_the_films_lose() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let Some(clip) = film(dir.path(), "clip.mov", "64x36", true) else {
        return;
    };
    let files = [clip, photo(dir.path(), "one.png")];
    let (mut h, map) = on_the_right();
    let logo = map.to_screen(surface_warp(&h, "logo").centre());
    let before = content(&h);
    let says = "\"clip.mov\" plays without its sound.";
    for answer in [None, Some(ONE_AFTER_ANOTHER)] {
        h.hover_at(logo);
        let_go(&mut h, &files);
        wait(&mut h, "the question", |h| h.state().files.ask.is_some());
        settle(&mut h);
        assert!(h.query_by_label(says).is_some());
        assert_eq!(content(&h), before, "nothing before the answer");
        if let Some(button) = answer {
            click(&mut h, button);
            assert_eq!(shown_on(&h, "logo"), "clip-and-1-more");
            assert!(h.query_by_label(ADD_SOUND).is_some());
        } else {
            h.key_press(Key::Escape);
            settle(&mut h);
            assert!(h.query_by_label(says).is_none(), "no film, no words");
        }
    }
}
