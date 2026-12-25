//! What can be set on a camera: its focus, exposure, gain and white balance.
//!
//! A webcam hunts for focus and changes its exposure while a scan reads stripes off the wall.
//! A scan that sets both first, and puts the owner's values back afterwards, reads better. This
//! module is only the reach to the camera: list what it has, set one thing, read it back. When
//! to do that, and putting things back, is `lumap-session`'s business.
//!
//! On Windows a small helper talks to `DirectShow` (`controls_win.rs`). It never starts or stops
//! a stream and never opens a window. Elsewhere, and for network and action cameras, a camera
//! cannot be set ([`super::CameraBackend::controls`] gives `None`). Every call may take seconds,
//! so they belong on a thread of their own, never in a frame.

use super::lock;
use crate::live_input::input_inject::{HelperStarter, LineHelper};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;

/// The longest one question to the helper may take, its start included. The first one compiles
/// the helper's code, which takes a second or more.
const PATIENCE: Duration = Duration::from_secs(10);

/// One thing a camera lets a program set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlKind {
    /// Where the lens is focused, in the camera's own units.
    Focus,
    /// How long each picture is exposed, as a power of two of a second (-6 is 1/64 s).
    Exposure,
    /// How much the picture is brightened after it was taken.
    Gain,
    /// The colour of light taken for white, in kelvin on most cameras.
    WhiteBalance,
    /// The mains frequency the camera avoids flicker for: 1 is 50 Hz and 2 is 60 Hz.
    PowerLine,
}

impl ControlKind {
    /// Every kind, in the order they are listed.
    pub const ALL: [Self; 5] = [
        Self::Focus,
        Self::Exposure,
        Self::Gain,
        Self::WhiteBalance,
        Self::PowerLine,
    ];

    /// Its name in the helper's lines and in the file that keeps the owner's values.
    pub fn key(self) -> &'static str {
        match self {
            Self::Focus => "focus",
            Self::Exposure => "exposure",
            Self::Gain => "gain",
            Self::WhiteBalance => "white",
            Self::PowerLine => "mains",
        }
    }

    /// The kind [`ControlKind::key`] names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == key)
    }

    /// Its name for a person.
    pub fn word(self) -> &'static str {
        match self {
            Self::Focus => "focus",
            Self::Exposure => "exposure",
            Self::Gain => "gain",
            Self::WhiteBalance => "white balance",
            Self::PowerLine => "mains frequency",
        }
    }
}

/// One control as the camera has it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    /// What it sets.
    pub kind: ControlKind,
    /// Its least value.
    pub min: i32,
    /// Its greatest value.
    pub max: i32,
    /// How far apart its values are, at least 1.
    pub step: i32,
    /// Its value now.
    pub value: i32,
    /// The camera chooses it by itself now.
    pub auto: bool,
    /// The camera can choose it by itself.
    pub can_auto: bool,
    /// It can be set by hand.
    pub can_manual: bool,
}

impl Control {
    /// The nearest value the camera has to `value`.
    pub fn nearest(&self, value: i32) -> i32 {
        let (min, max) = (i64::from(self.min), i64::from(self.max));
        let step = i64::from(self.step.max(1));
        let steps = (i64::from(value).clamp(min, max.max(min)) - min + step / 2) / step;
        let near = min + steps * step;
        (if near > max { near - step } else { near }).max(min) as i32
    }
}

/// What can be set on one camera. Calls wait for the camera, for seconds at worst: make them on
/// a thread, never in a frame.
pub trait CameraControls: Send + Sync {
    /// Everything this camera has, as it is now. Empty when it has nothing that can be set.
    ///
    /// # Errors
    /// The camera is not there, or did not answer.
    fn list(&self) -> Result<Vec<Control>, String>;

    /// Sets `kind` to `value`, or hands it back to the camera when `auto`, and reads it back.
    ///
    /// # Errors
    /// The camera is not there, refused, or did not answer.
    fn set(&self, kind: ControlKind, value: i32, auto: bool) -> Result<Control, String>;

    /// The mains frequency in the country this computer is set to, as [`ControlKind::PowerLine`]
    /// has it (1 is 50 Hz and 2 is 60 Hz). `None` when that is not known.
    fn mains(&self) -> Option<i32> {
        None
    }
}

/// The question where this computer is.
const COUNTRY_LINE: &str = "W";
/// Countries with 60 Hz mains, by their two letters. Nearly all others have 50 Hz.
const SIXTY: [&str; 43] = [
    "AG", "AI", "AS", "AW", "BM", "BR", "BS", "BZ", "CA", "CO", "CR", "CU", "DO", "EC", "FM", "GT",
    "GU", "GY", "HN", "HT", "KN", "KR", "KY", "MH", "MP", "MS", "MX", "NI", "PA", "PE", "PH", "PR",
    "PW", "SA", "SR", "SV", "TC", "TT", "TW", "US", "VE", "VG", "VI",
];
/// Countries with both.
const BOTH: [&str; 2] = ["JP", "LR"];

