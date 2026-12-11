//! Settings ▸ Start with the computer: the show this computer goes live with when it starts.
//!
//! The list itself belongs to the system ([`lumap_sources::live_input::startup`]); reading and
//! writing it runs a program, so it happens on a thread of its own and the settings show what
//! it last said. It is read the first time the settings are opened, not before, so a show that
//! never opens them never asks.

use super::LumapApp;
use lumap_sources::live_input::startup::{show_command, StartWithComputer};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

/// What the list said, and what the settings make of it for the open show.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct View {
    /// The system's name ("Windows"), or `None` where lumap cannot start with it yet.
    pub system: Option<&'static str>,
    /// Reading or writing the list.
    pub busy: bool,
    /// This show starts with the computer.
    pub this_show: bool,
    /// lumap starts with the computer, with another show (or the last one opened).
    pub other: bool,
    /// The open show has a file, so it can be started.
    pub saved: bool,
    /// What went wrong the last time.
    pub problem: Option<String>,
}

/// The start-up list, read and written off the UI thread.
pub struct StartUp {
    list: Arc<dyn StartWithComputer>,
    /// What the list holds: `None` until read, then the command or `Some(None)` for nothing.
    registered: Option<Option<String>>,
    job: Option<Receiver<Result<Option<String>, String>>>,
    problem: Option<String>,
}

impl StartUp {
    /// The list of `list`, not read yet.
    pub fn new(list: Arc<dyn StartWithComputer>) -> Self {
        Self {
            list,
            registered: None,
            job: None,
            problem: None,
        }
    }

    /// Writes `command` (`None` takes lumap off the list), then reads the list back.
    pub fn set(&mut self, command: Option<String>) {
        self.spawn(Some(command));
    }

    /// Takes what a finished read or write said. Reads the list the first time it is asked
    /// and has not been. Returns true when something new came.
    pub fn poll(&mut self) -> bool {
        if self.needs_initial_poll() {
            self.spawn(None);
        }
        let Some(job) = &self.job else { return false };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => Err("the start-up list did not answer".into()),
        };
        self.job = None;
        match result {
            Ok(command) => {
                self.registered = Some(command);
                self.problem = None;
            }
            Err(e) => {
                log::warn!("start with the computer: {e}");
                self.registered.get_or_insert(None);
                self.problem = Some(e);
            }
        }
        true
    }

    /// True until the platform startup list has been queried at least once.
    pub fn needs_initial_poll(&self) -> bool {
        self.job.is_none() && self.registered.is_none() && self.list.system().is_some()
    }

    /// True when the startup entry is currently active for `show`.
    pub fn is_keeping_room(&self, show: Option<&Path>) -> bool {
        self.view(show).this_show
    }

    /// Runs a write of `change` (if any) and a read on a thread.
    fn spawn(&mut self, change: Option<Option<String>>) {
        let list = Arc::clone(&self.list);
        let (tx, rx) = std::sync::mpsc::channel();
        let started = std::thread::Builder::new()
            .name("lumap-start-up".into())
            .spawn(move || {
                let result = change
                    .map_or(Ok(()), |command| list.write(command.as_deref()))
                    .and_then(|()| list.read());
                let _ = tx.send(result);
            });
        if started.is_ok() {
            self.job = Some(rx);
        }
    }

    /// What the settings show for the show at `show`.
    pub fn view(&self, show: Option<&Path>) -> View {
        let registered = self.registered.clone().flatten();
        let this_show = match (show, &registered) {
            (Some(show), Some(command)) => command.contains(&show.display().to_string()),
            _ => false,
        };
        View {
            system: self.list.system(),
            busy: self.job.is_some() || (self.registered.is_none() && self.list.system().is_some()),
            this_show,
            other: registered.is_some() && !this_show,
            saved: show.is_some(),
            problem: self.problem.clone(),
        }
    }
}

/// A deterministic restore plan built from a saved show file on disk: which outputs should
/// reopen on their remembered displays, the current local hour for ambient day parts, and the
/// configured room camera to reconnect.
#[derive(Debug, Clone, PartialEq)]
pub struct RestorePlan {
    /// Saved show file path.
    pub show: PathBuf,
    /// Enabled output ids to reopen onto their saved display placements.
    pub outputs: Vec<String>,
    /// Local clock hour (`0.0..24.0`) to restore ambient day-part matching at.
    pub ambient_hour: f64,
    /// Remembered camera device id/name to reconnect when available.
    pub camera: Option<String>,
}

impl RestorePlan {
    /// Computes the restore plan from `project` saved at `show` at local `hour`.
    #[must_use]
    pub fn from_saved(path: &Path, project: &lumap_core::project::Project, hour: f64) -> Self {
        let outputs = project
            .outputs
            .iter()
            .filter(|o| o.enabled && o.placement.is_some())
            .map(|o| o.id.clone())
            .collect();
        let camera =
            (!project.camera.device.trim().is_empty()).then(|| project.camera.device.clone());
        Self {
            show: path.to_path_buf(),
            outputs,
            ambient_hour: hour.rem_euclid(24.0),
            camera,
        }
    }
}

/// Applies `plan` to an opened [`super::Editor`], reopening its remembered outputs, restoring
/// its ambient hour, and keeping its camera assignment ready to reconnect.
pub fn apply_restore_plan(editor: &mut super::Editor, plan: &RestorePlan) {
    if let Some(cam) = &plan.camera {
        if editor.project.camera.device.trim().is_empty() {
            editor.project.camera.device = cam.clone();
        }
    }
    editor.ambient_hour = Some(plan.ambient_hour);
    editor.start_up();
    if !plan.outputs.is_empty() {
        let restored: Vec<String> = plan
            .outputs
            .iter()
            .filter(|id| editor.project.outputs.iter().any(|o| o.id == **id))
            .cloned()
            .collect();
        if !restored.is_empty() {
            editor.open_outputs = restored;
        }
    }
}

