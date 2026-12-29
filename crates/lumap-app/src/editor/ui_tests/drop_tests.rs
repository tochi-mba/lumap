//! Files dragged onto lumap, picked and pasted: each ends on the surface it was meant for.

#![allow(clippy::unwrap_used)]
use super::*;
use crate::editor::panels::file_sheet::{ONE_AFTER_ANOTHER, ONE_ON_EACH, PASTE};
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

/// Fake ear that accepts dropped film stubs without calling external `ffprobe` / `ffmpeg`.
struct FilmEar;

impl lumap_sources::audio::Ear for FilmEar {
    fn probe(
        &self,
        _path: &std::path::Path,
    ) -> Result<lumap_sources::audio::SongInfo, lumap_sources::SourceError> {
        Ok(lumap_sources::audio::SongInfo {
            seconds: 30.0,
            title: String::new(),
            artist: String::new(),
        })
    }

    fn hear_detail(
        &self,
        _path: &std::path::Path,
    ) -> Result<lumap_sources::audio::listen::HeardDetail, lumap_sources::SourceError> {
        Ok(lumap_sources::audio::listen::HeardDetail::default())
    }
}

#[test]
fn dropped_films_report_audio_4k_and_unreadable_codec_before_reaching_the_wall() {
    use lumap_sources::video::drop_check::{
        DropProbe, ADD_AS_SONG_LABEL, AUDIO_DROPPED_LINE, CANCEL_LABEL, CONVERT_LABEL,
        DOWNSCALED_1080P_LINE, UNSUPPORTED_CODEC_LINE,
    };
    use std::sync::atomic::{AtomicUsize, Ordering};

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let stub = |name: &str| {
        let p = dir.path().join(name);
        std::fs::write(&p, b"not-empty-video-stub").unwrap();
        p
    };
    let sound_film = stub("band.mp4");
    let four_k_film = stub("city4k.mp4");
    let broken_film = stub("broken.mkv");

    // 1. Film with sound: probed once across hover + drop, words appear before placement.
    let probe_calls = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&probe_calls);
    let (mut h, map) = on_the_right();
    h.state_mut().editor.maker = lumap_session::showmaker::ShowMaker::new(Arc::new(FilmEar));
    h.state_mut().files.drop_prober = Arc::new(move |path| {
        calls.fetch_add(1, Ordering::Relaxed);
        let name = path.file_name()?.to_string_lossy();
        match name.as_ref() {
            "band.mp4" => Some(DropProbe {
                width: 1920,
                height: 1080,
                has_audio: true,
                video_codec: Some("h264".into()),
                decoder_supported: true,
                duration_secs: Some(30.0),
            }),
            "city4k.mp4" => Some(DropProbe {
                width: 3840,
                height: 2160,
                has_audio: false,
                video_codec: Some("hevc".into()),
                decoder_supported: true,
                duration_secs: Some(20.0),
            }),
            "broken.mkv" => Some(DropProbe {
                width: 0,
                height: 0,
                has_audio: false,
                video_codec: Some("exotic_v9".into()),
                decoder_supported: false,
                duration_secs: None,
            }),
            _ => None,
        }
    });

    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    drag_over(&mut h, std::slice::from_ref(&sound_film));
    assert!(h.state().files.says.contains(AUDIO_DROPPED_LINE));
    let_go(&mut h, std::slice::from_ref(&sound_film));
    assert_eq!(probe_calls.load(Ordering::Relaxed), 1, "probed once");
    assert_eq!(
        shown_on(&h, "logo"),
        "bars",
        "not on wall before confirmation"
    );
    assert!(h.query_by_label(AUDIO_DROPPED_LINE).is_some());
    assert!(h.query_by_label(ADD_AS_SONG_LABEL).is_some());
    click(&mut h, ADD_AS_SONG_LABEL);
    wait(&mut h, "the film's sound to join the music", |h| {
        !h.state().editor.maker.busy()
    });
    assert_eq!(h.state().editor.project.soundtrack.tracks.len(), 1);
    assert_eq!(h.state().editor.status, "Added 1 song to the music.");
    click(&mut h, "Put on the wall");
    assert_eq!(shown_on(&h, "logo"), "band");

    // 2. 4K film: reports downscaling to 1080p before hitting the wall.
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    let_go(&mut h, std::slice::from_ref(&four_k_film));
    assert_eq!(shown_on(&h, "logo"), "band");
    assert!(h.query_by_label(DOWNSCALED_1080P_LINE).is_some());
    click(&mut h, CANCEL_LABEL);
    assert_eq!(shown_on(&h, "logo"), "band");

    // 3. Unreadable codec: blocked with Convert it / Cancel, never placed on the wall.
    h.hover_at(map.to_screen(surface_warp(&h, "logo").centre()));
    let_go(&mut h, std::slice::from_ref(&broken_film));
    assert_eq!(shown_on(&h, "logo"), "band");
    assert!(h.query_by_label(UNSUPPORTED_CODEC_LINE).is_some());
    assert!(h.query_by_label(CONVERT_LABEL).is_some());
    assert!(h.query_by_label(CANCEL_LABEL).is_some());
    click(&mut h, CANCEL_LABEL);
    assert!(h.state().files.drop_notices.is_empty());
    assert_eq!(shown_on(&h, "logo"), "band");
}
