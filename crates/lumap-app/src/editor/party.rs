//! *Party now*: people are at the door. One press here, one question (their songs, or what is
//! playing on this computer), and the mapped room dances. The show is one of its own
//! (`Editor::begin_party`): what was open waits behind it and comes back when the party is over.
//!
//! This file finds the room, asks the question, opens the windows and goes live, keeps the line
//! along the top while the party is on, and ends it.

use super::panels::shell::Workspace;
use super::panels::start::RESCAN;
use super::panels::steps::controllers::party_over;
use super::panels::Actions;
use super::playlist::PlaylistAction;
use super::scan::Kind;
use super::{Editor, LumapApp, MonitorInfo, Pending};
use eframe::egui::{self, RichText};
use lumap_core::project::{Output, Project};
use lumap_session::assistant_bus::AssistantEdit;
use lumap_session::displays::in_doubt;
use lumap_session::party::{room_in, room_of};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

/// The button on the welcome page and in Perform.
pub const PARTY_NOW: &str = "Party now";
/// The answer for music from another app, on this computer.
pub const PLAYING: &str = "Whatever is playing";
/// The answer that asks for song files.
pub const MY_SONGS: &str = "My songs...";
/// With no mapped room: the way to one.
pub const SCAN_FIRST: &str = "Scan my room for the party";
/// With no mapped room: a party all over the picture.
pub const WHOLE_WALL: &str = "Use the whole wall for now";
/// Whether the phone remote is started and its Guest code shown.
pub const GUESTS: &str = "Let guests join with their phones";
/// What the tick opens when the phone remote is off.
pub const LISTENS_FOR_THE_PARTY: &str = "Guests can join with their phones: lumap listens on your \
                                         Wi-Fi until the party is over.";
/// The same when the phone remote is on already.
pub const LISTENS_ALREADY: &str = "Guests can join with their phones: lumap listens on your Wi-Fi \
                                   already, and goes on after the party.";
/// The button on the line along the top that ends it.
pub const END: &str = "Party's over: stop and go back";
/// The button on that line that shows the Guest code again.
pub const SHOW_CODE: &str = "Show the guests' code";
/// The button on that line that saves the party's show to a file.
pub const KEEP: &str = "Keep this show...";
/// After a party that was ended another way: lets go of what was changed in its show.
pub const DROP: &str = "Drop the party's show";

/// How many of the shows opened last are looked through for a room.
const RECENT: usize = 5;

/// A room a party can be in.
struct Room {
    /// Where it was found, in words.
    name: String,
    project: Project,
}

/// The show of a party that is over, with changes nobody saved: kept until somebody says what is
/// to become of them.
struct Dropped {
    show: Box<Editor>,
    /// What was changed, in words.
    changed: String,
    /// Why it could not be saved.
    trouble: Option<String>,
}

/// What the app keeps about parties; the party itself is the editor's.
#[allow(clippy::struct_excessive_bools)]
pub(super) struct PartyUi {
    /// The question is asked.
    pub(super) open: bool,
    /// *Party's over* asks its own question.
    pub(super) ending: bool,
    room: Option<Room>,
    guests: bool,
    /// Asked for while there was no room: it is asked again once the room is scanned.
    after_scan: bool,
    /// The welcome page and the workspace to go back to.
    back: (bool, Workspace),
    /// The displays a projector was last looked for on.
    looked_at: Vec<MonitorInfo>,
    /// What goes with the party was named at its end, and agreed to.
    told: bool,
    dropped: Option<Dropped>,
    /// What waits until that is answered: another show, or closing lumap.
    then: Option<Pending>,
    /// What the Co-Pilot changed in the show that waits, for its Undo there.
    co_pilot: Vec<AssistantEdit>,
}

impl PartyUi {
    /// One of its questions is on the screen.
    pub(super) fn asks(&self) -> bool {
        self.open || self.ending || self.dropped.is_some()
    }
}

impl Default for PartyUi {
    fn default() -> Self {
        Self {
            open: false,
            ending: false,
            room: None,
            guests: true,
            after_scan: false,
            back: (false, Workspace::Perform),
            looked_at: Vec::new(),
            told: false,
            dropped: None,
            then: None,
            co_pilot: Vec::new(),
        }
    }
}

