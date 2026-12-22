//! The app's half of first light, the guided first run: it does what the pages lead to (lights
//! the projector, starts the camera's look at the wall, puts a piece on, saves) and tells them
//! what came of it. The pages are `panels/first_light.rs`'s, and which one is up is
//! `lumap_session::first_light`'s.

use super::panels::first_light::{self, Asked, Run, View};
use super::panels::shell::Workspace;
use super::panels::steps::sees::SeesAnswer;
use super::panels::Actions;
use super::scan::{Kind, Phase, ScanSession};
use super::{panels, LumapApp, MonitorInfo, Pending};
use crate::editor::Editor;
use eframe::egui;
use lumap_core::project::Project;
use lumap_session::first_light::{name, wear, Do, Eye, FirstLight, Page, Press};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How often the pages look again by themselves, for a projector or a camera that came.
const LOOK_EVERY: Duration = Duration::from_millis(500);

/// What a show that is not saved yet is called today.
fn todays_name() -> String {
    let now = i64::try_from(crate::recover::now_unix_secs()).unwrap_or_default();
    let offset = lumap_sources::live_input::localtime::utc_offset();
    let (_, month, day) = lumap_core::sun::civil_from_unix_secs(now, offset);
    name::called(month, day)
}

impl LumapApp {
    /// Puts the first page up, or the one a run that was closed in the middle stood on. False
    /// while a show runs.
    pub(super) fn begin_first_light(&mut self) -> bool {
        if self.editor.show_mode {
            return false;
        }
        let now = Instant::now();
        let from_home = self.panels.home;
        self.stop_looking(now);
        self.editor.exit_tool_stage();
        // A projector that was plugged in a moment ago counts.
        self.displays_listed = None;
        let left = self.settings.first_light.clone().filter(|f| f.exists());
        let opened = left.filter(|file| {
            self.editor.path.as_ref() == Some(file) || self.perform(Pending::Open(file.clone()))
        });
        let free = self.light_displays();
        if let Some(file) = opened {
            self.go_on_with_first_light(file, &free, from_home);
        } else {
            let (machine, todo) = FirstLight::begin(&free);
            let run = Run::new(machine, self.editor.path.clone(), from_home);
            self.panels.first_light = Some(Box::new(run));
            self.first_light_do(todo, now);
        }
        self.panels.home = false;
        self.panels.settings_open = false;
        self.panels.missing = None;
        // Rig keeps the camera on; here it is asked for when its page comes.
        self.panels.workspace = Workspace::Design;
        true
    }

    /// The show of a run that was closed in the middle is open: back to its page, with the wall
    /// lit again.
    fn go_on_with_first_light(&mut self, file: PathBuf, free: &[String], from_home: bool) {
        let outputs = &self.editor.project.outputs;
        let lit: Vec<String> = outputs
            .iter()
            .filter_map(|o| o.placement.as_ref().map(|p| p.monitor.clone()))
            .collect();
        let known = outputs.iter().any(|o| o.scan.is_some());
        let mut run = Run::new(FirstLight::again(free, file, lit, known), None, from_home);
        run.ours = true;
        run.coming_back = true;
        self.panels.first_light = Some(Box::new(run));
        super::frame_actions::open_placed_outputs(&mut self.editor, &self.monitors);
    }

    /// The displays the light could go to: every one but this window's.
    fn light_displays(&self) -> Vec<String> {
        let here = self
            .editor_monitor
            .as_deref()
            .and_then(|name| self.monitors.iter().position(|m| m.name == name))
            .unwrap_or(0);
        let others = self.monitors.iter().enumerate().filter(|(i, _)| *i != here);
        others.map(|(_, m)| m.name.clone()).collect()
    }

