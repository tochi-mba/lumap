//! An action camera's exposure compensation, set over the control channel its picture needs.
//!
//! The setting's number and values are the ones in the measured camera's own menu. Changing a
//! setting has not been tried on a real camera yet (Sightline's acceptance row C9), nor is it
//! known whether this one, which the menu lists for filming, alters the live picture. So the
//! camera's word is taken for nothing: after it acks a change the setting is read back, and what
//! it reads is what is told.
//!
//! The camera answers one client, and the thread that reads its picture has that channel, so
//! whoever wants an exposure leaves it here ([`want_exposure`]) and the thread asks for it. One
//! that nobody has set is never sent.

use super::actioncam::{camera_of, gp_refusal, GpAnswer, GpReply};
use super::actioncam_wire::Control;
use super::lock;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// `MenuGetParameter`: a setting's value, asked by its 32-bit number.
pub const GP_MENU_GET: u16 = 0x0400;
/// `MenuSetParameter`: a setting's 32-bit number, the size of its value, and the value.
pub const GP_MENU_SET: u16 = 0x0401;
/// The number of the exposure setting in the camera's menu.
const EXPOSURE: u32 = 1;
/// The value of no compensation; each third of a stop brighter is one less.
const NONE: i8 = lumap_core::project::EXPOSURE_LIMIT;
/// How long the camera is given to answer.
const PATIENCE: Duration = Duration::from_secs(4);

/// What has become of the exposure asked of a camera.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum ExposureState {
    /// None was asked for, or the camera gives no picture to ask down.
    #[default]
    Idle,
    /// The camera has been asked.
    Asking,
    /// The camera reads back this many thirds of a stop.
    Reads(i8),
    /// The camera would not (why).
    Refused(String),
}

/// What is wanted of one camera, and what came of it.
#[derive(Default)]
struct Wish {
    thirds: Option<i8>,
    state: ExposureState,
}

type Wishes = Mutex<HashMap<String, Arc<Mutex<Wish>>>>;

fn wish(camera: &str) -> Arc<Mutex<Wish>> {
    static WISHES: OnceLock<Wishes> = OnceLock::new();
    let wishes = WISHES.get_or_init(Wishes::default);
    Arc::clone(lock(wishes).entry(camera.to_string()).or_default())
}

/// Says what exposure the camera `device` names (its `actioncam://` key) is to film with, in
/// thirds of a stop; `None` leaves the camera as it is. Never waits, so it can be said every
/// frame; the camera is asked while its picture runs, and again each time that starts.
pub fn want_exposure(device: &str, thirds: Option<i8>) {
    let Some(camera) = camera_of(device) else {
        return;
    };
    let wish = wish(&camera);
    let mut wish = lock(&wish);
    if wish.thirds != thirds {
        wish.thirds = thirds;
        wish.state = ExposureState::Idle;
    }
}

/// What has become of the exposure wanted of `device`.
#[must_use]
pub fn exposure_state(device: &str) -> ExposureState {
    camera_of(device)
        .map(|camera| lock(&wish(&camera)).state.clone())
        .unwrap_or_default()
}

/// The request that sets `thirds`.
fn set_request(thirds: i8) -> Vec<u8> {
    let mut payload = EXPOSURE.to_le_bytes().to_vec();
    payload.extend_from_slice(&[1, (NONE - thirds.clamp(-NONE, NONE)) as u8]);
    payload
}

/// What the camera was asked last.
#[derive(Clone, Copy)]
struct Asked {
    command: u16,
    thirds: i8,
    at: Instant,
}

/// The picture thread's side: asks the camera for what is wanted, one request at a time.
pub(super) struct Exposure {
    wish: Arc<Mutex<Wish>>,
    /// What the camera was last asked to use.
    sent: Option<i8>,
    asked: Option<Asked>,
}

impl Exposure {
    pub(super) fn new(camera: &str) -> Self {
        Self {
            wish: wish(camera),
            sent: None,
            asked: None,
        }
    }

    /// True while an answer is awaited.
    pub(super) fn waiting(&self) -> bool {
        self.asked.is_some()
    }

    /// Asks for a new exposure when one is wanted, and gives up on an answer that never came.
    pub(super) fn tick(&mut self, control: &mut Control, now: Instant) {
        if let Some(asked) = self.asked {
            if now.saturating_duration_since(asked.at) >= PATIENCE {
                self.end(asked, ExposureState::Refused("it gave no answer".into()));
            }
            return;
        }
        let wanted = lock(&self.wish).thirds;
        let Some(thirds) = wanted.filter(|_| wanted != self.sent) else {
            return;
        };
        self.sent = wanted;
        self.ask(control, GP_MENU_SET, &set_request(thirds), thirds, now);
    }

    /// Takes the camera's answers: an ack of the change is followed by reading it back.
    pub(super) fn heard(&mut self, replies: &[GpReply], control: &mut Control, now: Instant) {
        for reply in replies {
            let Some(asked) = self.asked.filter(|a| a.command == reply.command) else {
                continue;
            };
            match &reply.answer {
                GpAnswer::Nak(reason) => {
                    self.end(asked, ExposureState::Refused(gp_refusal(*reason)));
                }
                GpAnswer::Ack(_) if asked.command == GP_MENU_SET => {
                    let number = EXPOSURE.to_le_bytes();
                    self.ask(control, GP_MENU_GET, &number, asked.thirds, now);
                }
                GpAnswer::Ack(value) => {
                    let state = match value.first() {
                        Some(&v) if v <= 2 * NONE as u8 => ExposureState::Reads(NONE - v as i8),
                        _ => ExposureState::Refused("it did not say what it uses now".into()),
                    };
                    self.end(asked, state);
                }
            }
        }
    }

    fn ask(
        &mut self,
        control: &mut Control,
        command: u16,
        payload: &[u8],
        thirds: i8,
        now: Instant,
    ) {
        let asked = Asked {
            command,
            thirds,
            at: now,
        };
        if control.tell(command, payload) {
            self.asked = Some(asked);
            self.tell_state(thirds, ExposureState::Asking);
        } else {
            self.end(
                asked,
                ExposureState::Refused("its control channel is closed".into()),
            );
        }
    }

    fn end(&mut self, asked: Asked, state: ExposureState) {
        self.asked = None;
        log::info!(
            "action camera: asked for an exposure of {} thirds of a stop: {state:?}",
            asked.thirds
        );
        self.tell_state(asked.thirds, state);
    }

    /// Keeps `state`, unless something else is wanted by now.
    fn tell_state(&self, thirds: i8, state: ExposureState) {
        let mut wish = lock(&self.wish);
        if wish.thirds == Some(thirds) {
            wish.state = state;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stop_is_three_thirds_and_the_brightest_is_the_first_value() {
        // Sightline's reading of the camera's menu: +2.0 is 0, +0.0 is 6, -2.0 is 12.
        for (thirds, value) in [(6, 0), (3, 3), (0, 6), (-1, 7), (-6, 12), (90, 0)] {
            assert_eq!(set_request(thirds), [1, 0, 0, 0, 1, value], "{thirds}");
        }
    }
}