/// What was pressed in the question.
enum Press {
    Playing,
    Songs,
    Scan,
    WholeWall,
    Rescan,
    NotNow,
}

/// The *Party now* button and what it does, for the welcome page and Perform.
pub(super) fn offer(ui: &mut egui::Ui, refused: Option<&str>, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        let button =
            egui::Button::new(RichText::new(PARTY_NOW).family(crate::theme::strong_family()));
        let pressed = ui
            .add_enabled(refused.is_none(), button)
            .on_disabled_hover_text(refused.unwrap_or_default());
        actions.party |= pressed.clicked();
        ui.label(
            RichText::new(
                "The mapped room dances to your songs, or to what is playing on this computer. \
                 Your own show is left as it is.",
            )
            .weak()
            .small(),
        );
    });
}

impl LumapApp {
    /// A display besides the one this window is on.
    fn has_projector(&self) -> bool {
        self.monitors.len() > 1
    }

    /// The demo as lumap opens it is nobody's room.
    fn is_untouched_demo(&self) -> bool {
        let e = &self.editor;
        e.path.is_none()
            && !e.dirty
            && ["Two projector demo", "One projector demo"].contains(&e.project.name.as_str())
    }

    /// The room for a party: the open show's, else that of the show opened last that has one,
    /// else the newest saved room.
    fn find_room(&self) -> Option<Room> {
        let e = &self.editor;
        if !self.is_untouched_demo() {
            if let Some(project) = room_of(&e.project, &e.base_dir()) {
                let name = match e.project.name.trim() {
                    "" => "the show that is open".into(),
                    name => name.to_string(),
                };
                return Some(Room { name, project });
            }
        }
        let mut recent = self.settings.existing_recent().into_iter().take(RECENT);
        let shown = recent.find_map(|path| {
            let show = Project::load(&path).ok()?;
            let project = room_of(&show, path.parent().unwrap_or(Path::new(".")))?;
            let name = show.name.trim().to_string();
            Some(Room { name, project })
        });
        shown.or_else(|| {
            self.panels.saved_mappings.iter().find_map(|saved| {
                let project = room_in(&saved.path).ok()?;
                let name = saved.name.clone();
                Some(Room { name, project })
            })
        })
    }