    /// One frame of the pages.
    pub(super) fn first_light_frame(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        now: Instant,
    ) {
        if self.first_light_is_over() {
            self.panels.first_light = None;
            ctx.request_repaint();
            return;
        }
        self.follow_first_light(now);
        let (cameras, searching) = self.cameras_for_first_light();
        let Some(mut run) = self.panels.first_light.take() else {
            return;
        };
        let view = View {
            monitors: &self.monitors,
            here: self.editor_monitor.as_deref(),
            cameras,
            searching,
            wall: &self.settings.wall_sim,
            format: self.surface_format,
            now,
        };
        let asked = first_light::page(ui, &mut self.editor, &mut self.canvas, &mut run, &view);
        self.panels.first_light = Some(run);
        for ask in asked {
            match ask {
                Asked::Press(press) => self.first_light_press(press, now),
                Asked::FindCameras => self.camera.refresh(),
            }
            ctx.request_repaint();
        }
        let mut actions = Actions::default();
        panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
        self.run_actions(actions, ctx);
        ctx.request_repaint_after(LOOK_EVERY);
    }

    /// Escape and the help key on the pages.
    pub(super) fn first_light_keys(&mut self, escape: bool, help: bool) {
        if let Some(run) = self.panels.first_light.as_mut().filter(|_| escape) {
            // Escape takes the keyboard away from the page's button: it gets it back.
            run.give_back_the_keyboard();
        }
        let press = if escape {
            Press::Escape
        } else if help {
            Press::Help
        } else {
            return;
        };
        self.first_light_press(press, Instant::now());
    }

    fn first_light_press(&mut self, press: Press, now: Instant) {
        let Some(run) = &mut self.panels.first_light else {
            return;
        };
        run.said = None;
        let todo = run.machine.press(press);
        self.first_light_do(todo, now);
    }

    /// Whether another show took the place of the one these pages make: a phone, the lab or a
    /// file opened it.
    fn first_light_is_over(&self) -> bool {
        let Some(run) = &self.panels.first_light else {
            return true;
        };
        let another = match self.editor.path.as_deref() {
            Some(path) => run.machine.file() != Some(path),
            None => self.editor.project.outputs.is_empty(),
        };
        run.ours && another
    }

    /// Tells the pages what changed since the last frame, and does what follows from it.
    fn follow_first_light(&mut self, now: Instant) {
        self.panels.scan_sheet = false;
        self.answer_for_the_new_show();
        let free = self.light_displays();
        let loading = self.editor.scans.any_loading();
        let looks = self.panels.first_light.as_ref();
        let looks = looks.is_some_and(|r| r.machine.page() == Page::Looking);
        let eye = looks.then(|| self.first_light_eye(now));
        let trouble = self.panels.error.take();
        let Some(run) = &mut self.panels.first_light else {
            return;
        };
        if run.ours && self.editor.path.is_none() {
            // Nothing somebody made is in it yet: closing lumap has nothing to ask about.
            self.editor.dirty = false;
        }
        if trouble.is_some() {
            run.said = trouble;
        }
        if run.coming_back && !loading {
            run.coming_back = false;
            run.made = wear::made_before(&self.editor);
            if let Some((piece, on)) = wear::worn(&self.editor) {
                run.machine.resume(piece, on);
            }
        }
        let mut todo = run.machine.displays(&free);
        let ready = eye == Some(Eye::Ready);
        if let Some(eye) = eye {
            todo.extend(run.machine.looking(eye, now));
        }
        if ready {
            self.close_scan();
        }
        self.first_light_do(todo, now);
    }

    /// A second look at the wall asks what to do with the surfaces of the first. These pages
    /// made them all, so they stay, and nothing is asked.
    fn answer_for_the_new_show(&mut self) {
        if let Some(scan) = &mut self.scan {
            if *scan.phase() == Phase::Done && scan.reviewing() && !scan.comparing() {
                scan.take_unanswered();
            }
        }
    }

    /// How the camera's look at the wall stands.
    fn first_light_eye(&mut self, now: Instant) -> Eye {
        if let Some(why) = self.panels.error.take() {
            return Eye::Failed(why);
        }
        if self.panels.sees.ask.is_some() {
            return Eye::NotSeen;
        }
        if let Some(check) = &self.panels.sees.now {
            return Eye::Choosing(check.progress);
        }
        if self.live.sight.waits() {
            return Eye::Waking(None);
        }
        let Some(scan) = &self.scan else {
            return Eye::Idle;
        };
        match scan.phase() {
            Phase::Adjust(advice) => turn(scan, advice),
            Phase::Showing if scan.waiting_for_camera() => {
                Eye::Waking(scan.camera_problem().map(str::to_string))
            }
            Phase::Showing => {
                let p = scan.progress();
                let of_this = p.frame as f32 / p.frames.max(1) as f32;
                let far = (p.index as f32 + of_this) / p.of.max(1) as f32;
                Eye::Reading(far.clamp(0.0, 1.0), scan.time_left(now))
            }
            Phase::Decoding => Eye::Thinking,
            Phase::Failed(why) => Eye::Failed(why.clone()),
            Phase::Cancelled => Eye::Idle,
            Phase::Done => self.first_light_result(scan),
        }
    }

