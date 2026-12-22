use super::*;
use lumap_core::project::demo_project;
use lumap_sources::live_input::camera;
use lumap_sources::live_input::screens::{FakeScreenBackend, ScreenBackend as _, ScreenRuntime};
use std::path::PathBuf;

const FILM: &str = "My private film - VLC";

/// A show file, this computer's settings folder and this computer's windows.
struct Room {
    dir: tempfile::TempDir,
    fake: Arc<FakeScreenBackend>,
    t0: Instant,
}

fn vlc() -> WindowEntry {
    FakeScreenBackend::sample_window(10, 100, "vlc.exe", FILM)
}

fn browser(hwnd: u64) -> WindowEntry {
    FakeScreenBackend::sample_window(hwnd, 200, "chrome.exe", "Inbox - Chrome")
}

impl Room {
    fn new(windows: Vec<WindowEntry>) -> Self {
        let display = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
        let room = Self {
            dir: tempfile::tempdir().unwrap(),
            fake: Arc::new(FakeScreenBackend::new(windows, vec![display])),
            t0: Instant::now(),
        };
        std::fs::write(room.show(), demo_project().to_toml().unwrap()).unwrap();
        room
    }

    fn show(&self) -> PathBuf {
        self.dir.path().join("party.lumap.toml")
    }

    fn open(&self) -> Editor {
        self.open_on("computer")
    }

    /// The show opened by another start of lumap, on the computer whose settings are in `name`.
    fn open_on(&self, name: &str) -> Editor {
        let computer = Some(self.dir.path().join(name));
        let mut e = Editor::open_in(&self.show(), camera::backend(), computer).unwrap();
        self.windows_of(&mut e);
        e
    }

    fn windows_of(&self, e: &mut Editor) {
        let fake = Arc::<FakeScreenBackend>::clone(&self.fake);
        // Every show opened lists for itself.
        fake.set_listing_active(false);
        let (sources, _) = lumap_sources::SourceSet::open_with_screens(
            &e.project,
            self.dir.path(),
            &camera::backend(),
            &ScreenRuntime::new(fake),
        );
        e.sources = sources;
    }

    /// Opens the show, shares `windows` on a surface each and saves it.
    fn shared(&self, windows: &[&WindowEntry]) -> Vec<String> {
        let mut e = self.open();
        let ids = windows
            .iter()
            .enumerate()
            .map(|(at, w)| share(&mut e, w, at))
            .collect();
        e.save().unwrap();
        ids
    }

    /// A frame `seconds` after the show was opened.
    fn tick(&self, e: &mut Editor, seconds: u64) {
        e.tick_windows_back(self.t0 + Duration::from_secs(seconds));
    }

    /// The show opened again, with the windows listed.
    fn again(&self) -> Editor {
        let mut e = self.open();
        self.tick(&mut e, 0);
        self.tick(&mut e, 6);
        e
    }

    fn kept(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("computer/this-computer.toml")).unwrap()
    }
}

fn share(e: &mut Editor, w: &WindowEntry, surface: usize) -> String {
    let on = [e.project.surfaces[surface].id.clone()];
    e.put_screen_on_surfaces(target_of(w), "", &on, &[], None)
        .unwrap()
}

fn ways(e: &Editor) -> Vec<Way> {
    let rows = e.screens.back.rows();
    rows.iter().map(|r| r.way.clone()).collect()
}

fn target(e: &Editor, id: &str) -> Option<ScreenTarget> {
    e.screen_info(id).target
}

#[test]
fn a_window_shared_here_is_named_and_comes_back_only_on_a_press() {
    let room = Room::new(vec![vlc(), browser(20)]);
    let id = room.shared(&[&vlc()]).remove(0);

    let mut e = room.open();
    room.tick(&mut e, 0);
    assert_eq!(ways(&e), [Way::Looking]);
    assert!(room.fake.listing_active());
    // A press before anything is named starts nothing.
    assert_eq!(e.show_windows_again(), Ok(0));
    room.tick(&mut e, 6);
    assert_eq!(ways(&e), [Way::Ready(vlc())]);
    assert_eq!(e.screens.back.had(), 1);
    assert_eq!(target(&e, &id), None, "it started by itself");

    assert_eq!(e.show_windows_again(), Ok(1));
    assert_eq!(target(&e, &id), Some(target_of(&vlc())));
    assert_eq!(e.status, "Vlc is live.");
    room.tick(&mut e, 7);
    assert!(e.screens.back.rows().is_empty() && !e.screens.back.is_listing());
}

