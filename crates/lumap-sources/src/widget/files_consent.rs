//! Per-computer consent gate for local widget files referenced by a show.
//!
//! Wraps [`lumap_core::widget_file_consent::WidgetFileConsents`] so `widget::files` blocks
//! external paths, `..` traversals, and escaping symlinks before returning contents to widgets,
//! the lab, or MCP. When no show context is active (standalone unit tests), reads proceed as
//! before; once [`super::set_show_context`] is called for an opened show, every non-local or
//! escaping file waits for an explicit [`ConsentActor::OwnerAtEditor`] approval on this machine.

pub use lumap_core::widget_file_consent::{
    classify_widget_file, consent_question, file_name_of, human_path_label,
    not_this_one_button_label, show_it_button_label, ConsentActor, ConsentAnswer, FileReadOutcome,
    PathClass, WidgetFileConsentKey, WidgetFileConsents, NOT_THIS_ONE_LABEL, SHOW_IT_LABEL,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Identity of the currently open show and computer used for widget-file consent checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowFileContext {
    /// Identifier of this computer (so copying a show elsewhere asks again).
    pub machine_id: String,
    /// Stable identifier of the open show file or folder.
    pub show_key: String,
    /// Folder containing the open show file.
    pub show_dir: String,
    /// True while a live show is running (questions stay quiet and widgets remain empty).
    pub live_show_running: bool,
}

/// Stateful consent gate owned by [`super::Files`].
#[derive(Debug, Default)]
pub(super) struct ConsentGate {
    context: Option<ShowFileContext>,
    book: WidgetFileConsents,
    pending: BTreeMap<String, FileReadOutcome>,
}

impl ConsentGate {
    pub(super) fn set_context(&mut self, context: Option<ShowFileContext>) {
        self.context = context;
        self.pending.clear();
    }

    pub(super) fn set_live_show(&mut self, running: bool) {
        if let Some(ctx) = &mut self.context {
            ctx.live_show_running = running;
        }
    }

    pub(super) fn replace_book(&mut self, book: WidgetFileConsents) {
        self.book = book;
        self.pending.clear();
    }

    pub(super) fn snapshot_book(&self) -> WidgetFileConsents {
        self.book.clone()
    }

    pub(super) fn pending(&self) -> Vec<(String, FileReadOutcome)> {
        self.pending
            .iter()
            .map(|(p, outcome)| (p.clone(), outcome.clone()))
            .collect()
    }

    pub(super) fn check_with_symlink(&mut self, path: &str, escapes: bool) -> FileReadOutcome {
        let Some(ctx) = &self.context else {
            return FileReadOutcome::Allow;
        };
        let outcome = self.book.check_read(
            &ctx.machine_id,
            &ctx.show_key,
            &ctx.show_dir,
            path,
            escapes,
            ctx.live_show_running,
        );
        if outcome.can_read_contents() {
            self.pending.remove(path);
        } else {
            self.pending.insert(path.to_owned(), outcome.clone());
        }
        outcome
    }

    pub(super) fn check_pre_queue(&mut self, path: &str) -> bool {
        self.check_with_symlink(path, false).can_read_contents()
    }

    pub(super) fn check_on_loader(&mut self, path: &str, check_symlinks: bool) -> bool {
        let escapes = match (&self.context, check_symlinks) {
            (Some(ctx), true) => symlink_escapes_dir(&ctx.show_dir, path),
            _ => false,
        };
        self.check_with_symlink(path, escapes).can_read_contents()
    }

    pub(super) fn set_answer(
        &mut self,
        actor: ConsentActor,
        path: &str,
        answer: ConsentAnswer,
    ) -> Result<(), &'static str> {
        let Some(ctx) = &self.context else {
            return Err("No show is open for widget file consent.");
        };
        let key = WidgetFileConsentKey::new(&ctx.machine_id, &ctx.show_key, path);
        self.book.set_answer(actor, key, answer)?;
        if answer == ConsentAnswer::ShowIt {
            self.pending.remove(path);
        } else {
            self.pending
                .insert(path.to_owned(), FileReadOutcome::Denied);
        }
        Ok(())
    }

    pub(super) fn revoke(&mut self, actor: ConsentActor, path: &str) -> Result<bool, &'static str> {
        let Some(ctx) = &self.context else {
            return Err("No show is open for widget file consent.");
        };
        let key = WidgetFileConsentKey::new(&ctx.machine_id, &ctx.show_key, path);
        let removed = self.book.revoke(actor, &key)?;
        if removed {
            self.pending.remove(path);
        }
        Ok(removed)
    }
}