    /// Every projector's whole picture as one surface, for a room nobody has mapped.
    fn whole_wall(&self) -> Option<Room> {
        let cameras = Arc::clone(&self.editor.cameras);
        let mut bare = Editor::with_cameras(Project::default(), None, cameras);
        if self.has_projector() {
            let here = self.editor_monitor.as_deref();
            bare.create_outputs_for_monitors_excluding(&self.monitors, here, true);
        } else {
            let any = MonitorInfo {
                name: String::new(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
                scale: 1.0,
            };
            bare.create_outputs_for_monitors_excluding(&[any], None, false);
            for output in &mut bare.project.outputs {
                output.placement = None;
            }
        }
        let project = room_of(&bare.project, Path::new("."))?;
        let name = "the whole wall, not mapped".into();
        Some(Room { name, project })
    }

    /// *Party now* was pressed: finds the room and asks the question.
    pub(super) fn ask_party(&mut self) {
        let scanning = "A scan is running. Start the party when it is done.";
        let refused = self
            .editor
            .party_refused()
            .or_else(|| self.optical_scan_active().then_some(scanning));
        if let Some(why) = refused {
            self.editor.problem(why);
            return;
        }
        self.party.after_scan = false;
        self.party.room = self.find_room();
        self.party.open = true;
        // A projector plugged in a moment ago is seen by the time the question is answered.
        self.rescan_displays = true;
    }

    /// Goes to the scan; the question comes back when the room is scanned and mapped.
    fn scan_for_the_party(&mut self) {
        self.party.open = false;
        if self.is_untouched_demo() {
            self.perform(Pending::NewForDisplays);
        } else if self.editor.project.outputs.is_empty() {
            let here = self.editor_monitor.as_deref();
            self.editor
                .create_outputs_for_monitors_excluding(&self.monitors, here, true);
        }
        self.panels.home = false;
        self.panels.workspace = Workspace::Rig;
        self.party.after_scan = true;
        match self.start_scan(Kind::Full, None, Instant::now()) {
            Ok(()) => {
                self.editor.status =
                    "Scanning for the party. It asks for the music when the room is mapped.".into();
            }
            Err(e) => self.panels.error = Some(e),
        }
    }

    /// Starts the party with these songs, or, with none, to what another app plays.
    fn start_party(&mut self, songs: &[PathBuf]) {
        let Some(room) = self.party.room.take() else {
            return;
        };
        let now = Instant::now();
        if self.panels.playlist.phase.is_active() {
            self.run_playlist_action(PlaylistAction::Stop, now);
        }
        self.record_ends_with_its_show();
        self.reset_placed_check();
        let was = self.editor.project.outputs.clone();
        let back = (self.panels.home, self.panels.workspace);
        if let Err(why) = self.editor.begin_party(room.project, songs) {
            self.party.open = false;
            self.panels.error = Some(why);
            return;
        }
        self.party.open = false;
        self.co_pilot_leaves_the_show();
        self.party.co_pilot = std::mem::take(&mut self.live.assistant.ledger);
        self.party.back = back;
        self.party.looked_at.clear();
        self.panels.error = None;
        self.panels.home = false;
        self.panels.workspace = Workspace::Perform;
        self.canvas.reset_view();
        self.party_goes_live(&was);
        if self.party.guests {
            self.let_guests_in();
        }
        self.editor.status = if self.has_projector() {
            "The party is on.".into()
        } else {
            "The party is on, in a window here. Plug the projector in and it moves there.".into()
        };
    }

    /// Stops a run of the Co-Pilot: what it still has to do was meant for the show that goes, and
    /// the room's surfaces have the same names in both.
    fn co_pilot_leaves_the_show(&mut self) {
        if self.live.assistant.running {
            self.live.assistant.stop();
        }
    }

    /// Puts the party's projectors on the displays that are free and goes live there. `was` is
    /// what stood where before, so a window whose place is another one opens anew.
    fn party_goes_live(&mut self, was: &[Output]) {
        self.place_the_party(was);
        let here = self.editor_monitor.clone();
        self.editor.tick_screens(&self.monitors, here.as_deref());
        self.editor.enter_show_mode();
        // While lumap is still reading which display is which, it is looked at again after.
        if !self.editor.screens.displays.looking(Instant::now()) {
            self.party.looked_at.clone_from(&self.monitors);
        }
    }

    /// Puts the party's projectors that have no display on free ones. One whose own display
    /// lumap knows and does not find waits for it, or for a person's answer.
    fn place_the_party(&mut self, was: &[Output]) {
        let here = self.editor_monitor.clone();
        let monitors = &self.monitors;
        self.editor.as_the_party(|e| {
            e.settle_displays(monitors, Instant::now());
            e.place_new_projectors(monitors, here.as_deref());
        });
        self.windows_follow(was);
    }

    /// Forgets the window of every projector that is not where it was.
    fn windows_follow(&mut self, was: &[Output]) {
        for old in was {
            let now = self.editor.project.output(&old.id);
            if now.is_none_or(|new| new.placement != old.placement) {
                self.wall.remove(&old.id);
            }
        }
    }

    /// Starts the phone remote when it is off, for as long as the party lasts, and puts the
    /// code of its Guest link on the wall.
    fn let_guests_in(&mut self) {
        if self.editor.remote.is_none() {
            let port = match self.settings.remote_port {
                0 => self.panels.remote_port,
                port => port,
            };
            if let Err(why) = self.editor.set_remote_port(port) {
                self.panels.error = Some(format!(
                    "The party is on, but guests cannot join with their phones: {why}"
                ));
                return;
            }
            self.editor.party_started_the_remote();
        }
        self.editor.show_party_code();
    }

    /// Ends the party, if one is on: the wall, the window and the show go back to what they
    /// were. Every way to another show, and closing lumap, comes through here first, so the
    /// show that waited behind the party is the one that is asked about. Changes to the party's
    /// own show that nobody was told about are kept back and asked about ([`Dropped`]).
    pub(super) fn end_the_party(&mut self) {
        if !self.editor.party_on() {
            return;
        }
        self.record_ends_with_its_show();
        self.reset_placed_check();
        let was = self.editor.project.outputs.clone();
        let changed = self.editor.party_changes();
        let kept = self.editor.path.clone();
        let ended = self.editor.end_party_handing_back();
        self.co_pilot_leaves_the_show();
        self.live.assistant.ledger = std::mem::take(&mut self.party.co_pilot);
        if let (Some(changed), Some(mut show)) = (changed, ended) {
            if std::mem::take(&mut self.party.told) {
                show.drop_autosave();
            } else {
                self.party.dropped = Some(Dropped {
                    show,
                    changed,
                    trouble: None,
                });
            }
        }
        self.party.told = false;
        if let Some(name) = kept.as_deref().and_then(Path::file_name) {
            let said = format!(" The party's show is in {}.", name.to_string_lossy());
            self.editor.status.push_str(&said);
        }
        // A party's show that was kept is not the show opened last.
        self.note_recent();
        self.windows_follow(&was);
        self.canvas.reset_view();
        (self.panels.home, self.panels.workspace) = self.party.back;
        self.party.ending = false;
    }

    /// True when `action` has to wait for what is to become of the show of a party just ended.
    pub(super) fn party_asks_before(&mut self, action: &Pending) -> bool {
        let asks = self.party.dropped.is_some();
        if asks {
            self.party.then = Some(action.clone());
        }
        asks
    }

    /// Ends a party before lumap closes. True when the close has to wait for an answer.
    pub(super) fn party_holds_the_close(&mut self, ctx: &egui::Context) -> bool {
        self.end_the_party();
        let holds = self.party_asks_before(&Pending::Close);
        if holds {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        holds
    }

    /// Asks once what is to become of the changes in the show of a party that was ended from a
    /// phone, by another show or by closing lumap. Nothing but an answer takes the question away.
    fn ask_about_dropped(&mut self, ctx: &egui::Context) {
        let Some(dropped) = &self.party.dropped else {
            return;
        };
        let mut keep = None;
        egui::Modal::new(egui::Id::unique("lumap-party-dropped"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_max_width((ctx.content_rect().width() - 48.0).clamp(280.0, 440.0));
                ui.heading("The party is over");
                ui.add_space(4.0);
                ui.label(format!(
                    "Its show has changes that are not saved: {}. They are dropped unless you \
                     keep the party's show. Your own show is not part of this.",
                    dropped.changed
                ));
                if let Some(trouble) = &dropped.trouble {
                    let said = format!("It could not be saved: {trouble}");
                    crate::theme::notice(ui, &said, crate::theme::WARNING);
                }
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    let save = ui
                        .button(party_over::KEEP_SHOW)
                        .on_hover_text("Saves the party's show to a file of its own");
                    if ui.memory(|m| m.focused().is_none()) {
                        save.request_focus();
                    }
                    if save.clicked() {
                        keep = Some(true);
                    }
                    if crate::theme::danger_button(ui, DROP).clicked() {
                        keep = Some(false);
                    }
                });
            });
        let done = match keep {
            Some(true) => self.keep_dropped(),
            Some(false) => {
                if let Some(mut dropped) = self.party.dropped.take() {
                    dropped.show.drop_autosave();
                }
                true
            }
            None => false,
        };
        if done {
            if let Some(action) = self.party.then.take() {
                self.request(action);
            }
        }
    }