#[test]
fn a_title_is_in_no_file_no_message_and_no_debug_text() {
    let room = Room::new(vec![vlc()]);
    room.shared(&[&vlc()]);
    let mut e = room.again();
    let debug = format!("{:?}", e.screens);
    e.show_windows_again().unwrap();
    e.save().unwrap();
    let file = std::fs::read_to_string(room.show()).unwrap();
    assert!(room.kept().contains("vlc.exe"));
    for text in [debug, e.status.clone(), file, room.kept()] {
        assert!(!text.contains("private film"), "{text}");
    }
}

#[test]
fn a_title_that_changed_is_still_its_window() {
    let room = Room::new(vec![vlc()]);
    room.shared(&[&vlc()]);
    let other = FakeScreenBackend::sample_window(77, 300, "VLC.exe", "Another film");
    room.fake.set_windows(vec![other.clone()]);
    assert_eq!(ways(&room.again()), [Way::Ready(other)]);
}

#[test]
fn several_windows_of_one_program_are_asked_about() {
    let room = Room::new(vec![browser(20)]);
    let id = room.shared(&[&browser(20)]).remove(0);
    room.fake.set_windows(vec![browser(20), browser(21)]);
    let mut e = room.again();
    assert_eq!(ways(&e), [Way::Which]);
    assert_eq!(e.show_windows_again(), Ok(0));
    assert_eq!(target(&e, &id), None);

    e.choose_waiting_window(&id);
    let picker = &e.screens.picker;
    assert!(picker.open);
    assert_eq!(picker.filter_app.as_deref(), Some("chrome.exe"));
    assert_eq!(picker.retarget_source.as_ref(), Some(&id));
    assert_eq!(picker.custom_name, "Chrome");
    // Closing it leaves the list on for the offer.
    e.close_screen_picker();
    assert!(room.fake.listing_active());
}

#[test]
fn two_that_want_one_program_are_never_given_a_window_by_guess() {
    let room = Room::new(vec![browser(20), browser(21)]);
    let ids = room.shared(&[&browser(20), &browser(21)]);
    room.fake.set_windows(vec![browser(21)]);
    let mut e = room.again();
    assert_eq!(ways(&e), [Way::Which, Way::Which]);

    // Once the person has said which is the first, the other window is the second.
    room.fake.set_windows(vec![browser(20), browser(21)]);
    e.retarget_screen_source(&ids[0], target_of(&browser(20)), None, &[], None)
        .unwrap();
    room.tick(&mut e, 7);
    assert_eq!(ways(&e), [Way::Ready(browser(21))]);
    assert_eq!(e.screens.back.had(), 2);
}

#[test]
fn of_two_windows_the_one_that_is_open_comes_back_and_the_other_when_it_is() {
    let room = Room::new(vec![vlc(), browser(20)]);
    let ids = room.shared(&[&vlc(), &browser(20)]);
    room.fake.set_windows(vec![vlc()]);
    let mut e = room.again();
    assert_eq!(ways(&e), [Way::Ready(vlc()), Way::Closed]);
    assert_eq!(e.show_windows_again(), Ok(1));
    assert!(target(&e, &ids[0]).is_some() && target(&e, &ids[1]).is_none());

    // It is offered once its program is started, and still not started by itself.
    room.fake.set_windows(vec![vlc(), browser(20)]);
    room.tick(&mut e, 8);
    assert_eq!(ways(&e), [Way::Ready(browser(20))]);
    assert_eq!(target(&e, &ids[1]), None);
}

#[test]
fn a_minimised_window_is_opened_first() {
    let room = Room::new(vec![vlc()]);
    let id = room.shared(&[&vlc()]).remove(0);
    room.fake.simulate_minimise(10, true);
    let mut e = room.again();
    assert!(matches!(ways(&e)[..], [Way::Minimised(_)]));
    assert_eq!(e.show_windows_again(), Ok(0));
    e.open_waiting_window(&id).unwrap();
    assert_eq!(room.fake.restored_windows(), [10]);
    room.tick(&mut e, 7);
    assert!(matches!(ways(&e)[..], [Way::Ready(_)]));
    assert_eq!(target(&e, &id), None, "opening it shared it");
}

