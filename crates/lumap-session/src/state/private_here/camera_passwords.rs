//! The passwords of network cameras, as a person at this computer asks for them: kept for this
//! session, or remembered in this computer's own password store until *Forget*.
//!
//! A password is never in the show, never in `this-computer.toml` and never in a sentence here.
//! That file lists only the places that have one (scheme, host and port), so that a room that
//! starts with the computer knows to ask the store. Undo never touches any of it: it is not of
//! the show. The rules for sending one are `lumap_sources::live_input::camera::remembered`'s.

use super::words::plain_name;
use super::{Editor, Here, Say};
use crate::folders::TEST_SANDBOX;
use lumap_control::platform::{delete_secret, load_secret, save_secret};
use lumap_core::project::CameraSlot;
use lumap_sources::live_input::camera::netcam::parse_target;
use lumap_sources::live_input::camera::{
    clear_stream_credentials, forget_password, get_stream_credentials, keep_password, kept_places,
    password_news, password_state, places_of, set_stream_credentials, try_password_again,
    use_store, CameraCredentials, PasswordNews, PasswordState, PasswordStore,
};
use std::collections::BTreeSet;
use std::sync::Arc;

/// A password being kept or forgotten, until the store has answered.
pub(super) struct Asked {
    device: String,
    name: String,
    /// The places the store has not answered about yet.
    places: BTreeSet<String>,
    /// Those it did what was asked for.
    done: BTreeSet<String>,
    /// It refused one of them.
    failed: bool,
    /// What was typed, to go on with for this session should the store not take it.
    creds: Option<CameraCredentials>,
}

/// Windows Credential Manager, the macOS Keychain or the Secret Service.
struct SystemStore;

impl PasswordStore for SystemStore {
    fn save(&self, name: &str, secret: &str) -> Result<(), String> {
        save_secret(name, secret)?;
        // "Remembered" means it was read back: not every system's tool says when it failed.
        match load_secret(name)? {
            Some(kept) if kept == secret => Ok(()),
            _ => Err("it is not there".into()),
        }
    }

    fn load(&self, name: &str) -> Result<Option<String>, String> {
        load_secret(name)
    }

    fn forget(&self, name: &str) -> Result<(), String> {
        delete_secret(name)?;
        match load_secret(name)? {
            None => Ok(()),
            Some(_) => Err("it is still there".into()),
        }
    }
}

/// Lets this computer's real cameras have their passwords remembered in its own store. Called
/// once, as lumap starts; a test never reaches the real store.
pub fn use_this_computers_password_store() {
    if TEST_SANDBOX {
        return;
    }
    use_store(0, Arc::new(SystemStore));
}

impl Here {
    /// Says which places have a remembered password.
    pub(super) fn tell_places(&self) {
        kept_places(self.cameras_scope, &self.book.camera_passwords);
    }

    /// Writes down that `places` have a password in the store, or have none.
    fn list_places(&mut self, places: &BTreeSet<String>, kept: bool) -> Result<(), String> {
        let places = places.clone();
        let done = self.change(move |c| {
            if kept {
                c.camera_passwords.extend(places);
            } else {
                c.camera_passwords.retain(|p| !places.contains(p));
            }
        });
        // With no settings folder nothing else would have said so.
        self.tell_places();
        done
    }
}

/// The names a password typed for the camera `device` is held by in this session.
fn session_names(device: &str) -> Vec<String> {
    let url = parse_target(device).ok().map(|t| t.url);
    std::iter::once(device.to_string()).chain(url).collect()
}

fn hold_for_session(device: &str, creds: &CameraCredentials) {
    for name in session_names(device) {
        set_stream_credentials(&name, creds.clone());
    }
}

fn drop_from_session(device: &str) {
    for name in session_names(device) {
        clear_stream_credentials(&name);
    }
}

/// What a person typed for `device` in this session, when it holds a password.
fn typed_for(device: &str) -> Option<CameraCredentials> {
    let names = session_names(device);
    let mut held = names.iter().filter_map(|n| get_stream_credentials(n));
    held.find(|c| !c.password.is_empty())
}

impl Editor {
    /// How the password of the camera `device` is: remembered, being kept, refused.
    #[must_use]
    pub fn camera_password(&self, device: &str) -> PasswordState {
        password_state(self.cameras.scope(), device)
    }

    /// True when a password typed for the camera `device` counts until lumap closes, and no
    /// longer.
    #[must_use]
    pub fn camera_password_is_for_now(&self, device: &str) -> bool {
        !self.camera_password(device).remembered && typed_for(device).is_some()
    }

    /// A person typed `creds` for the camera `device`, which they call `name`: they count at once
    /// and are tried afresh. `remember` keeps them in this computer's own password store too;
    /// without it one remembered before is forgotten, because it is no longer the camera's.
    #[allow(clippy::needless_pass_by_value)]
    pub fn type_camera_password(
        &mut self,
        device: &str,
        name: &str,
        creds: CameraCredentials,
        remember: bool,
    ) {
        try_password_again(self.cameras.scope(), device);
        hold_for_session(device, &creds);
        if remember && !creds.password.is_empty() {
            self.remember_camera_password(device, name);
        } else if self.camera_password(device).remembered {
            self.forget_places(device, name, places_of(self.cameras.scope(), device));
        }
    }

