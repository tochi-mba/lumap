//! The addresses the open show wants lumap to call by itself: its cameras', what wakes them, and
//! the computer a game's messages go to.
//!
//! Nothing is called for them before a person at this computer says yes. The answers are this
//! computer's, not one show's: a camera allowed once opens by itself in every show here, and in
//! a room that starts with the computer. Typing an address, or picking a camera lumap found on
//! the network, is a yes too. A camera's answers go to the one gate every camera is opened
//! through (`lumap_sources::live_input::camera::allow_only`), so nothing here has to know who
//! opens one.

use super::words::{plain_name, shown, MOST_SENT};
use super::{Here, Say};
use crate::state::Editor;
use lumap_core::project::{CameraKind, Project, SourceKind};
use lumap_sources::live_input::camera::{
    addresses_of, addresses_with_announced, allow_only, redact_url, refused,
};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::net::IpAddr;

/// An address the show wants called without a rule asking for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AskedAddress {
    /// What a yes or a no to it is given by: every address in [`Self::calls`].
    pub key: String,
    /// What a yes does, in plain words: "Open the camera Sofa".
    pub does: String,
    /// Where the calls go and what is sent, for a person to read.
    pub explains: String,
    /// The addresses, whole: scheme, host, port, path and query.
    pub calls: Vec<String>,
    /// What this computer says about it.
    pub say: Say,
}

/// Where a game's messages go, as it is compared: `None` when they go nowhere. Loopback hosts
/// (`localhost`, `127.0.0.1`, `::1`, `[::1]`) are normalised and still asked about so a show
/// from another computer cannot start following hands or sending to a local port without consent.
fn game_address(project: &Project) -> Option<String> {
    let game = &project.game;
    let raw = game.osc_host.trim().to_lowercase();
    if !game.enabled || game.osc_port == 0 || raw.is_empty() {
        return None;
    }
    let unbracketed = raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(&raw);
    let host = if unbracketed == "localhost" {
        "127.0.0.1".to_string()
    } else if let Ok(ip) = unbracketed.parse::<IpAddr>() {
        match ip {
            IpAddr::V6(v6) if v6.is_loopback() => "[::1]".to_string(),
            IpAddr::V6(v6) => format!("[{v6}]"),
            IpAddr::V4(v4) => v4.to_string(),
        }
    } else {
        let mut out = String::new();
        for c in raw.chars() {
            if c.is_ascii_graphic() {
                out.push(c);
            } else {
                out.extend(c.escape_unicode());
            }
        }
        out
    };
    Some(format!("osc://{host}:{}", game.osc_port))
}