#[test]
fn a_window_that_took_the_place_of_the_named_one_is_not_shown() {
    let room = Room::new(vec![vlc()]);
    let id = room.shared(&[&vlc()]).remove(0);
    let mut e = room.again();
    let other = FakeScreenBackend::sample_window(77, 300, "vlc.exe", "Another film");
    room.fake.set_windows(vec![other]);
    let why = e.show_windows_again().unwrap_err();
    assert!(why.starts_with("Vlc is not shown."), "{why}");
    assert_eq!(target(&e, &id), None);
}

#[test]
fn a_show_somebody_sent_is_never_looked_for_or_started() {
    let room = Room::new(vec![vlc()]);
    let id = room.shared(&[&vlc()]).remove(0);
    let mut e = room.open_on("another computer");
    for at in [0, 6, 7] {
        room.tick(&mut e, at);
        assert_eq!(ways(&e), [Way::NotKnown]);
        assert!(!room.fake.listing_active());
    }
    assert_eq!(e.show_windows_again(), Ok(0));
    assert_eq!(target(&e, &id), None);
    // The person chooses, from every window.
    e.choose_waiting_window(&id);
    assert!(e.screens.picker.open && e.screens.picker.filter_app.is_none());
}

#[test]
fn a_program_changed_in_the_file_is_not_the_one_that_was_shared() {
    let room = Room::new(vec![vlc(), browser(20)]);
    room.shared(&[&vlc()]);
    let file = std::fs::read_to_string(room.show()).unwrap();
    std::fs::write(room.show(), file.replace("vlc.exe", "chrome.exe")).unwrap();
    assert_eq!(ways(&room.again()), [Way::NotKnown]);
}

#[test]
fn nothing_is_listed_or_offered_in_show_mode() {
    let room = Room::new(vec![vlc()]);
    let id = room.shared(&[&vlc()]).remove(0);
    let mut e = room.open();
    e.show_mode = true;
    room.tick(&mut e, 0);
    room.tick(&mut e, 6);
    assert!(e.screens.back.rows().is_empty() && !room.fake.listing_active());
    assert!(e.show_windows_again().is_err());
    assert_eq!(target(&e, &id), None);
    // It waits for the editor.
    e.show_mode = false;
    room.tick(&mut e, 7);
    room.tick(&mut e, 13);
    assert_eq!(ways(&e), [Way::Ready(vlc())]);
    // Going live takes it away again.
    e.show_mode = true;
    room.tick(&mut e, 14);
    assert!(e.screens.back.rows().is_empty() && !room.fake.listing_active());
}

#[test]
fn left_off_or_taken_off_it_is_not_said_again() {
    let room = Room::new(vec![vlc()]);
    let id = room.shared(&[&vlc()]).remove(0);
    let mut e = room.again();
    e.leave_windows_off();
    room.tick(&mut e, 7);
    assert!(e.screens.back.rows().is_empty() && !room.fake.listing_active());

    let mut e = room.again();
    assert!(e.take_off_screen(&id));
    room.tick(&mut e, 7);
    assert!(e.undo());
    room.tick(&mut e, 8);
    assert!(e.project.surfaces.iter().any(|s| s.source == id));
    assert!(e.screens.back.rows().is_empty(), "Undo offered it again");
    // The next opening says it again.
    assert_eq!(ways(&room.again()), [Way::Ready(vlc())]);
}

#[test]
fn a_window_put_on_since_the_show_opened_is_not_offered() {
    let room = Room::new(vec![vlc()]);
    let mut e = room.open();
    room.tick(&mut e, 0);
    let id = share(&mut e, &vlc(), 0);
    e.sources.screens().detach(&id);
    room.tick(&mut e, 1);
    assert!(e.screens.back.rows().is_empty());
}