/// The mains of a country, as [`CameraControls::mains`] gives it.
fn mains_of(country: &str) -> Option<i32> {
    let named = country.len() == 2 && country.bytes().all(|b| b.is_ascii_uppercase());
    if !named || BOTH.contains(&country) {
        return None;
    }
    Some(if SIXTY.contains(&country) { 2 } else { 1 })
}

/// The question that lists what the camera `device` has.
fn list_line(device: &str) -> String {
    format!("L {}", spelled(device))
}

/// The question that sets one control of the camera `device`.
fn set_line(device: &str, kind: ControlKind, value: i32, auto: bool) -> String {
    let who = if auto { "A" } else { "M" };
    format!("S {} {} {value} {who}", spelled(device), kind.key())
}

/// A camera's name as four hexadecimal digits a letter, so that no letter of it is lost on the
/// way through the helper's console.
fn spelled(device: &str) -> String {
    use std::fmt::Write as _;
    device.encode_utf16().fold(String::new(), |mut out, unit| {
        let _ = write!(out, "{unit:04x}");
        out
    })
}

/// Reads the helper's answer: `OK` and the controls, each as
/// `key,min,max,step,value,auto,can_auto,can_manual`, `GONE` or `NO` and a code.
fn parse_reply(line: &str) -> Result<Vec<Control>, String> {
    let line = line.trim();
    if line == "GONE" {
        return Err("the camera is not connected".into());
    }
    let Some(rest) = line.strip_prefix("OK") else {
        let code = line.strip_prefix("NO ").unwrap_or("no answer");
        return Err(format!("the camera refused ({code})"));
    };
    Ok(rest.split_whitespace().filter_map(parse_control).collect())
}

fn parse_control(text: &str) -> Option<Control> {
    let mut parts = text.split(',');
    let kind = ControlKind::from_key(parts.next()?)?;
    let numbers: Vec<i32> = parts.map_while(|p| p.parse().ok()).collect();
    let [min, max, step, value, auto, can_auto, can_manual] = numbers[..] else {
        return None;
    };
    (min <= max).then_some(Control {
        kind,
        min,
        max,
        step: step.max(1),
        value,
        auto: auto == 1,
        can_auto: can_auto == 1,
        can_manual: can_manual == 1,
    })
}

/// A camera set through a helper that answers one line with one line. The helper starts with
/// the first question and ends with this.
pub struct HelperControls {
    device: String,
    start: HelperStarter,
    patience: Duration,
    helper: Mutex<Option<Box<dyn LineHelper>>>,
}

impl HelperControls {
    /// The camera `device` (the name or path lumap opens it by), through the helper `start`
    /// starts.
    pub fn new(device: &str, start: HelperStarter) -> Self {
        Self {
            device: device.to_string(),
            start,
            patience: PATIENCE,
            helper: Mutex::new(None),
        }
    }

    /// Asks the helper, starting it when it does not run. One that fails or stays silent is
    /// ended, and the next question starts a fresh one.
    fn say(&self, line: &str) -> Result<String, String> {
        let mut helper = lock(&self.helper);
        let mut running = match helper.take() {
            Some(running) => running,
            None => (self.start)()?,
        };
        let reply = within(self.patience, running.as_mut(), line)?;
        *helper = Some(running);
        Ok(reply)
    }

    /// Asks it about the camera's controls.
    fn ask(&self, line: &str) -> Result<Vec<Control>, String> {
        parse_reply(&self.say(line)?)
    }
}

impl CameraControls for HelperControls {
    fn list(&self) -> Result<Vec<Control>, String> {
        self.ask(&list_line(&self.device))
    }

    fn set(&self, kind: ControlKind, value: i32, auto: bool) -> Result<Control, String> {
        self.ask(&set_line(&self.device, kind, value, auto))?
            .into_iter()
            .find(|c| c.kind == kind)
            .ok_or_else(|| "the camera did not say what it did".into())
    }

    fn mains(&self) -> Option<i32> {
        let said = self.say(COUNTRY_LINE).ok()?;
        mains_of(said.trim().strip_prefix("OK ")?)
    }
}

/// One line to the helper and its answer. A helper silent for `patience` is ended, which makes
/// the line fail.
fn within(patience: Duration, helper: &mut dyn LineHelper, line: &str) -> Result<String, String> {
    let (answered, waiting) = channel::<()>();
    let guard = helper.ender().and_then(|end| {
        std::thread::Builder::new()
            .name("lumap-camera-set-limit".into())
            .spawn(move || {
                if waiting.recv_timeout(patience) == Err(RecvTimeoutError::Timeout) {
                    end();
                }
            })
            .ok()
    });
    let reply = helper.exchange(line);
    drop(answered);
    if let Some(guard) = guard {
        let _ = guard.join();
    }
    reply
}