/// The program to start: this one.
fn program() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from("lumap"))
}

impl LumapApp {
    /// Keeps the settings' view of the start-up list current and carries out a change asked
    /// for there: on, the open show starts with the computer; off, nothing does.
    pub(crate) fn run_start_up(&mut self) {
        let initial_needed = self.start_up.needs_initial_poll();
        if !self.panels.settings_open && self.panels.start_up_set.is_none() && !initial_needed {
            return;
        }
        if let Some(on) = self.panels.start_up_set.take() {
            let command = match (&self.editor.path, on) {
                (Some(show), true) => Some(show_command(&program(), show)),
                (None, true) => {
                    self.editor.status = "Save the show first: it starts from its file.".into();
                    None
                }
                (_, false) => None,
            };
            if on && command.is_none() {
                return;
            }
            log::info!(
                "start with the computer: {}",
                command.as_deref().unwrap_or("off")
            );
            self.start_up.set(command);
        }
        self.start_up.poll();
        self.panels.start_up = self.start_up.view(self.editor.path.as_deref());
    }
}

/// A start-up list kept in memory, for tests.
#[cfg(test)]
#[derive(Default)]
pub struct FakeList {
    pub command: std::sync::Mutex<Option<String>>,
    pub unsupported: bool,
    pub broken: bool,
}

#[cfg(test)]
impl StartWithComputer for FakeList {
    fn system(&self) -> Option<&'static str> {
        (!self.unsupported).then_some("Windows")
    }

    fn read(&self) -> Result<Option<String>, String> {
        Ok(self.command.lock().map_err(|e| e.to_string())?.clone())
    }

    fn write(&self, command: Option<&str>) -> Result<(), String> {
        if self.broken {
            return Err("access is denied".into());
        }
        *self.command.lock().map_err(|e| e.to_string())? = command.map(String::from);
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn settle(s: &mut StartUp) {
        let until = Instant::now() + Duration::from_secs(5);
        s.poll();
        while s.job.is_some() {
            assert!(Instant::now() < until, "the list never answered");
            std::thread::sleep(Duration::from_millis(2));
            s.poll();
        }
    }

    #[test]
    fn the_list_is_read_once_asked_and_says_which_show_starts() {
        let list = Arc::new(FakeList::default());
        *list.command.lock().unwrap() = Some(r#""lumap.exe" show"#.into());
        let mut s = StartUp::new(list.clone());
        let show = Path::new("/rooms/lounge.lumap.toml");
        assert!(s.view(Some(show)).busy, "not read yet");
        settle(&mut s);
        let v = s.view(Some(show));
        assert_eq!(v.system, Some("Windows"));
        assert!(!v.busy && !v.this_show && v.other && v.saved);
        assert!(v.problem.is_none());

        s.set(Some(show_command(Path::new("/opt/lumap"), show)));
        settle(&mut s);
        let v = s.view(Some(show));
        assert!(v.this_show && !v.other);
        assert!(list
            .command
            .lock()
            .unwrap()
            .as_deref()
            .unwrap()
            .contains("--start-up"));
        assert!(!s.view(Some(Path::new("/rooms/other.toml"))).this_show);
        assert!(!s.view(None).saved);

        s.set(None);
        settle(&mut s);
        let v = s.view(Some(show));
        assert!(!v.this_show && !v.other);
        assert_eq!(*list.command.lock().unwrap(), None);
    }

    #[test]
    fn a_list_that_refuses_says_why_and_a_system_without_one_is_never_asked() {
        let list = Arc::new(FakeList {
            broken: true,
            ..FakeList::default()
        });
        let mut s = StartUp::new(list);
        settle(&mut s);
        s.set(Some("lumap show x".into()));
        settle(&mut s);
        let v = s.view(Some(Path::new("x")));
        assert_eq!(v.problem.as_deref(), Some("access is denied"));
        assert!(!v.this_show);

        let mut none = StartUp::new(Arc::new(FakeList {
            unsupported: true,
            ..FakeList::default()
        }));
        assert!(!none.poll());
        let v = none.view(None);
        assert_eq!(v.system, None);
        assert!(!v.busy);
    }

    #[test]
    fn restore_plan_reopens_outputs_ambient_and_camera() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("room.lumap.toml");
        let mut proj = lumap_core::project::demo_project();
        proj.outputs[0].placement = Some(lumap_core::project::Placement {
            monitor: "DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        proj.camera.device = "Camo Virtual Camera".into();
        proj.save(&path).unwrap();

        let loaded = lumap_core::project::Project::load(&path).unwrap();
        let plan = RestorePlan::from_saved(&path, &loaded, 21.5);
        assert_eq!(plan.outputs, vec![loaded.outputs[0].id.clone()]);
        assert_eq!(plan.camera.as_deref(), Some("Camo Virtual Camera"));
        assert!((plan.ambient_hour - 21.5).abs() < 1e-9);

        let mut editor = super::super::Editor::open(&path).unwrap();
        apply_restore_plan(&mut editor, &plan);
        assert_eq!(editor.open_outputs, vec![loaded.outputs[0].id.clone()]);
        assert!(editor.show_mode);
        assert_eq!(editor.ambient_hour, Some(21.5));
    }
}
