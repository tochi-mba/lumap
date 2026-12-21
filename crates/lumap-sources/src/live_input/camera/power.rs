//! The one gate every camera open passes: a camera turned off in lumap sends nothing to
//! anybody, whatever was under way when it was turned off.
//!
//! Turning the cameras of a scope off counts a turn for that scope. Every open notes the turn
//! it began under ([`begin`]) and, when the camera has answered, hands its stream on only
//! through [`admit`], which looks at the turn under the same lock that records the stream as
//! handed out. An open that finishes after a turn-off, however long it took, finds the turn
//! moved on: its stream is stopped at once and never given to anyone. Turning the cameras on
//! again starts afresh: only an open begun after that may hand its stream on.

use super::{lock, CameraStream};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// What a camera that is turned off says to whoever asks for it.
pub const TURNED_OFF: &str = "cameras are turned off in lumap";

/// The turn an open began under: proof it was begun while its cameras were on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct Turn {
    scope: u64,
    count: u64,
}

#[derive(Default)]
struct Gate {
    /// The scopes whose cameras are turned off now.
    off: HashSet<u64>,
    /// How many times each scope's cameras have been turned off.
    turns: HashMap<u64, u64>,
    /// Every stream handed out through [`admit`], so a turn-off reaches each one, even one
    /// whose opener still holds its camera's lock.
    handed: Vec<(u64, Weak<dyn CameraStream>)>,
}

impl Gate {
    fn on_now(&self, turn: Turn) -> bool {
        !self.off.contains(&turn.scope)
            && self.turns.get(&turn.scope).copied().unwrap_or(0) == turn.count
    }
}

fn gate() -> &'static Mutex<Gate> {
    static GATE: OnceLock<Mutex<Gate>> = OnceLock::new();
    GATE.get_or_init(Mutex::default)
}

/// True while the cameras of `scope` are turned off.
#[must_use]
pub fn is_off(scope: u64) -> bool {
    lock(gate()).off.contains(&scope)
}

/// The turn an open of a camera of `scope` begins under, or `None` while they are turned off.
pub fn begin(scope: u64) -> Option<Turn> {
    let gate = lock(gate());
    if gate.off.contains(&scope) {
        return None;
    }
    let count = gate.turns.get(&scope).copied().unwrap_or(0);
    Some(Turn { scope, count })
}

/// True when the cameras have stayed on since `turn` began.
#[must_use]
pub fn still_on(turn: Turn) -> bool {
    lock(gate()).on_now(turn)
}

/// Hands `stream`, opened under `turn`, on: `record` runs with it (registering it for others to
/// share) under the gate's lock, so no turn-off can land between the look and the record. When
/// the cameras were turned off since `turn` began, the stream is stopped at once, `record`
/// never runs and `None` comes back: the caller refuses with [`TURNED_OFF`].
pub fn admit(
    turn: Turn,
    stream: Arc<dyn CameraStream>,
    record: impl FnOnce(&Arc<dyn CameraStream>),
) -> Option<Arc<dyn CameraStream>> {
    {
        let mut gate = lock(gate());
        if gate.on_now(turn) {
            gate.handed.retain(|(_, s)| s.strong_count() > 0);
            gate.handed.push((turn.scope, Arc::downgrade(&stream)));
            record(&stream);
            return Some(stream);
        }
    }
    // Stopped, not only dropped: a stream others could reach some other way ends for them too,
    // and a camera process or connection behind it is ended now.
    stream.stop(TURNED_OFF);
    None
}

/// Turns the cameras of `scope` off (counting a turn) or back on. Returns the streams that were
/// handed out and still live, for the caller to stop; never waits for an open under way.
/// Turning off cameras that are off already does nothing and returns none: it is asked every
/// frame while they stay off.
pub fn set(scope: u64, off: bool) -> Vec<Arc<dyn CameraStream>> {
    let mut gate = lock(gate());
    if !off {
        gate.off.remove(&scope);
        return Vec::new();
    }
    if !gate.off.insert(scope) {
        return Vec::new();
    }
    *gate.turns.entry(scope).or_default() += 1;
    gate.handed.retain(|(_, s)| s.strong_count() > 0);
    gate.handed
        .iter()
        .filter(|(of, _)| *of == scope)
        .filter_map(|(_, s)| s.upgrade())
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::live_input::camera::{shared, CameraBackend, CaptureSettings, FakeCamera};

    const NAME: &str = "Power camera (gate test)";

    #[test]
    fn turning_off_cameras_that_are_off_already_does_nothing() {
        let camera = FakeCamera::solid(NAME, 4, 2, [200, 10, 10, 255]);
        let scope = camera.scope();
        let turn = begin(scope).unwrap();
        let stream = camera.open(NAME, &CaptureSettings::default()).unwrap();
        let stream = admit(turn, stream, |_| {}).unwrap();

        assert_eq!(
            set(scope, true).len(),
            1,
            "the first turn-off reaches the stream"
        );
        assert!(set(scope, true).is_empty(), "the next ones return nothing");
        assert!(set(scope, true).is_empty());
        set(scope, false);
        let after = begin(scope).unwrap();
        assert_eq!(
            after.count,
            turn.count + 1,
            "however often it was asked, one turn"
        );
        assert!(still_on(after));
        drop(stream);
    }

    #[test]
    fn a_stream_turned_off_gives_no_picture_to_whoever_still_holds_it() {
        let camera = FakeCamera::solid(NAME, 4, 2, [200, 10, 10, 255]);
        let held = shared(&camera, NAME, &CaptureSettings::default()).unwrap();
        assert!(held.latest().is_some());

        crate::live_input::camera::turn_off(camera.scope(), true);
        assert!(held.latest().is_none(), "no picture, not even the last one");
        assert!(held.raw().is_none(), "nor as the camera sent it");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(held.latest().is_none(), "nor one that came after");
        assert_eq!(camera.closes(), 1);
        crate::live_input::camera::turn_off(camera.scope(), false);
    }
}
