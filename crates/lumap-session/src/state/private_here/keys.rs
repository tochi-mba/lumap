//! The keys of the open show's links (`lumap_core::private_keys`): the secret of each inbound
//! webhook and the key of each room shortcut. Whoever has one can fire the link, so no show
//! file holds them. They stay in the open show, where a link is checked against them, and are
//! kept for it in this computer's settings before anything is written; opening the show puts
//! them back. A show someone sent has none: its links answer nobody until keys are made here.

use super::{Here, DRAFT};
use crate::state::Editor;
use crate::this_computer::ShowHere;
use lumap_core::private_keys::Keys;
use lumap_core::project::Project;

/// Said on opening a show whose file an older lumap wrote with the keys in it.
pub const KEYS_IN_FILE: &str =
    "This show's file holds the keys of its webhooks or room shortcuts. lumap keeps those on \
     this computer now, never in a show, so they leave the file the next time the show is \
     saved. The file as it is now and every copy already shared still hold them: if anyone \
     else has a copy, make new keys under Smart Home & Webhooks and Room shortcuts.";

/// Said when the keys could not be written to this computer's settings.
pub const KEYS_NOT_KEPT: &str =
    "The keys of this show's webhooks and room shortcuts could not be kept on this computer \
     just now (this-computer.toml). They work until you close the show; lumap tries again the \
     next time it saves.";

/// What is known of the open show's keys.
#[derive(Default)]
pub(super) struct KeysHere {
    /// A file of the show may still hold keys: it is not written over before they are kept.
    in_file: bool,
    /// The person was told they are not kept.
    told: bool,
}

impl KeysHere {
    /// The show's file was written, without its keys.
    pub(super) fn written(&mut self) {
        self.in_file = false;
    }
}

/// The keys kept for a show.
fn kept_for(show: &ShowHere) -> Keys {
    Keys {
        hooks: show.hook_keys.clone(),
        shortcuts: show.shortcut_keys.clone(),
    }
}

/// Makes `keys` what is kept for a show.
fn keep_for(show: &mut ShowHere, keys: Keys) {
    show.hook_keys = keys.hooks;
    show.shortcut_keys = keys.shortcuts;
}

impl Here {
    /// Gives `project`, just read from a file, the keys this computer keeps for it. Those the
    /// file itself held stay as they are, and are said once.
    pub(super) fn bring_keys_back(&mut self, project: &mut Project) {
        if !project.keys().is_empty() {
            if !self.keys.in_file {
                self.opening.push(KEYS_IN_FILE.into());
            }
            self.keys.in_file = true;
        }
        project.put_keys(&kept_for(self.show()));
    }
}

impl Editor {
    /// [`Here::bring_keys_back`] for `project`, an earlier copy of the open show: a key the
    /// open show has counts before the one that was kept.
    pub(in crate::state) fn bring_keys_back_to(&mut self, project: &mut Project) {
        let open = self.project.keys();
        self.here.bring_keys_back(project);
        project.put_keys(&open);
    }

    /// Before the open show is written anywhere: its keys are on this computer's disk. False
    /// when they are not and a file of the show still holds them, which then stays as it is.
    pub(super) fn keep_keys_here(&mut self) -> bool {
        let now = self.project.keys();
        let mut done = Ok(());
        if kept_for(self.here.show()) != now {
            let keys = now.clone();
            done = self.here.change_show(|show| keep_for(show, keys));
        }
        // A show with no file yet has them kept beside its draft.
        let draft = self.here.key.is_none() && self.here.dir.is_some();
        let beside = self.here.book.shows.get(DRAFT).map(kept_for);
        if done.is_ok() && draft && beside.unwrap_or_default() != now {
            done = self.here.change(|book| {
                keep_for(book.shows.entry(DRAFT.into()).or_default(), now);
            });
        }
        match done {
            Ok(()) => {
                self.here.keys.told = false;
                true
            }
            Err(why) => {
                log::warn!("the keys of the show's links are not kept on this computer: {why}");
                if self.here.keys.in_file {
                    return false;
                }
                if !std::mem::replace(&mut self.here.keys.told, true) {
                    self.here.tell = Some(KEYS_NOT_KEPT.into());
                }
                true
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "keys_tests.rs"]
mod tests;
