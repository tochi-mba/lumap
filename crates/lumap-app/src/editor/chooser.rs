//! A native picker owns its inputs. Only its continuation touches the editor.
use super::{panels::FileDialogs, LumapApp};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

/// What the status line says while a file box is open.
const CHOOSING: &str = "Choose a file in the box";

type Apply = Box<dyn FnOnce(&mut LumapApp) + Send>;
pub(super) struct PendingFile {
    reply: Receiver<Apply>,
    project: Option<std::path::PathBuf>,
    session_id: u64,
}

impl LumapApp {
    pub(super) fn choose<T: Send + 'static>(
        &mut self,
        pick: impl FnOnce(&mut dyn FileDialogs) -> T + Send + 'static,
        apply: impl FnOnce(&mut Self, T) + Send + 'static,
    ) {
        if self.panels.choosing.is_some() {
            // One box at a time: the one that is open is still waiting for its answer.
            self.editor.status = CHOOSING.into();
            return;
        }
        if self.editor.show_mode {
            return;
        }
        let Some(mut worker) = self.panels.dialogs.worker() else {
            let value = pick(self.panels.dialogs.as_mut());
            apply(self, value);
            return;
        };
        let (tx, reply) = sync_channel::<Apply>(1);
        match std::thread::Builder::new()
            .name("lumap-file-picker".into())
            .spawn(move || {
                let answer = pick(worker.as_mut());
                let _ = tx.send(Box::new(move |app| apply(app, answer)));
            }) {
            Ok(_) => {
                self.panels.choosing = Some(PendingFile {
                    reply,
                    project: self.editor.path.clone(),
                    session_id: self.editor.session_id,
                });
                self.editor.status = CHOOSING.into();
            }
            Err(error) => self.panels.error = Some(error.to_string()),
        }
    }

    pub(super) fn poll_file(&mut self, ctx: &egui::Context) {
        let Some(pending) = self.panels.choosing.take() else {
            return;
        };
        match pending.reply.try_recv() {
            Err(TryRecvError::Empty) => {
                self.panels.choosing = Some(pending);
                ctx.request_repaint_after(std::time::Duration::from_millis(50));
            }
            Err(TryRecvError::Disconnected) => {
                self.panels.error = Some("The file picker closed unexpectedly.".into());
            }
            Ok(apply) => {
                if self.editor.status == CHOOSING {
                    self.editor.status.clear();
                }
                if self.editor.show_mode
                    || self.editor.session_id != pending.session_id
                    || self.editor.path != pending.project
                {
                    self.editor.status = "The show changed. Choose the file again.".into();
                } else {
                    apply(self);
                }
            }
        }
    }
}

#[cfg(test)]
#[test]
fn picker_continuation_waits_without_blocking_frames_and_drops_on_show_switch() {
    let mut app = super::ui_tests::app(super::Editor::new(
        lumap_core::project::demo_project(),
        None,
    ));
    let (send, reply) = sync_channel::<Apply>(1);
    app.panels.choosing = Some(PendingFile {
        reply,
        project: app.editor.path.clone(),
        session_id: app.editor.session_id,
    });
    let ctx = egui::Context::default();
    for _ in 0..10 {
        app.poll_file(&ctx);
        assert!(app.panels.choosing.is_some());
    }
    assert!(send
        .send(Box::new(|app| app.editor.status = "picked".into()))
        .is_ok());
    app.poll_file(&ctx);
    assert_eq!(app.editor.status, "picked");
    assert!(app.panels.choosing.is_none());

    // Switching between two unsaved shows (`path == None`, new `session_id`) discards late results.
    let (send2, reply2) = sync_channel::<Apply>(1);
    app.panels.choosing = Some(PendingFile {
        reply: reply2,
        project: None,
        session_id: app.editor.session_id,
    });
    app.editor = super::Editor::new(lumap_core::project::demo_project(), None);
    assert!(send2
        .send(Box::new(|app| app.editor.status = "wrong-show".into()))
        .is_ok());
    app.poll_file(&ctx);
    assert_eq!(
        app.editor.status,
        "The show changed. Choose the file again."
    );
}

