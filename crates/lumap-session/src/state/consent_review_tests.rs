//! A stored copy, a first save, a tick box, a waiting untick and a broken file never turn a
//! camera, microphone or internet permission on that nobody ticked here.

use crate::consents::{self, ConsentBook, ShowConsents};
use crate::state::Editor;
use lumap_core::ambient_snapshots::{
    read_custom_atmospheres, write_custom_atmospheres, CustomAtmosphere,
};
use lumap_core::companion::CompanionConfig;
use lumap_core::project::{
    demo_project, Piece, Project, Source, SourceKind, WidgetConfig, WidgetKind,
};
use lumap_sources::widget::weather::{self, Fetcher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn sandboxed(name: &str) -> PathBuf {
    let dir = crate::folders::sandbox_root().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn open(path: &Path, computer: &Path) -> Editor {
    Editor::open_in(
        path,
        lumap_sources::live_input::camera::backend(),
        Some(computer.to_path_buf()),
    )
    .unwrap()
}

fn tick(e: &mut Editor, f: impl FnOnce(&mut CompanionConfig)) -> bool {
    e.by_consent_control(|e| e.companion_settings(f))
}

fn agreed(computer: &Path, show: &Path) -> ShowConsents {
    ConsentBook::load(computer)
        .shows
        .get(&consents::show_key(show))
        .cloned()
        .unwrap_or_default()
}

fn later(now: Instant) -> Instant {
    now + super::RETRY_PAUSE + Duration::from_secs(1)
}

/// A weather widget that fetches for Lagos, with id `id`.
fn fetching(id: &str) -> Source {
    fetching_for(id, "Lagos")
}

/// A weather widget that fetches for `place`, with id `id`.
fn fetching_for(id: &str, place: &str) -> Source {
    let mut weather = WidgetConfig::preset(WidgetKind::WeatherLocal);
    weather.allow_internet = true;
    weather.place = place.into();
    Source {
        id: id.into(),
        kind: SourceKind::Widget(weather),
    }
}

fn fetches(p: &Project, id: &str) -> bool {
    p.sources
        .iter()
        .any(|s| s.id == id && matches!(&s.kind, SourceKind::Widget(w) if w.allow_internet))
}

/// The town the stored Atmosphere's weather is for: no other test fetches for it, so every
/// request for it counted here came from this test's show.
const COUNTED_TOWN: &str = "Consent Count Town";

/// A saved custom Atmosphere "stormy" with one piece, the weather on the demo's first
/// surface, whose owned source fetches the weather. The piece is what keeps the source: an
/// owned source no piece shows is tidied away by the next edit, as saving one never makes.
fn stormy() -> CustomAtmosphere {
    let surface = demo_project().surfaces[0].id.clone();
    CustomAtmosphere {
        id: "stormy".into(),
        name: "Stormy".into(),
        pieces: vec![Piece::new("stormy-weather", &surface, "ambient-weather")],
        owned_sources: vec![fetching_for("ambient-weather", COUNTED_TOWN)],
        ..CustomAtmosphere::default()
    }
}

fn stored_fetches(p: &Project) -> bool {
    read_custom_atmospheres(p).iter().any(|a| {
        a.owned_sources
            .iter()
            .any(|s| matches!(&s.kind, SourceKind::Widget(w) if w.allow_internet))
    })
}

/// Stands in for `curl` and counts every request; answers each with a refusal, so nothing is
/// sent anywhere.
#[derive(Default)]
struct CountedFetcher(AtomicUsize);

impl Fetcher for CountedFetcher {
    fn get(&self, _url: &str) -> Result<String, String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err("counted, not sent".into())
    }
}

/// Draws every source of `e` for `frames` frames and keeps its consents after each, as the
/// window does on every frame.
fn draw_frames(e: &mut Editor, frames: usize) {
    for _ in 0..frames {
        e.poll_sources_now(true);
        e.keep_consents();
    }
}

#[test]
fn a_stored_atmosphere_in_a_sent_show_never_fetches_before_a_tick() {
    let counted = Arc::new(CountedFetcher::default());
    weather::stand_in(COUNTED_TOWN, counted.clone());
    let dir = sandboxed("consents-stored-atmosphere");
    let computer = dir.join("this-computer");
    let show = dir.join("sent.lumap.toml");
    let mut p = demo_project();
    write_custom_atmospheres(&mut p, &[stormy()]);
    p.save(&show).unwrap();
    let mut a = open(&show, &computer);
    assert!(!stored_fetches(&a.project), "opening clears the stored yes");
    // Even a stored copy that still says yes (saved here before the untick) is put back off
    // before the live sources are handed it.
    write_custom_atmospheres(&mut a.project, &[stormy()]);
    a.recall_custom_atmosphere_with_duration("stormy", 0.0, 300)
        .unwrap();
    assert!(
        a.project.sources.iter().any(|s| s.id == "ambient-weather"),
        "the Atmosphere's weather is up, so not fetching is the consent's doing: {}",
        a.status
    );
    assert!(!fetches(&a.project, "ambient-weather"), "{}", a.status);
    assert!(agreed(&computer, &show).internet.is_empty());
    draw_frames(&mut a, 5);
    std::thread::sleep(Duration::from_millis(500));
    assert!(!fetches(&a.project, "ambient-weather"));
    assert_eq!(
        counted.0.load(Ordering::SeqCst),
        0,
        "a request left before the internet was ticked: {}",
        a.status
    );
    // The count sees a fetch through this same way in: once the person ticks the internet
    // for the widget, the drawing frames ask for the weather.
    assert!(a.by_consent_control(|e| e.edit(|p| {
        for s in &mut p.sources {
            if let SourceKind::Widget(w) = &mut s.kind {
                if w.place == COUNTED_TOWN {
                    w.allow_internet = true;
                }
            }
        }
    })));
    assert!(
        a.project.sources.iter().any(|s| matches!(
            &s.kind,
            SourceKind::Widget(w) if w.allow_internet && w.place == COUNTED_TOWN
        )),
        "{}",
        a.status
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while counted.0.load(Ordering::SeqCst) == 0 && Instant::now() < deadline {
        draw_frames(&mut a, 1);
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        counted.0.load(Ordering::SeqCst) > 0,
        "the tick should let the weather be fetched, so the count can see a fetch"
    );
}

#[test]
fn an_untick_left_for_a_show_not_found_at_close_is_applied_at_the_next_open() {
    let dir = sandboxed("consents-pending-raw-key");
    let computer = dir.join("this-computer");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    let real = dir.join("mine.lumap.toml");
    // Reached by a path whose raw form differs from the resolved one, as on Windows.
    let show = dir.join("sub").join("..").join("mine.lumap.toml");
    let mut p = demo_project();
    p.companion.allow_camera_view = true;
    p.save(&real).unwrap();
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    // The share drops; the camera is unticked; the window closes.
    let away = dir.join("away.lumap.toml");
    std::fs::rename(&real, &away).unwrap();
    assert!(a.companion_settings(|c| c.allow_camera_view = false));
    a.write_kept(f64::INFINITY);
    assert!(a.status.contains(super::LEFT_BESIDE), "{}", a.status);
    drop(a);
    // Put in the book only once the show's file can be found: kept until then.
    consents::pending::settle(&computer);
    assert!(!consents::pending::waiting(&computer).is_empty());
    std::fs::rename(&away, &real).unwrap();
    let again = open(&show, &computer);
    assert!(
        !again.project.companion.allow_camera_view,
        "{}",
        again.status
    );
    assert!(!agreed(&computer, &real).camera_view);
    assert!(consents::pending::waiting(&computer).is_empty());
}

#[test]
fn a_first_save_keeps_only_what_was_ticked() {
    let dir = sandboxed("consents-first-save");
    let computer = dir.join("this-computer");
    let show = dir.join("new.lumap.toml");
    let mut e = Editor::new(demo_project(), None);
    e.consents.dir = Some(computer.clone());
    // The lab turns the camera view on; the person ticks the microphone.
    assert!(e.companion_settings(|c| c.allow_camera_view = true));
    assert!(tick(&mut e, |c| c.mic.enabled = true));
    e.save_as(&show).unwrap();
    assert!(!e.project.companion.allow_camera_view);
    assert!(e.project.companion.mic.enabled);
    let book = agreed(&computer, &show);
    assert!(!book.camera_view && book.microphone, "{book:?}");
    assert!(
        e.status
            .contains("was not turned on by your own tick before this show was first"),
        "{}",
        e.status
    );
}

#[test]
fn a_widget_edit_through_a_tick_box_never_carries_another_turn_on() {
    let dir = sandboxed("consents-widget-edit");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    let mut p = demo_project();
    p.sources.push(fetching("weather"));
    p.save(&show).unwrap();
    let mut e = open(&show, &computer);
    // Something turns the camera view on without its box, in the same frame as a colour edit
    // made through the widget's panel.
    e.project.companion.allow_camera_view = true;
    assert!(e.by_consent_control(|e| {
        e.edit_source_live("weather", true, |k| {
            if let SourceKind::Widget(w) = k {
                w.color = [1.0, 0.0, 0.0, 1.0];
            }
        })
    }));
    assert!(!e.project.companion.allow_camera_view);
    assert!(!agreed(&computer, &show).camera_view);
}

/// Leaves beside the book an untick of the camera view for `show`, stamped `ago_ms` before now,
/// as a window that closed would have, in a file of its own.
fn untick_left(computer: &Path, show: &Path, ago_ms: u64) -> PathBuf {
    let at = consents::pending::now_ms().saturating_sub(ago_ms);
    let file = computer.join(format!("{}test-{ago_ms}.toml", consents::pending::PREFIX));
    let text = format!(
        "[[offs]]\npath = '{}'\nat = {at}\n[offs.off]\ncamera_view = true\n",
        show.display()
    );
    std::fs::write(&file, text).unwrap();
    file
}

/// A show whose file turns the camera view on, ticked here, in its own sandbox.
fn ticked_camera(name: &str) -> (PathBuf, PathBuf) {
    let dir = sandboxed(name);
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    let mut p = demo_project();
    p.companion.allow_camera_view = true;
    p.save(&show).unwrap();
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    assert!(agreed(&computer, &show).camera_view);
    (computer, show)
}

#[test]
fn an_untick_file_that_could_not_be_removed_never_takes_back_a_later_tick() {
    let (computer, show) = ticked_camera("consents-pending-not-removed");
    let mut a = open(&show, &computer);
    assert!(a.project.companion.allow_camera_view);
    // An untick a minute older than the tick, in a file that was never removed.
    let left = untick_left(&computer, &show, 60_000);
    a.keep_consents_at(later(Instant::now()));
    assert!(a.project.companion.allow_camera_view, "{}", a.status);
    drop(a);
    assert!(open(&show, &computer).project.companion.allow_camera_view);
    assert!(agreed(&computer, &show).camera_view);
    assert!(!left.exists(), "put in the book and removed");
}

#[test]
fn an_untick_stamped_a_little_before_the_tick_still_wins() {
    // The clock stepped back two seconds between the tick and the untick.
    let (computer, show) = ticked_camera("consents-pending-clock-back");
    untick_left(&computer, &show, 2_000);
    let again = open(&show, &computer);
    assert!(
        !again.project.companion.allow_camera_view,
        "{}",
        again.status
    );
    assert!(!agreed(&computer, &show).camera_view);
}

#[test]
fn an_untick_file_that_cannot_be_read_leaves_every_switch_off() {
    let dir = sandboxed("consents-pending-broken");
    let computer = dir.join("this-computer");
    let show = dir.join("mine.lumap.toml");
    let mut p = demo_project();
    p.companion.allow_camera_view = true;
    p.save(&show).unwrap();
    let mut a = open(&show, &computer);
    assert!(tick(&mut a, |c| c.allow_camera_view = true));
    let junk = computer.join(format!("{}junk.toml", consents::pending::PREFIX));
    std::fs::write(&junk, "offs = [half").unwrap();
    // The open window follows toward off within a few seconds.
    a.keep_consents_at(later(Instant::now()));
    assert!(!a.project.companion.allow_camera_view, "{}", a.status);
    drop(a);
    let again = open(&show, &computer);
    assert!(!again.project.companion.allow_camera_view);
    assert!(
        again.status.contains("junk.toml") && again.status.contains("stay off"),
        "{}",
        again.status
    );
    // Gone: the book's yes holds again.
    std::fs::remove_file(&junk).unwrap();
    assert!(open(&show, &computer).project.companion.allow_camera_view);
}