    /// What came of a scan that is done.
    fn first_light_result(&self, scan: &ScanSession) -> Eye {
        if !self.live.settled || self.live.closer.busy() || self.editor.scans.any_loading() {
            Eye::Thinking
        } else if self.editor.reveal.is_some() {
            Eye::Showing
        } else if !self.editor.scans.ready().is_empty() {
            Eye::Ready
        } else if scan.problems().is_empty() {
            Eye::Failed(self.editor.status.clone())
        } else {
            Eye::Failed(scan.problems().join(" "))
        }
    }

    /// How many cameras there are, and whether they are being looked for. Nothing is asked of
    /// the computer before the page that is about the camera.
    fn cameras_for_first_light(&mut self) -> (usize, bool) {
        let run = self.panels.first_light.as_ref();
        if run.is_none_or(|r| r.machine.page().step() != 1) {
            return (0, false);
        }
        let chosen = usize::from(self.camera_device().is_some());
        let listed = self.camera.devices().len();
        (listed.max(chosen), self.camera.looking())
    }

    fn first_light_do(&mut self, todo: Vec<Do>, now: Instant) {
        for what in todo {
            match what {
                Do::Light(displays) => {
                    let every = self.monitors.iter();
                    let on = every.filter(|m| displays.contains(&m.name));
                    let on: Vec<MonitorInfo> = on.cloned().collect();
                    self.open_first_light_show(wear::lit_show(&todays_name(), &on), now);
                    super::frame_actions::open_placed_outputs(&mut self.editor, &self.monitors);
                }
                Do::Practice => {
                    self.open_first_light_show(wear::practice_show(&todays_name()), now);
                }
                Do::Look => {
                    self.stop_looking(now);
                    let look = Actions {
                        scan: Some((Kind::Full, None)),
                        ..Actions::default()
                    };
                    self.run_scan_action(&look, now);
                    self.panels.scan_sheet = false;
                }
                Do::StopLooking => self.stop_looking(now),
                Do::CheckAgain => {
                    if let Some(scan) = &mut self.scan {
                        scan.retry();
                    }
                }
                Do::TakeAsIs => {
                    if let Some(scan) = &mut self.scan {
                        scan.accept();
                    }
                }
                Do::Wear(piece, on) => {
                    if let Some(run) = &mut self.panels.first_light {
                        let made = &mut run.made;
                        run.said = wear::wear(&mut self.editor, piece, on.as_ref(), made).err();
                    }
                }
                Do::Save => self.save_first_light(),
                Do::SaveElsewhere => self.save_first_light_elsewhere(),
                Do::Open => self.open_what_first_light_made(),
                Do::Leave => self.leave_first_light(now),
            }
        }
    }

    /// Goes on with `show` in place of the one that is open, with every projector window closed.
    fn open_first_light_show(&mut self, show: Project, now: Instant) {
        self.stop_looking(now);
        self.record_ends_with_its_show();
        self.reset_placed_check();
        let fresh = Editor::with_cameras(show, None, self.editor.cameras.clone());
        let mut old = std::mem::replace(&mut self.editor, fresh);
        self.editor.adopt_services(&mut old);
        self.editor.open_outputs.clear();
        // Windows are known by their projector's name, which may be on another display now.
        self.wall.clear();
        self.canvas.reset_view();
        self.arranged_for = None;
        if let Some(run) = &mut self.panels.first_light {
            if !run.ours {
                run.came_from.clone_from(&old.path);
                run.ours = true;
            }
            run.made.clear();
        }
    }