/// Checks on disk whether `requested_path` resolves outside `show_dir` (for example via a symlink).
///
/// Only called on the loader thread, never on the frame thread.
pub(super) fn symlink_escapes_dir(show_dir: &str, requested_path: &str) -> bool {
    let base = show_dir.trim();
    if base.is_empty() {
        return false;
    }
    let Ok(canon_base) = std::fs::canonicalize(base) else {
        return false;
    };
    let req = Path::new(requested_path.trim());
    let candidate: PathBuf = if req.is_absolute() {
        req.to_path_buf()
    } else {
        Path::new(base).join(req)
    };
    let Ok(canon_target) = std::fs::canonicalize(&candidate) else {
        return false;
    };
    !canon_target.starts_with(&canon_base)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{Disk, Files, RealDisk};
    use super::*;
    use crate::Frame;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, SystemTime};

    const LIMIT: Duration = Duration::from_secs(10);

    struct CountingDisk {
        reads: AtomicUsize,
        content: String,
    }

    impl Disk for CountingDisk {
        fn list(&self, _folder: &str) -> Vec<PathBuf> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Vec::new()
        }
        fn modified(&self, _path: &Path) -> Option<SystemTime> {
            Some(SystemTime::UNIX_EPOCH)
        }
        fn read_text(&self, _path: &Path) -> Option<String> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Some(self.content.clone())
        }
        fn load_photo(&self, _path: &Path) -> Option<Frame> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            Some(Frame::solid(2, 2, [255, 0, 0, 255]))
        }
    }

    fn show_ctx(machine_id: &str, show_dir: &str, live: bool) -> ShowFileContext {
        ShowFileContext {
            machine_id: machine_id.to_owned(),
            show_key: "sent-show".to_owned(),
            show_dir: show_dir.to_owned(),
            live_show_running: live,
        }
    }

    #[test]
    fn outside_file_and_traversal_stay_empty_until_owner_approves() {
        struct SharedCounting(Arc<CountingDisk>);
        impl Disk for SharedCounting {
            fn list(&self, f: &str) -> Vec<PathBuf> {
                self.0.list(f)
            }
            fn modified(&self, p: &Path) -> Option<SystemTime> {
                self.0.modified(p)
            }
            fn read_text(&self, p: &Path) -> Option<String> {
                self.0.read_text(p)
            }
            fn load_photo(&self, p: &Path) -> Option<Frame> {
                self.0.load_photo(p)
            }
        }
        let disk = Arc::new(CountingDisk {
            reads: AtomicUsize::new(0),
            content: "TOP SECRET".to_owned(),
        });
        let files = Files::new(Box::new(SharedCounting(Arc::clone(&disk))), Duration::ZERO);
        files.set_show_context(Some(show_ctx("pc-1", "/shows/sent", false)));

        let outside = "/home/alex/Documents/todo.txt";
        let traversal = "../secret/todo.txt";
        let inside = "notes/todo.txt";

        // Outside and `..` are blocked before any disk read happens.
        assert_eq!(files.text_file(outside), None);
        assert_eq!(files.text_file(traversal), None);
        assert!(files.settle(LIMIT));
        assert_eq!(disk.reads.load(Ordering::SeqCst), 0);

        let pending = files.pending_widget_files();
        assert_eq!(pending.len(), 2);
        let outside_outcome = pending
            .iter()
            .find(|(p, _)| p == outside)
            .map(|(_, o)| o.clone())
            .unwrap();
        assert_eq!(
            outside_outcome,
            FileReadOutcome::AskOwner {
                question: consent_question(outside),
                show_label: "Show it: todo.txt".to_owned(),
                refuse_label: "Not this one: todo.txt".to_owned(),
                full_path: outside.to_owned(),
            }
        );

        // Beside-show relative path reads without asking.
        assert_eq!(files.text_file(inside), None);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(inside).as_deref(), Some("TOP SECRET"));
        assert_eq!(disk.reads.load(Ordering::SeqCst), 1);

        // Non-owner programs cannot grant or revoke (Decision D12).
        for actor in [
            ConsentActor::Mcp,
            ConsentActor::Lab,
            ConsentActor::Sdk,
            ConsentActor::Automation,
        ] {
            assert!(files
                .answer_widget_file(actor, outside, ConsentAnswer::ShowIt)
                .is_err());
            assert!(files.revoke_widget_file(actor, outside).is_err());
        }
        assert_eq!(files.text_file(outside), None);

        // Owner approves: file now reads.
        assert!(files
            .answer_widget_file(ConsentActor::OwnerAtEditor, outside, ConsentAnswer::ShowIt)
            .is_ok());
        assert_eq!(files.text_file(outside), None);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(outside).as_deref(), Some("TOP SECRET"));

        // A consent book snapshot works on pc-1 and asks again on pc-2.
        let reloaded = files.consent_book_snapshot();
        let pc1_again = Files::new(Box::new(SharedCounting(Arc::clone(&disk))), Duration::ZERO);
        pc1_again.set_show_context(Some(show_ctx("pc-1", "/shows/sent", false)));
        pc1_again.load_consent_book(reloaded.clone());
        assert_eq!(pc1_again.check_widget_file(outside), FileReadOutcome::Allow);

        let pc2 = Files::new(Box::new(SharedCounting(Arc::clone(&disk))), Duration::ZERO);
        pc2.set_show_context(Some(show_ctx("pc-2", "/shows/sent", false)));
        pc2.load_consent_book(reloaded);
        assert_eq!(pc2.text_file(outside), None);
        assert!(matches!(
            pc2.check_widget_file(outside),
            FileReadOutcome::AskOwner { .. }
        ));

        // Revoking clears the cached content immediately.
        let before_changes = files.changes();
        assert_eq!(
            files.revoke_widget_file(ConsentActor::OwnerAtEditor, outside),
            Ok(true)
        );
        assert!(files.changes() > before_changes);
        assert_eq!(files.text_file(outside), None);
    }

    #[test]
    fn live_show_waits_quietly_and_not_this_one_is_remembered() {
        let files = Files::new(Box::new(RealDisk), Duration::ZERO);
        files.set_show_context(Some(show_ctx("pc-1", "/shows/sent", true)));
        let outside = "/home/alex/Documents/notes.txt";
        assert_eq!(files.text_file(outside), None);
        assert!(matches!(
            files.check_widget_file(outside),
            FileReadOutcome::WaitQuietInLiveShow { .. }
        ));

        files.set_live_show(false);
        assert!(files
            .answer_widget_file(
                ConsentActor::OwnerAtEditor,
                outside,
                ConsentAnswer::NotThisOne
            )
            .is_ok());
        assert_eq!(files.check_widget_file(outside), FileReadOutcome::Denied);
        assert_eq!(files.text_file(outside), None);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_escaping_show_folder_is_blocked_until_approved() {
        use std::os::unix::fs::symlink;
        let root = std::env::temp_dir().join(format!("lumap-widget-sym-{}", std::process::id()));
        let show_dir = root.join("show");
        let outside_dir = root.join("secret");
        std::fs::create_dir_all(&show_dir).unwrap();
        std::fs::create_dir_all(&outside_dir).unwrap();
        let secret = outside_dir.join("private.txt");
        std::fs::write(&secret, "do not leak").unwrap();
        let link = show_dir.join("link.txt");
        symlink(&secret, &link).unwrap();

        let files = Files::new(Box::new(RealDisk), Duration::ZERO);
        files.set_show_context(Some(show_ctx("pc-1", &show_dir.to_string_lossy(), false)));
        let link_str = link.to_string_lossy().to_string();
        assert_eq!(files.text_file(&link_str), None);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(&link_str), None);

        assert!(files
            .answer_widget_file(
                ConsentActor::OwnerAtEditor,
                &link_str,
                ConsentAnswer::ShowIt
            )
            .is_ok());
        files.text_file(&link_str);
        assert!(files.settle(LIMIT));
        assert_eq!(files.text_file(&link_str).as_deref(), Some("do not leak"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(windows)]
    #[test]
    fn canonical_outside_path_helper_detects_escape() {
        let root = std::env::temp_dir().join(format!("lumap-widget-esc-{}", std::process::id()));
        let show_dir = root.join("show");
        let outside_dir = root.join("outside");
        std::fs::create_dir_all(&show_dir).unwrap();
        std::fs::create_dir_all(&outside_dir).unwrap();
        let inside_file = show_dir.join("ok.txt");
        let outside_file = outside_dir.join("nope.txt");
        std::fs::write(&inside_file, "ok").unwrap();
        std::fs::write(&outside_file, "nope").unwrap();

        assert!(!symlink_escapes_dir(
            &show_dir.to_string_lossy(),
            &inside_file.to_string_lossy()
        ));
        assert!(symlink_escapes_dir(
            &show_dir.to_string_lossy(),
            &outside_file.to_string_lossy()
        ));
        let _ = std::fs::remove_dir_all(&root);
    }
}