    /// Saves the show of the party that is over. False, with the question still there and why in
    /// it, when it could not be.
    fn keep_dropped(&mut self) -> bool {
        let Some(mut dropped) = self.party.dropped.take() else {
            return false;
        };
        let at = dropped.show.path.clone();
        let at = at.or_else(|| self.free_file(&dropped.show.project.name));
        let saved = at
            .ok_or_else(|| "there is no folder to save to".to_string())
            .and_then(|at| dropped.show.save_as(&at).map(|()| at));
        match saved {
            Ok(at) => {
                self.settings.push_recent(&at);
                self.settings.save();
                // The show that is open stays the one opened last.
                self.note_recent();
                self.editor.status = format!("The party's show is kept in {}.", at.display());
                true
            }
            Err(why) => {
                dropped.trouble = Some(why);
                self.party.dropped = Some(dropped);
                false
            }
        }
    }

    /// The answer at the end of a party about what was changed in its show.
    fn heed_what_was_told(&mut self, told: party_over::Told) {
        if told == party_over::Told::Drop {
            self.party.told = true;
            return;
        }
        if self.editor.path.is_some() {
            self.save();
        } else {
            self.save_live();
        }
        // Not saved: the error says why, and the party goes on.
        if !self.editor.dirty {
            self.editor.party_over();
        }
    }