#[test]
fn the_looking_rests_until_it_is_asked_for() {
    let room = Room::new(vec![]);
    room.fake.set_windows(vec![vlc()]);
    room.shared(&[&vlc()]);
    room.fake.set_windows(vec![]);
    let mut e = room.open();
    room.tick(&mut e, 0);
    // An empty list is one that has not come yet, for a while.
    room.tick(&mut e, 6);
    assert_eq!(ways(&e), [Way::Looking]);
    room.tick(&mut e, 16);
    assert_eq!(ways(&e), [Way::Closed]);
    room.tick(&mut e, 121);
    assert_eq!(ways(&e), [Way::Resting]);
    assert!(!room.fake.listing_active());

    e.look_for_windows_again();
    room.tick(&mut e, 200);
    assert!(room.fake.listing_active());
    // A list that changes is a new one: no wait.
    room.fake.set_windows(vec![vlc()]);
    room.tick(&mut e, 201);
    assert_eq!(ways(&e), [Way::Ready(vlc())]);
}

#[test]
fn a_list_that_cannot_be_had_leaves_the_choice() {
    let room = Room::new(vec![vlc()]);
    room.shared(&[&vlc()]);
    let mut e = room.open();
    room.tick(&mut e, 0);
    room.fake.set_catalog_error(Some("blocked".into()));
    room.tick(&mut e, 1);
    assert_eq!(ways(&e), [Way::NotListed]);

    // Where no window can be shared at all, nothing is said.
    room.fake.set_supported(false);
    let mut e = room.open();
    room.tick(&mut e, 0);
    assert!(e.screens.back.rows().is_empty());
}

#[test]
fn a_page_and_a_display_are_asked_for_their_own_way() {
    let room = Room::new(vec![browser(20)]);
    let mut e = room.open();
    let page = share(&mut e, &browser(20), 0);
    e.remember_shared(&page, "chrome.exe", true);
    let on = [e.project.surfaces[1].id.clone()];
    let display = ScreenTarget::Display {
        hmonitor: 1,
        id: r"\\.\DISPLAY1".into(),
    };
    e.put_screen_on_surfaces(display, "", &on, &[], None)
        .unwrap();
    e.save().unwrap();

    let mut e = room.again();
    assert_eq!(ways(&e), [Way::Page, Way::Display]);
    assert!(!room.fake.listing_active(), "there is nothing to look for");
    e.paste_waiting_page(&page);
    // The link's own field is there only when no other window is being chosen.
    assert!(e.screens.picker.open && e.screens.picker.retarget_source.is_none());
    assert_eq!(e.selected_surfaces(), [e.project.surfaces[0].id.clone()]);
}

#[test]
fn a_show_saved_for_the_first_time_or_under_a_new_name_knows_its_windows() {
    let room = Room::new(vec![vlc()]);
    let mut e = room.open();
    e.path = None;
    e.use_this_computer_in(&room.dir.path().join("computer"));
    share(&mut e, &vlc(), 0);
    e.save_as(&room.show()).unwrap();
    assert_eq!(ways(&room.again()), [Way::Ready(vlc())]);

    let mut e = room.again();
    let copy = room.dir.path().join("copy.lumap.toml");
    e.save_as(&copy).unwrap();
    let computer = Some(room.dir.path().join("computer"));
    let mut e = Editor::open_in(&copy, camera::backend(), computer).unwrap();
    room.windows_of(&mut e);
    room.tick(&mut e, 0);
    room.tick(&mut e, 6);
    assert_eq!(ways(&e), [Way::Ready(vlc())]);
}

#[test]
fn what_the_lab_shares_is_not_remembered_and_the_lab_shares_nothing_again() {
    let room = Room::new(vec![vlc(), browser(20)]);
    let mut e = room.open();
    e.window_remote.lab_hands = true;
    share(&mut e, &browser(20), 1);
    e.window_remote.lab_hands = false;
    let film = share(&mut e, &vlc(), 0);
    e.save().unwrap();

    let mut e = room.again();
    assert_eq!(ways(&e), [Way::Ready(vlc()), Way::NotKnown]);
    e.window_remote.lab_hands = true;
    assert!(e.show_windows_again().is_err());
    assert_eq!(target(&e, &film), None);
    assert_eq!(ways(&e).len(), 2, "the offer went with the lab's press");
}
