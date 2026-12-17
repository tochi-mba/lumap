//! A native picker owns its inputs. Only its continuation touches the editor.
use super::{
    panels::{FileDialogs, NativeDialogs},
    LumapApp,
};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};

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
        if self.panels.choosing.is_some() || self.editor.show_mode {
            return;
        }
        if !self.panels.dialogs.background() {
            let value = pick(self.panels.dialogs.as_mut());
            apply(self, value);
            return;
        }
        let (tx, reply) = sync_channel::<Apply>(1);
        match std::thread::Builder::new()
            .name("lumap-file-picker".into())
            .spawn(move || {
                let answer = pick(&mut NativeDialogs);
                let _ = tx.send(Box::new(move |app| apply(app, answer)));
            }) {
            Ok(_) => {
                self.panels.choosing = Some(PendingFile {
                    reply,
                    project: self.editor.path.clone(),
                    session_id: self.editor.session_id,
                });
                self.editor.status = "Choose a file in the box".into();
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
                if self.editor.status == "Choose a file in the box" {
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