    /// Remembers on this computer what was typed for the camera `device` in this session. Only
    /// for a camera a person here said yes to. The status line says how it went.
    pub fn remember_camera_password(&mut self, device: &str, name: &str) {
        let name = plain_name(name);
        let Some(creds) = typed_for(device) else {
            return;
        };
        let places = places_of(self.cameras.scope(), device);
        if self.camera_say(device) != Some(Say::Yes) || places.is_empty() {
            self.status = format!(
                "lumap did not remember the password of {name}: allow its address first. The \
                 password works until lumap closes."
            );
            return;
        }
        // The list first: a password in the store that no list names could never be forgotten.
        if let Err(why) = self.here.list_places(&places, true) {
            log::warn!("a camera's password is not remembered: {why}");
            self.status = not_remembered(&name);
            return;
        }
        keep_password(self.cameras.scope(), &places, &creds);
        // From here on it is one address's, and no longer the whole host's.
        drop_from_session(device);
        self.here.passwords_asked.push(Asked {
            device: device.to_string(),
            name,
            places,
            done: BTreeSet::new(),
            failed: false,
            creds: Some(creds),
        });
    }

    /// Forgets the password of the camera `device`: the remembered one and what was typed in
    /// this session. A picture that runs goes on until the camera is opened again.
    pub fn forget_camera_password(&mut self, device: &str, name: &str) {
        drop_from_session(device);
        let places = places_of(self.cameras.scope(), device);
        self.forget_places(device, name, places);
    }

    /// Forgets the password remembered for `place`, which no camera on the list has.
    pub fn forget_camera_password_at(&mut self, place: &str) {
        // The status line is for the whole room to read: it holds no address.
        let places = BTreeSet::from([place.to_string()]);
        self.forget_places("", "a camera that is not on the list", places);
    }

    fn forget_places(&mut self, device: &str, name: &str, places: BTreeSet<String>) {
        if let Err(why) = self.here.list_places(&places, false) {
            log::warn!("a camera's password is not forgotten: {why}");
            self.status = why;
            return;
        }
        forget_password(self.cameras.scope(), &places);
        self.here.passwords_asked.push(Asked {
            device: device.to_string(),
            name: plain_name(name),
            places,
            done: BTreeSet::new(),
            failed: false,
            creds: None,
        });
    }

    /// A person asked for another try with the password lumap has for the camera `device`.
    pub fn try_camera_password_again(&mut self, device: &str) {
        try_password_again(self.cameras.scope(), device);
    }

    /// The places with a remembered password that no camera on the show's list can forget: one
    /// used only as content, or whose address waits for a yes, has no row that says so.
    #[must_use]
    pub fn camera_passwords_elsewhere(&self) -> Vec<String> {
        let kept = &self.here.book.camera_passwords;
        if kept.is_empty() {
            return Vec::new();
        }
        let scope = self.cameras.scope();
        let listed = self.project.camera.views.iter().map(CameraSlot::hub_key);
        let used: BTreeSet<String> = listed
            .filter(|device| {
                self.camera_say(device) == Some(Say::Yes) && self.camera_password(device).remembered
            })
            .flat_map(|device| places_of(scope, &device))
            .collect();
        kept.difference(&used).cloned().collect()
    }

    /// What the store answered since the last frame.
    pub(super) fn hear_passwords(&mut self) {
        for news in password_news(self.cameras.scope()) {
            let (place, went) = match &news {
                PasswordNews::Kept(p) | PasswordNews::Forgotten(p) => (p.clone(), true),
                PasswordNews::NotKept(p) | PasswordNews::NotForgotten(p) => (p.clone(), false),
            };
            let keeping = matches!(news, PasswordNews::Kept(_) | PasswordNews::NotKept(_));
            // Answered in the order asked: the first that waits for this place is the one.
            let at = self
                .here
                .passwords_asked
                .iter()
                .position(|a| a.places.contains(&place) && a.creds.is_some() == keeping);
            // Asked again since, the later answer says how it stands.
            let mut waiting = self.here.passwords_asked.iter().enumerate();
            let overtaken = waiting.any(|(i, a)| Some(i) > at && a.places.contains(&place));
            if !went && !overtaken {
                // What the list says is what the store has.
                let one = BTreeSet::from([place.clone()]);
                if let Err(why) = self.here.list_places(&one, !keeping) {
                    log::warn!("the list of remembered camera passwords is behind: {why}");
                }
            }
            let Some(at) = at else {
                continue;
            };
            let asked = &mut self.here.passwords_asked[at];
            asked.places.remove(&place);
            asked.failed |= !went;
            if went {
                asked.done.insert(place);
            }
            if !asked.places.is_empty() {
                continue;
            }
            let asked = self.here.passwords_asked.remove(at);
            if overtaken {
                continue;
            }
            if keeping && asked.failed && !asked.done.is_empty() {
                // It is said not to be remembered, so it is not: at no place of the camera.
                if let Err(why) = self.here.list_places(&asked.done, false) {
                    log::warn!("the list of remembered camera passwords is behind: {why}");
                }
                forget_password(self.cameras.scope(), &asked.done);
            }
            self.status = match (asked.creds, !asked.failed) {
                (Some(_), true) => format!(
                    "The password of {} is remembered on this computer.",
                    asked.name
                ),
                (Some(creds), false) => {
                    hold_for_session(&asked.device, &creds);
                    not_remembered(&asked.name)
                }
                (None, true) if typed_for(&asked.device).is_some() => format!(
                    "The password of {} works until lumap closes. The one remembered before is \
                     forgotten.",
                    asked.name
                ),
                (None, true) => format!("lumap forgot the password of {}.", asked.name),
                (None, false) => format!(
                    "This computer's password store did not let go of the password of {}. Try \
                     Forget again in a moment.",
                    asked.name
                ),
            };
        }
    }
}

fn not_remembered(name: &str) -> String {
    format!(
        "This computer did not take the password of {name}, so lumap has it only until it \
         closes. Type it again after that, or try to remember it again."
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "camera_passwords_tests.rs"]
mod tests;