/// A box that stays open on its thread until the test answers it, counting how many opened.
#[cfg(test)]
struct SlowBox {
    answer: std::sync::Arc<std::sync::Mutex<Receiver<std::path::PathBuf>>>,
    opened: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[cfg(test)]
impl FileDialogs for SlowBox {
    fn worker(&self) -> Option<Box<dyn FileDialogs + Send>> {
        Some(Box::new(SlowBox {
            answer: std::sync::Arc::clone(&self.answer),
            opened: std::sync::Arc::clone(&self.opened),
        }))
    }
    fn pick_project(&mut self) -> Option<std::path::PathBuf> {
        self.save_project(None)
    }
    fn save_project(&mut self, _suggested: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
        self.opened
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let answer = self.answer.lock().ok()?;
        answer.recv().ok()
    }
    fn pick_media(&mut self) -> Vec<std::path::PathBuf> {
        Vec::new()
    }
    fn pick_folder(&mut self) -> Option<std::path::PathBuf> {
        None
    }
    fn pick_songs(&mut self) -> Vec<std::path::PathBuf> {
        self.save_project(None).into_iter().collect()
    }
    fn pick_mapping(&mut self) -> Option<std::path::PathBuf> {
        None
    }
    fn save_mapping(&mut self, _suggested_name: &str) -> Option<std::path::PathBuf> {
        None
    }
    fn pick_sound(&mut self) -> Option<std::path::PathBuf> {
        None
    }
    fn pick_track(&mut self) -> Option<std::path::PathBuf> {
        None
    }
}

#[cfg(test)]
#[test]
#[allow(clippy::unwrap_used)]
fn frames_go_on_while_a_box_waits_ten_frames_and_its_answer_is_used_when_it_comes() {
    use std::sync::atomic::Ordering;
    let _lock = super::ui_tests::settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("later.lumap.toml");
    let mut h = super::ui_tests::harness(super::Editor::new(
        lumap_core::project::demo_project(),
        None,
    ));
    let (answer, waiting) = sync_channel::<std::path::PathBuf>(1);
    let opened = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    h.state_mut().panels.dialogs = Box::new(SlowBox {
        answer: std::sync::Arc::new(std::sync::Mutex::new(waiting)),
        opened: std::sync::Arc::clone(&opened),
    });

    // Save as: the box opens on its own thread and the frame that asked for it goes on.
    h.state_mut().save_as();
    assert_eq!(h.state().editor.status, CHOOSING);
    assert!(h.state().panels.choosing.is_some());
    let first = h.ctx.cumulative_frame_nr();
    for n in 1..=10 {
        h.step();
        assert_eq!(
            h.ctx.cumulative_frame_nr(),
            first + n,
            "frame {n} was drawn"
        );
        assert!(h.state().panels.choosing.is_some(), "still waiting");
    }
    assert!(h.state().editor.path.is_none(), "nothing answered yet");

    // Asking for another box while one is open opens none and says why.
    h.state_mut().editor.status.clear();
    h.state_mut().open_dialog();
    assert_eq!(h.state().editor.status, CHOOSING);
    for _ in 0..50 {
        if opened.load(Ordering::SeqCst) > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(opened.load(Ordering::SeqCst), 1, "one box, never two");

    // The answer comes: a later frame takes it and saves there.
    answer.send(target.clone()).unwrap();
    for _ in 0..500 {
        h.step();
        if h.state().panels.choosing.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(h.state().panels.choosing.is_none(), "the answer was taken");
    assert_eq!(h.state().editor.path.as_deref(), Some(target.as_path()));
    assert!(target.is_file(), "the show was saved where the box said");
    assert_ne!(h.state().editor.status, CHOOSING);
}

#[cfg(test)]
#[test]
#[allow(clippy::unwrap_used)]
fn songs_picked_after_not_now_start_no_party() {
    use super::ui_tests::{click, harness, settings_guard};
    let _lock = settings_guard();
    let mut editor = super::Editor::new(lumap_core::project::demo_project(), None);
    editor.edit(|p| p.name = "Living room".into());
    let mut h = harness(editor);
    let (answer, waiting) = sync_channel::<std::path::PathBuf>(1);
    let app = h.state_mut();
    app.editor.jukebox = lumap_session::jukebox::Jukebox::new(std::sync::Arc::new(
        lumap_sources::audio::player::FakeOut::new(0.0),
    ));
    app.panels.dialogs = Box::new(SlowBox {
        answer: std::sync::Arc::new(std::sync::Mutex::new(waiting)),
        opened: std::sync::Arc::default(),
    });
    app.ask_party();
    h.run_steps(3);
    click(&mut h, super::party::MY_SONGS);
    assert!(h.state().panels.choosing.is_some());
    click(&mut h, "No party now");
    answer.send("one.mp3".into()).unwrap();
    for _ in 0..500 {
        h.step();
        if h.state().panels.choosing.is_none() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(h.state().panels.choosing.is_none(), "the answer was taken");
    assert!(!h.state().editor.party_on());
}
