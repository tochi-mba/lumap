//! The addresses lumap may call for a camera: none but those a person at this computer said yes
//! to.
//!
//! A show file can come from anyone, and a camera in it is an address: `rtsp://...`,
//! `http://...`, an action camera's, and the address that wakes it. Opening one is a call from
//! this computer to a place the show's maker chose. So every open passes this gate, in
//! [`super::shared`]: the open show, a scan, camera content and the command line all go that way.
//!
//! The gate knows nothing of shows or files. Whoever keeps the answers says which addresses are
//! allowed for a scope ([`allow_only`]). The computer's real cameras (scope 0) start with none
//! allowed, so a way in that forgot to say calls nothing. A stand-in's own scope has no rule
//! until it is given one.
//!
//! An address is compared whole: another port, path or query is another address, asked about by
//! itself. A stream whose address is no longer allowed is stopped at once.
//!
//! Some cameras say where their picture is only once they are woken. That address is one more of
//! theirs from then on ([`addresses_with_announced`]), asked about like the rest and never
//! opened on the strength of the camera's word.

use super::netcam::parse_target;
use super::netcam_wakeup::{default_wakeup_url, parse_camera_url, parse_http_url};
use super::{actioncam, is_actioncam_key, is_netcam_key, lock, netcam, CameraStream};
use lumap_core::project::WifiCamProtocol;
use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// What a camera says whose address nobody at this computer has said yes to.
pub const WAITING_FOR_YOU: &str = "lumap waits for your yes before it calls this camera's address";

#[derive(Default)]
struct Rules {
    /// What each scope may call. A scope that is not here is as [`Rules::may`] says.
    allowed: HashMap<u64, BTreeSet<String>>,
    /// The cameras a person said no to in each scope: every address of one, with a space between.
    refused: HashMap<u64, BTreeSet<String>>,
    /// Every stream handed out, with the addresses it was opened for, so a yes taken back
    /// reaches each one.
    handed: Vec<(u64, Vec<String>, Weak<dyn CameraStream>)>,
    /// Where a camera said its picture is when it was woken last, when that is none of the
    /// addresses it is named by. By scope and by the key it is opened by.
    announced: HashMap<(u64, String), String>,
}

impl Rules {
    fn may(&self, scope: u64, calls: &[String]) -> bool {
        match self.allowed.get(&scope) {
            Some(allowed) => calls.iter().all(|a| allowed.contains(a)),
            None => scope != 0 || calls.is_empty(),
        }
    }

    /// `calls`, what the camera `device` is named by, and where it said its picture is.
    fn with_announced(&self, scope: u64, device: &str, mut calls: Vec<String>) -> Vec<String> {
        calls.extend(self.announced.get(&(scope, device.to_string())).cloned());
        calls
    }
}

fn rules() -> &'static Mutex<Rules> {
    static RULES: OnceLock<Mutex<Rules>> = OnceLock::new();
    RULES.get_or_init(Mutex::default)
}

/// `url` as it is compared and shown: scheme, host, port, path and query, always all of them.
/// What cannot be seen, or turns the text round, is written out.
fn plain(url: &str) -> Result<String, String> {
    let url = parse_camera_url(url)?;
    let host = url.host.to_lowercase();
    let host = if host.contains(':') {
        format!("[{host}]")
    } else {
        host
    };
    let whole = format!("{}://{host}:{}{}", url.scheme, url.port, url.path_and_query);
    let mut out = String::with_capacity(whole.len());
    for c in whole.chars() {
        if c.is_ascii_graphic() {
            out.push(c);
        } else {
            out.extend(c.escape_unicode());
        }
    }
    Ok(out)
}

/// Every address lumap calls to open the camera `device`: its own first, then the one that wakes
/// it. Empty for a camera of this computer's. Made from the very parsers the opening uses.
///
/// # Errors
/// Why `device` is no address lumap can read. Opening it would fail the same way.
pub fn addresses_of(device: &str) -> Result<Vec<String>, String> {
    if is_netcam_key(device) {
        let target = parse_target(device)?;
        if target.protocol == WifiCamProtocol::Generalplus {
            return Ok(vec![actioncam::called_at(&netcam::generalplus_key(
                &target, None,
            ))?]);
        }
        let mut calls = vec![plain(&target.url)?];
        let wakes = match target.wakeup_url.as_deref().map(str::trim) {
            Some(url) if !url.is_empty() => {
                parse_http_url(url)?;
                Some(url.to_string())
            }
            _ => default_wakeup_url(&target.url, target.protocol),
        };
        if let Some(url) = wakes {
            let url = plain(&url)?;
            if !calls.contains(&url) {
                calls.push(url);
            }
        }
        return Ok(calls);
    }
    if is_actioncam_key(device) {
        return Ok(vec![actioncam::called_at(device)?]);
    }
    Ok(Vec::new())
}