/// What a [`FakeControls`] holds.
#[derive(Default)]
struct FakeState {
    /// What the camera says it is set to.
    told: Vec<Control>,
    /// What its picture follows.
    real: Vec<Control>,
    sets: Vec<(ControlKind, i32, bool)>,
    deaf: bool,
    /// It says yes and stays where it was when it is to choose by itself again.
    stuck: bool,
    /// It answers nothing for now.
    silent: bool,
    refusal: Option<String>,
    mains: Option<i32>,
}

/// Controls for tests: what is set is kept, and the test draws the camera's picture from it.
#[derive(Default)]
pub struct FakeControls(Mutex<FakeState>);

impl FakeControls {
    /// A camera that has `controls`.
    pub fn new(controls: Vec<Control>) -> Self {
        Self(Mutex::new(FakeState {
            told: controls.clone(),
            real: controls,
            ..FakeState::default()
        }))
    }

    /// A webcam that chooses everything by itself: focus 0 to 250 in fives at 60, exposure -11
    /// to -2 at -4, gain 0 to 255 at 64 and white balance 2800 to 6500 at 4600.
    pub fn webcam() -> Self {
        let control = |kind, (min, max), step, value| Control {
            kind,
            min,
            max,
            step,
            value,
            auto: true,
            can_auto: true,
            can_manual: true,
        };
        Self::new(vec![
            control(ControlKind::Focus, (0, 250), 5, 60),
            control(ControlKind::Exposure, (-11, -2), 1, -4),
            Control {
                auto: false,
                can_auto: false,
                ..control(ControlKind::Gain, (0, 255), 1, 64)
            },
            control(ControlKind::WhiteBalance, (2800, 6500), 1, 4600),
        ])
    }

    /// The control the camera's picture follows.
    pub fn real(&self, kind: ControlKind) -> Option<Control> {
        lock(&self.0).real.iter().copied().find(|c| c.kind == kind)
    }

    /// Everything set so far, in order.
    pub fn sets(&self) -> Vec<(ControlKind, i32, bool)> {
        lock(&self.0).sets.clone()
    }

    /// From now on the camera says it did what it was told, and its picture does not follow.
    pub fn go_deaf(&self) {
        lock(&self.0).deaf = true;
    }

    /// From now on the camera says yes when it is handed a control back, and keeps it held.
    pub fn stay_held(&self) {
        lock(&self.0).stuck = true;
    }

    /// While `silent`, a question waits for its answer.
    pub fn keep_silent(&self, silent: bool) {
        lock(&self.0).silent = silent;
    }

    /// The mains where this camera is (see [`CameraControls::mains`]).
    pub fn plug_into(&self, mains: i32) {
        lock(&self.0).mains = Some(mains);
    }

    /// The camera's state, once it answers.
    fn answering(&self) -> std::sync::MutexGuard<'_, FakeState> {
        loop {
            let state = lock(&self.0);
            if !state.silent {
                return state;
            }
            drop(state);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// From now on every question fails with `why` (an unplugged camera); `None` ends that.
    pub fn refuse(&self, why: Option<&str>) {
        lock(&self.0).refusal = why.map(str::to_string);
    }

    /// Somebody else sets a control, in the camera's own app.
    pub fn set_elsewhere(&self, kind: ControlKind, value: i32, auto: bool) {
        let mut state = lock(&self.0);
        let FakeState { told, real, .. } = &mut *state;
        for c in told.iter_mut().chain(real).filter(|c| c.kind == kind) {
            (c.value, c.auto) = (value, auto);
        }
    }
}

impl CameraControls for FakeControls {
    fn list(&self) -> Result<Vec<Control>, String> {
        let state = self.answering();
        match &state.refusal {
            Some(why) => Err(why.clone()),
            None => Ok(state.told.clone()),
        }
    }

    fn set(&self, kind: ControlKind, value: i32, auto: bool) -> Result<Control, String> {
        let mut state = self.answering();
        if let Some(why) = &state.refusal {
            return Err(why.clone());
        }
        state.sets.push((kind, value, auto));
        let FakeState {
            told,
            real,
            deaf,
            stuck,
            ..
        } = &mut *state;
        let Some(c) = told.iter_mut().find(|c| c.kind == kind) else {
            return Err("the camera has no such control".into());
        };
        if *stuck && auto {
            return Ok(*c);
        }
        (c.value, c.auto) = (c.nearest(value), auto);
        let now = *c;
        if !*deaf {
            for c in real.iter_mut().filter(|c| c.kind == kind) {
                *c = now;
            }
        }
        Ok(now)
    }

    fn mains(&self) -> Option<i32> {
        lock(&self.0).mains
    }
}

#[cfg(test)]
#[path = "controls_tests.rs"]
mod tests;