    /// One frame of the party: it ends when *Party's over* was said here or on the owner's
    /// phone, and moves to a projector that was plugged in late. Before one, the question comes
    /// back once the room it waited for is scanned.
    pub(super) fn tick_the_party(&mut self) {
        if self.editor.party_is_over() {
            self.end_the_party();
        }
        if self.editor.party_on() {
            self.follow_a_late_projector();
        } else if self.party.after_scan
            && !self.editor.show_mode
            && self.scan.is_none()
            && !self.optical_scan_active()
            && !self.editor.scans.ready().is_empty()
        {
            self.ask_party();
        }
    }

    fn follow_a_late_projector(&mut self) {
        let now = Instant::now();
        // Which display is which is not known yet: the next frame looks again.
        if self.party.looked_at == self.monitors || self.editor.screens.displays.looking(now) {
            return;
        }
        self.party.looked_at.clone_from(&self.monitors);
        self.editor.settle_displays(&self.monitors, now);
        let here = self.editor_monitor.as_deref();
        let free = self.editor.free_displays_excluding(&self.monitors, here);
        let waits = |id: &String| self.editor.project.output(id).is_some_and(in_doubt);
        let unplaced = self.editor.unplaced_projectors(&self.monitors);
        if free.is_empty() || unplaced.iter().all(waits) {
            return;
        }
        let was = self.editor.project.outputs.clone();
        // Placing a projector is an edit, which a live show takes none of.
        let live = self.editor.show_mode;
        if live {
            self.editor.exit_show_mode();
            self.party_goes_live(&was);
        } else {
            self.place_the_party(&was);
        }
        self.editor.status = "The projector is here: the party has moved onto it.".into();
        if live && self.party.guests && self.editor.remote.is_some() {
            self.editor.show_party_code();
        }
    }