/// [`addresses_of`], and last the address the camera itself gave for its picture when a backend
/// of `scope` woke it, if that is another one: always an `rtsp` address, which none that wakes a
/// camera is.
///
/// # Errors
/// As [`addresses_of`].
pub fn addresses_with_announced(scope: u64, device: &str) -> Result<Vec<String>, String> {
    let calls = addresses_of(device)?;
    Ok(lock(rules()).with_announced(scope, device, calls))
}

/// The camera `device`, just woken, says its picture is at `url` (`None`: it named no place).
/// True when that may be called now. When it may not it is asked about, as one more address of
/// this camera, and nothing of the camera is called until then.
pub(super) fn announced(scope: u64, device: &str, url: Option<&str>) -> bool {
    let calls = addresses_of(device).unwrap_or_default();
    let place = url.map(plain).transpose();
    let mut rules = lock(rules());
    let key = (scope, device.to_string());
    match place {
        Ok(Some(place)) if !calls.contains(&place) => {
            let may = rules.may(scope, std::slice::from_ref(&place));
            rules.announced.insert(key, place);
            may
        }
        Ok(_) => {
            rules.announced.remove(&key);
            true
        }
        Err(_) => false,
    }
}

/// Why the camera `device` may not be opened by a backend of `scope` now, or `None` when it may.
#[must_use]
pub fn refusal(scope: u64, device: &str) -> Option<String> {
    let calls = match addresses_with_announced(scope, device) {
        Ok(calls) => calls,
        Err(why) => return Some(why),
    };
    (!lock(rules()).may(scope, &calls)).then(|| WAITING_FOR_YOU.to_string())
}

/// True when a person allowed an address at `place` (scheme, host and port, as
/// [`super::place_of`] writes it) for `scope`.
pub(super) fn has_a_yes_at(scope: u64, place: &str) -> bool {
    match lock(rules()).allowed.get(&scope) {
        Some(allowed) => allowed
            .iter()
            .any(|a| super::place_of(a).as_deref() == Some(place)),
        None => scope != 0,
    }
}

/// Says which cameras a person said no to for `scope`, each by every address it is called at with
/// a space between. They are as closed as one nobody answered about, and nothing asks for them.
pub fn refused(scope: u64, cameras: &BTreeSet<String>) {
    let mut rules = lock(rules());
    if rules.refused.get(&scope) != Some(cameras) {
        rules.refused.insert(scope, cameras.clone());
    }
}

/// True when a person said no to the camera `device`.
pub(super) fn told_no(scope: u64, device: &str) -> bool {
    let calls = addresses_with_announced(scope, device).unwrap_or_default();
    let rules = lock(rules());
    let refused = rules.refused.get(&scope);
    refused.is_some_and(|r| r.contains(&calls.join(" ")))
}

/// Says that `stream` was opened for `device`, so that a yes taken back stops it. When it was
/// taken back while the camera was being opened, the stream is stopped here and `false` comes
/// back.
pub(super) fn hand_out(scope: u64, device: &str, stream: &Arc<dyn CameraStream>) -> bool {
    let calls = addresses_with_announced(scope, device).unwrap_or_default();
    if calls.is_empty() {
        return true;
    }
    {
        let mut rules = lock(rules());
        if rules.may(scope, &calls) {
            rules.handed.retain(|(_, _, s)| s.strong_count() > 0);
            rules.handed.push((scope, calls, Arc::downgrade(stream)));
            return true;
        }
    }
    stream.stop(WAITING_FOR_YOU);
    false
}

/// Makes `addresses` all that the backends of `scope` may call for a camera, and stops the
/// streams that run for any other: an action camera's too, which otherwise goes on with nobody
/// watching. Costs nothing when it says what it said before.
pub fn allow_only(scope: u64, addresses: &BTreeSet<String>) {
    let (stop, gone): (Vec<Arc<dyn CameraStream>>, Vec<String>) = {
        let mut rules = lock(rules());
        if rules.allowed.get(&scope) == Some(addresses) {
            return;
        }
        let before = rules.allowed.insert(scope, addresses.clone());
        let gone = before.unwrap_or_default();
        let gone = gone.difference(addresses).cloned().collect();
        rules.handed.retain(|(_, _, s)| s.strong_count() > 0);
        let stop = rules
            .handed
            .iter()
            .filter(|(of, calls, _)| *of == scope && !rules.may(scope, calls))
            .filter_map(|(_, _, s)| s.upgrade())
            .collect();
        (stop, gone)
    };
    for stream in stop {
        stream.stop(WAITING_FOR_YOU);
    }
    actioncam::end_at(&gone);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "allowed_tests.rs"]
mod tests;