    /// Gives the wall back from whatever the camera is doing with it.
    fn stop_looking(&mut self, now: Instant) {
        let stop = Actions {
            sees_answer: Some(SeesAnswer::Stop),
            ..Actions::default()
        };
        self.run_sees_actions(&stop, now);
        self.cancel_scan();
        if self.live.closer.busy() {
            self.live.closer.skip();
        }
        self.editor.reveal = None;
        self.close_scan();
    }

    /// Saves the show over its own file, or for the first time under today's name in the
    /// person's documents. A show that is there already is never written over.
    fn save_first_light(&mut self) {
        let Some(run) = &mut self.panels.first_light else {
            return;
        };
        let known = run.machine.file().map(Path::to_path_buf);
        let place = known.or_else(|| {
            let folder = lumap_session::folders::documents_dir()?.join("lumap");
            name::free(&folder, &todays_name()).map(|(_, file)| file)
        });
        if let Some(file) = place {
            self.save_first_light_at(&file);
        } else {
            run.machine
                .not_saved("It is not saved yet: there is no folder for your documents.");
        }
    }

    fn save_first_light_at(&mut self, file: &Path) {
        self.editor.project.name = name::of(file);
        self.save_to(file);
        let why = self.panels.error.take();
        let Some(run) = &mut self.panels.first_light else {
            return;
        };
        if let Some(why) = why {
            run.machine.not_saved(format!("It is not saved yet. {why}"));
            return;
        }
        run.machine.saved(file.to_path_buf());
        // Kept is the end of it: there is nothing left to come back to.
        let unfinished = run.machine.page() != Page::Kept;
        let left = unfinished.then(|| file.to_path_buf());
        if self.settings.first_light != left {
            self.settings.first_light = left;
            self.settings.save();
        }
    }

    fn save_first_light_elsewhere(&mut self) {
        self.choose(
            |dialogs| dialogs.save_project(None),
            |app, answer: Option<PathBuf>| {
                if let Some(file) = answer {
                    app.save_first_light_at(&file);
                } else if let Some(run) = &mut app.panels.first_light {
                    run.machine.not_saved("It is not saved yet.");
                }
            },
        );
    }

    /// Nothing is left to go on with.
    fn first_light_done(&mut self) -> Option<Box<Run>> {
        if self.settings.first_light.take().is_some() {
            self.settings.save();
        }
        self.panels.first_light.take()
    }

    /// The editor, on the show that was made, with the wall as it is.
    fn open_what_first_light_made(&mut self) {
        let Some(run) = self.first_light_done() else {
            return;
        };
        self.panels.home = false;
        self.panels.workspace = Workspace::Design;
        if run.machine.practice() {
            self.wall_sim.open = true;
            self.panels.wall_sim_open = true;
        }
        let name = &self.editor.project.name;
        self.editor.status = format!("{name} is open. Everything on it can be changed here.");
    }

    /// Out of the pages, with the wall dark. A show that was saved stays open; otherwise what
    /// was open before is again.
    fn leave_first_light(&mut self, now: Instant) {
        let Some(run) = self.first_light_done() else {
            return;
        };
        self.stop_looking(now);
        self.panels.home = run.from_home;
        if !run.ours {
            return;
        }
        self.editor.open_outputs.clear();
        self.wall.clear();
        if run.machine.file().is_some() {
            self.panels.home = true;
            return;
        }
        self.editor.dirty = false;
        let back = run.came_from.filter(|p| p.exists());
        if !back.is_some_and(|show| self.perform(Pending::Open(show))) {
            self.load_demo_show(2);
            self.panels.home = true;
            return;
        }
        self.panels.home = run.from_home;
    }
}

/// The camera has to be turned first: by how much, and whether going on as it is can work.
fn turn(scan: &ScanSession, advice: &[String]) -> Eye {
    let blind = scan.framing().is_some_and(|f| {
        f.problems
            .iter()
            .any(lumap_vision::framing::Problem::is_blocking)
    });
    // The worst comes first, and one thing at a time is enough.
    let advice = advice.first().cloned().unwrap_or_default();
    Eye::Turn { advice, blind }
}