/// True when a normalised `osc://host:port` target points to a loopback address on this computer.
fn is_local_osc(url: &str) -> bool {
    let Some((host, _port)) = url.strip_prefix("osc://").and_then(|r| r.rsplit_once(':')) else {
        return false;
    };
    let unbracketed = host
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(host);
    unbracketed == "localhost"
        || unbracketed
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// Every camera the show names, by the key it is opened by, with what it is called there.
fn cameras(project: &Project) -> Vec<(String, String)> {
    let setup = &project.camera;
    let slots = setup.all_slots().into_iter();
    let mut out: Vec<(String, String)> = slots.map(|s| (s.hub_key(), s.name)).collect();
    // Named by the older fields too, whatever the list says.
    for device in [&setup.device, &setup.draw_device] {
        out.push((device.clone(), String::new()));
    }
    for source in &project.sources {
        if let SourceKind::Camera { device } = &source.kind {
            out.push((device.clone(), source.id.clone()));
        }
    }
    out
}

/// True when the last of `calls` is where the camera itself says its picture is, since it was
/// woken: only that is an `rtsp` address after another one (see `addresses_with_announced`).
fn camera_named_the_last(calls: &[String]) -> bool {
    calls.len() > 1 && calls.last().is_some_and(|a| a.starts_with("rtsp"))
}

/// What a no to `calls` is kept under. What a camera said of itself is not known before it is
/// woken again, so the no is to the camera without it as well.
fn refused_as(calls: &[String]) -> Vec<String> {
    let mut out = vec![calls.join(" ")];
    if camera_named_the_last(calls) {
        out.push(calls[..calls.len() - 1].join(" "));
    }
    out
}

impl Here {
    /// Every address calling the camera `device` takes; none for a camera of this computer's or
    /// one whose address lumap cannot read.
    fn calls_of(&self, device: &str) -> Vec<String> {
        addresses_with_announced(self.cameras_scope, device).unwrap_or_default()
    }

    /// Says to the gate every camera is opened through which addresses may be called now.
    pub(super) fn open_gate(&self) {
        refused(self.cameras_scope, &self.book.addresses_refused);
        allow_only(self.cameras_scope, &self.book.addresses);
        self.tell_places();
    }

    /// What this computer says of calling all of `calls`.
    fn say_of(&self, calls: &[String]) -> Say {
        if calls.iter().all(|a| self.book.addresses.contains(a)) {
            Say::Yes
        } else if self.book.addresses_refused.contains(&calls.join(" ")) {
            Say::No
        } else {
            Say::Unanswered
        }
    }

    /// Takes a yes, or a no, to each of these.
    pub(super) fn answer_addresses(&mut self, answers: Vec<(Vec<String>, bool)>) {
        self.answer(move |c| {
            // The yeses last: an address two cameras share stays allowed for the one told yes.
            for (calls, _) in answers.iter().filter(|(_, yes)| !yes) {
                c.addresses.retain(|a| !calls.contains(a));
                c.addresses_refused.extend(refused_as(calls));
            }
            for (calls, _) in answers.iter().filter(|(_, yes)| *yes) {
                for key in refused_as(calls) {
                    c.addresses_refused.remove(&key);
                }
                c.addresses.extend(calls.iter().cloned());
            }
        });
        // With no settings folder nothing was read or written that would have told the gate.
        self.open_gate();
    }
}

impl Editor {
    /// Every address the open show wants called by itself, with what this computer says of each.
    /// One used in two places is here once, under every name.
    #[must_use]
    pub fn show_addresses(&self) -> Vec<AskedAddress> {
        let mut found: Vec<(Vec<String>, Vec<String>)> = Vec::new();
        for (device, name) in cameras(&self.project) {
            // One lumap cannot read is never called, and its own words say why.
            let calls = self.here.calls_of(&device);
            if calls.is_empty() {
                continue;
            }
            // A camera with no name of its own is called by its key, which is its address.
            let name = if name == device {
                String::new()
            } else {
                plain_name(&name)
            };
            let at = found.iter().position(|(c, _)| *c == calls);
            let at = at.unwrap_or_else(|| {
                found.push((calls, Vec::new()));
                found.len() - 1
            });
            let names = &mut found[at].1;
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let mut out: Vec<AskedAddress> = found
            .into_iter()
            .map(|(calls, names)| {
                let does = match names.as_slice() {
                    [] => "Open a network camera".to_string(),
                    few @ ([_] | [_, _] | [_, _, _]) => {
                        format!("Open the camera {}", few.join(", "))
                    }
                    [one, two, rest @ ..] => {
                        format!("Open the camera {one}, {two} and {} more", rest.len())
                    }
                };
                // Whole, but for a password in it.
                let place = |a: &String| shown(&redact_url(a), MOST_SENT);
                let mut explains = format!("Calls {}", place(&calls[0]));
                let named = usize::from(camera_named_the_last(&calls));
                for wakes in &calls[1..calls.len() - named] {
                    let _ = write!(explains, ", and {} to wake it", place(wakes));
                }
                if let Some(picture) = calls.last().filter(|_| named == 1) {
                    let _ = write!(
                        explains,
                        ". Its picture is at {}, which the camera itself said when it was woken",
                        place(picture)
                    );
                }
                AskedAddress {
                    key: calls.join(" "),
                    does,
                    explains,
                    say: self.here.say_of(&calls),
                    calls,
                }
            })
            .collect();
        if let Some(address) = game_address(&self.project) {
            let calls = vec![address];
            let does = if is_local_osc(&calls[0]) {
                "Send the game's messages to a program on this computer"
            } else {
                "Send the game's messages to another computer"
            };
            out.push(AskedAddress {
                key: calls[0].clone(),
                does: does.into(),
                explains: format!(
                    "Sends where the camera sees people and hands, and what the controllers do, \
                     to {}",
                    shown(&calls[0], MOST_SENT)
                ),
                say: self.here.say_of(&calls),
                calls,
            });
        }
        out
    }

    /// What this computer says of opening the camera `device`, by the key it is opened by.
    /// `None` for a camera of this computer's, and for an address lumap cannot read.
    #[must_use]
    pub fn camera_say(&self, device: &str) -> Option<Say> {
        let calls = Some(self.here.calls_of(device)).filter(|c| !c.is_empty())?;
        Some(self.here.say_of(&calls))
    }

    /// The question, with its answer, about the camera `device` of the open show. `None` for a
    /// camera of this computer's.
    #[must_use]
    pub fn asked_camera(&self, device: &str) -> Option<AskedAddress> {
        let calls = Some(self.here.calls_of(device)).filter(|c| !c.is_empty())?;
        self.show_addresses().into_iter().find(|a| a.calls == calls)
    }

    /// The question, with its answer, about where the game's messages go. `None` when Game Mode
    /// is off or sends nowhere.
    #[must_use]
    pub fn asked_game(&self) -> Option<AskedAddress> {
        let calls = vec![game_address(&self.project)?];
        self.show_addresses().into_iter().find(|a| a.calls == calls)
    }

    /// True when the game's messages may go where the show sends them: nowhere, or to a host and
    /// port a person at this computer said yes to (including loopback ports). Asked before the
    /// address is even looked up.
    #[must_use]
    pub fn game_messages_may_go(&self) -> bool {
        game_address(&self.project).is_none_or(|a| self.here.say_of(&[a]) == Say::Yes)
    }

    /// A person at this computer typed the address of `camera` or picked it from those lumap
    /// found: that is a yes to it.
    pub fn camera_typed_here(&mut self, camera: &CameraKind) {
        let calls = addresses_of(&camera.stream_key()).unwrap_or_default();
        if !calls.is_empty() {
            self.here.answer_addresses(vec![(calls, true)]);
            self.answers_kept();
        }
    }

    /// The person's own yes to `asked`, for every show on this computer. False when it counts
    /// only until this show is closed.
    pub fn allow_address(&mut self, asked: &AskedAddress) -> bool {
        self.here
            .answer_addresses(vec![(asked.calls.clone(), true)]);
        self.answers_kept()
    }

    /// The person's own no to `asked`, or taking a yes back: what runs for it stops now. It is
    /// not asked about again. False as for [`Self::allow_address`].
    pub fn refuse_address(&mut self, asked: &AskedAddress) -> bool {
        self.here
            .answer_addresses(vec![(asked.calls.clone(), false)]);
        self.answers_kept()
    }

    /// The answers of the window to `asked`: yes to what `yes` holds, no to the rest.
    pub(super) fn answer_asked_addresses(
        &mut self,
        asked: &[AskedAddress],
        yes: &BTreeSet<String>,
    ) {
        if !asked.is_empty() {
            let answers = asked.iter();
            let answers = answers.map(|a| (a.calls.clone(), yes.contains(&a.key)));
            self.here.answer_addresses(answers.collect());
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "addresses_tests.rs"]
mod tests;