    /// The line along the top while a party is on: how it is doing, and its end.
    pub(super) fn party_strip(&mut self, ui: &mut egui::Ui) {
        let changed = self.editor.party_changes();
        party_over::note_show(ui.ctx(), self.editor.party_on(), changed);
        let Some(says) = self.editor.party_says() else {
            return;
        };
        let remote = self.editor.remote.is_some();
        let shown = self.editor.party_code().is_some();
        let kept = self.editor.path.is_some();
        let (mut code, mut keep) = (false, false);
        egui::Panel::top("lumap-party")
            .frame(
                egui::Frame::new()
                    .fill(crate::theme::INK)
                    .inner_margin(egui::Margin::symmetric(12, 6)),
            )
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    crate::theme::pill(ui, "PARTY", true);
                    if crate::theme::danger_button(ui, END).clicked() {
                        party_over::ask(ui.ctx());
                    }
                    code = ui
                        .add_enabled(!shown, egui::Button::new(SHOW_CODE))
                        .on_hover_text(if remote {
                            "The Guest link as a code on the wall for 20 seconds. A guest can \
                             change the lamp and play, and nothing else."
                        } else {
                            "Puts the Guest link on the wall as a code for 20 seconds. lumap \
                             listens on your Wi-Fi until the party is over."
                        })
                        .on_disabled_hover_text("The code is on the wall now.")
                        .clicked();
                    if !kept {
                        keep = ui
                            .button(KEEP)
                            .on_hover_text(
                                "Saves the party's show to a file of its own. Without that it is \
                                 gone when the party is over.",
                            )
                            .clicked();
                    }
                    ui.label(RichText::new(says).weak());
                });
            });
        if code {
            self.party.guests = true;
            self.let_guests_in();
        }
        if keep {
            self.save();
        }
    }

    /// The question *Party now* asks, and the one *Party's over* asks.
    pub(super) fn party_sheets(&mut self, ctx: &egui::Context) {
        party_over::sheet(ctx);
        self.party.ending = party_over::asking(ctx);
        if let Some(told) = party_over::take_told(ctx) {
            self.heed_what_was_told(told);
        }
        self.ask_about_dropped(ctx);
        if !self.party.open {
            return;
        }
        // Something else went live, or was pressed on a phone, while it was asked.
        if self.editor.party_refused().is_some() {
            self.party.open = false;
            return;
        }
        match self.party_question(ctx) {
            Some(Press::Playing) => self.start_party(&[]),
            Some(Press::Songs) => self.choose(
                |d| d.pick_songs(),
                |app, songs| {
                    // None picked: the question is still there to answer. Not now was pressed
                    // while the box was open: no party begins.
                    if app.party.open && !songs.is_empty() {
                        app.start_party(&songs);
                    }
                },
            ),
            Some(Press::Scan) => self.scan_for_the_party(),
            Some(Press::WholeWall) => self.party.room = self.whole_wall(),
            Some(Press::Rescan) => self.rescan_displays = true,
            Some(Press::NotNow) => self.party.open = false,
            None => {}
        }
    }

    fn party_question(&mut self, ctx: &egui::Context) -> Option<Press> {
        let projector = self.has_projector();
        let player = self.editor.jukebox.can_play();
        let battery = self
            .last_power_reading
            .laptop
            .as_ref()
            .filter(|power| !power.plugged)
            .map(|power| power.percent);
        let room = self.party.room.as_ref().map(|room| {
            let beam_cams: Vec<String> = room
                .project
                .camera
                .views
                .iter()
                .filter(|v| v.role == lumap_core::project::CameraRole::SecondView && v.beam_dimming)
                .map(|v| v.name.clone())
                .collect();
            (room.name.clone(), beam_cams)
        });
        let listening = self.editor.remote.is_some();
        let guests = &mut self.party.guests;
        let mut press = None;
        let modal = egui::Modal::new(egui::Id::unique("lumap-party-now"))
            .frame(crate::theme::modal_frame())
            .show(ctx, |ui| {
                ui.set_width((ctx.content_rect().width() - 48.0).clamp(280.0, 460.0));
                press = match &room {
                    Some((name, beam_cams)) => {
                        let press = music_question(ui, name, beam_cams, player);
                        guests_question(ui, guests, listening);
                        press
                    }
                    None => room_question(ui, projector),
                };
                if !projector {
                    ui.add_space(8.0);
                    let said = "No projector found. Plug it in, press Windows+P and choose \
                                Extend. You can start without one: the party is in a window here \
                                and moves to the projector when it comes.";
                    crate::theme::notice(ui, said, crate::theme::WARNING);
                    let again = ui.button(RESCAN);
                    if crate::theme::named(again, "Rescan displays for the party").clicked() {
                        press = Some(Press::Rescan);
                    }
                }
                if let Some(percent) = battery {
                    ui.add_space(8.0);
                    let said = format!(
                        "This computer runs on its battery ({percent} %). Plug the charger in \
                         before people arrive. The screen stays awake by itself."
                    );
                    crate::theme::notice(ui, &said, crate::theme::WARNING);
                }
                ui.add_space(10.0);
                let not_now = ui.button("Not now");
                if crate::theme::named(not_now, "No party now").clicked() {
                    press = Some(Press::NotNow);
                }
            });
        if press.is_none() && modal.should_close() {
            press = Some(Press::NotNow);
        }
        press
    }
}

