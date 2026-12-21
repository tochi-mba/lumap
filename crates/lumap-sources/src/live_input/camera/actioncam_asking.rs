//! Who is asking an action camera anything at this moment: lumap opening its picture, or a probe
//! of its address. The camera answers one client and gives its picture once each time it is
//! switched on, so the two never overlap: a probe does not start while lumap opens the camera,
//! and lumap does not start asking while a probe that began first is still running.
//!
//! Both lists are changed under the one lock of [`asking`], which is what makes that hold: a
//! probe looks for an opener and puts itself down in the same breath, and an opener puts itself
//! down before it looks for probes.

use super::super::lock;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Who is asking which camera, by camera key, once for each asker.
#[derive(Default)]
struct Askers {
    /// lumap opening the camera's picture.
    opening: Vec<String>,
    /// Probes of the camera's address.
    probing: Vec<String>,
}

fn asking() -> &'static Mutex<Askers> {
    static ASKING: OnceLock<Mutex<Askers>> = OnceLock::new();
    ASKING.get_or_init(Mutex::default)
}

/// The camera's address and ports without the adapter: a probe is given an address and maybe
/// the adapter's address, while lumap names the adapter, so the two are matched on what both
/// know. Two cameras at the same address on two adapters then wait on each other's probes,
/// which costs a few seconds and never a picture.
fn place(key: &str) -> &str {
    key.split_once('@').map_or(key, |(place, _)| place)
}

fn remove(list: &mut Vec<String>, key: &str) {
    if let Some(at) = list.iter().position(|k| k == key) {
        list.swap_remove(at);
    }
}

/// One opener of a camera's picture, down as opening for as long as it is held.
pub(super) struct Opening(String);

impl Opening {
    pub(super) fn new(key: String) -> Self {
        lock(asking()).opening.push(key.clone());
        Self(key)
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        remove(&mut lock(asking()).opening, &self.0);
    }
}

/// True while lumap opens the camera with this exact key.
pub(super) fn is_opening(key: &str) -> bool {
    lock(asking()).opening.iter().any(|k| k == key)
}

/// Waits up to `most` for every probe of the camera `key` names to end, and says whether they
/// all did. Called by an opener that is already down as opening, so no new probe starts
/// meanwhile.
pub(super) fn probes_ended(key: &str, most: Duration) -> bool {
    let until = Instant::now() + most;
    loop {
        if !lock(asking())
            .probing
            .iter()
            .any(|k| place(k) == place(key))
        {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// One probe of a camera's address, down as probing for as long as it is held.
pub struct Probing(String);

impl Drop for Probing {
    fn drop(&mut self) {
        remove(&mut lock(asking()).probing, &self.0);
    }
}

/// Puts a probe of the camera `key` names down as probing, or `None` while lumap is opening
/// that camera, at any adapter: the probe must then not connect to it at all.
pub(super) fn start_probe(key: String) -> Option<Probing> {
    let mut all = lock(asking());
    if all.opening.iter().any(|k| place(k) == place(&key)) {
        return None;
    }
    all.probing.push(key.clone());
    Some(Probing(key))
}