/// The one question, with a room to hold the party in.
fn music_question(
    ui: &mut egui::Ui,
    room: &str,
    beam_cams: &[String],
    player: bool,
) -> Option<Press> {
    let mut press = None;
    ui.heading("What does the room dance to?");
    ui.label(RichText::new(format!("The room: {room}")).weak());
    ui.add_space(4.0);
    if beam_cams.is_empty() {
        let said = "Nobody watches the beam: light can reach people's eyes.";
        ui.horizontal_wrapped(|ui| {
            let (badge, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
            let c = badge.center();
            let top = egui::pos2(c.x, badge.top() + 1.0);
            let bl = egui::pos2(badge.left() + 1.0, badge.bottom() - 1.0);
            let br = egui::pos2(badge.right() - 1.0, badge.bottom() - 1.0);
            ui.painter().add(egui::Shape::convex_polygon(
                vec![top, br, bl],
                crate::theme::LIVE,
                egui::Stroke::NONE,
            ));
            ui.painter().text(
                egui::pos2(c.x, c.y + 2.0),
                egui::Align2::CENTER_CENTER,
                "!",
                egui::FontId::proportional(11.0),
                crate::theme::INK,
            );
            ui.label(RichText::new(said).small().color(crate::theme::LIVE));
        });
    } else {
        let names = beam_cams.join(", ");
        ui.label(
            RichText::new(format!("Beam dimming stays on, with {names}."))
                .small()
                .color(crate::theme::SIGNAL),
        );
    }
    ui.add_space(10.0);
    let playing = crate::theme::primary_button(ui, PLAYING);
    if ui.memory(|m| m.focused().is_none()) {
        playing.request_focus();
    }
    if playing.clicked() {
        press = Some(Press::Playing);
    }
    ui.label(
        RichText::new("Music from any app on this computer. Start it before or after.")
            .weak()
            .small(),
    );
    ui.add_space(6.0);
    let no_player = "Songs need ffmpeg and ffplay, and lumap cannot find them. Settings says how \
                     to get them.";
    let songs = ui
        .add_enabled(player, egui::Button::new(MY_SONGS))
        .on_disabled_hover_text(no_player);
    if songs.clicked() {
        press = Some(Press::Songs);
    }
    ui.label(
        RichText::new(if player {
            "Pick your song files. The first look starts at once, and a show made to the songs \
             fades in when lumap has listened to them."
        } else {
            no_player
        })
        .weak()
        .small(),
    );
    press
}

/// Whether guests may join, and in plain words what that opens. `listening`: the phone remote is
/// on already, for longer than the party.
fn guests_question(ui: &mut egui::Ui, guests: &mut bool, listening: bool) {
    ui.add_space(8.0);
    ui.checkbox(guests, GUESTS).on_hover_text(
        "Puts a code on the wall for 20 seconds. A guest who scans it can change the lamp and \
         play. Phones have to be on the same Wi-Fi as this computer.",
    );
    ui.label(
        RichText::new(if listening {
            LISTENS_ALREADY
        } else {
            LISTENS_FOR_THE_PARTY
        })
        .weak()
        .small(),
    );
}

/// No mapped room was found: what to do about it.
fn room_question(ui: &mut egui::Ui, projector: bool) -> Option<Press> {
    let mut press = None;
    ui.heading("lumap does not know your room yet");
    ui.label(
        "A scan takes a few minutes and needs a camera. Then the looks fit your walls and \
         furniture, and this question comes back by itself.",
    );
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        let scan = crate::theme::primary_button_enabled(
            ui,
            projector,
            "Scan my room",
            "A scan needs the projector. Plug it in first.",
        );
        if crate::theme::named(scan, SCAN_FIRST).clicked() {
            press = Some(Press::Scan);
        }
        if ui
            .button(WHOLE_WALL)
            .on_hover_text("No scan: the looks fill the projector's whole picture")
            .clicked()
        {
            press = Some(Press::WholeWall);
        }
    });
    press
}

/// Draws the guests' code in the middle of a projector's picture: dark on white with a white
/// edge, as phones read it, and what it is for above it.
pub(super) fn paint_code(painter: &egui::Painter, rect: egui::Rect, side: usize, dark: &[bool]) {
    /// Light dots around the code, without which a phone does not find it.
    const EDGE: usize = 4;
    if side == 0 || dark.len() != side * side || rect.width() < 80.0 || rect.height() < 80.0 {
        return;
    }
    let whole = side + 2 * EDGE;
    let dot = rect.width().min(rect.height()) * 0.55 / whole as f32;
    let card = egui::Rect::from_center_size(rect.center(), egui::Vec2::splat(dot * whole as f32));
    painter.rect_filled(card, 0.0, egui::Color32::WHITE);
    let start = card.min + egui::Vec2::splat(dot * EDGE as f32);
    for (y, row) in dark.chunks(side).enumerate() {
        let mut x = 0;
        // Dots side by side are one bar, so no light seam shows between them.
        for run in row.chunk_by(|a, b| a == b) {
            if run.first() == Some(&true) {
                let at = start + egui::vec2(x as f32 * dot, y as f32 * dot);
                let bar = egui::Rect::from_min_size(at, egui::vec2(run.len() as f32 * dot, dot));
                painter.rect_filled(bar, 0.0, egui::Color32::BLACK);
            }
            x += run.len();
        }
    }
    painter.text(
        card.center_top() - egui::vec2(0.0, dot * 2.0),
        egui::Align2::CENTER_BOTTOM,
        "Scan to join the party",
        egui::FontId::proportional((rect.height() * 0.05).clamp(14.0, 60.0)),
        egui::Color32::WHITE,
    );
}
