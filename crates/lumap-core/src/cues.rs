//! Cues: stored looks, and the runner that crossfades between them.
//!
//! A cue is a snapshot of live parameters (opacities, visibility, levels, blackout,
//! transport). GO fades from the current values to the cue's values over the cue's fade time:
//! numbers interpolate, booleans switch half way. A cue with a follow time sends the next cue
//! by itself that many seconds after its own GO, so a list of them plays as a show with nobody
//! at the keyboard. The runner is pure: it is fed the clock and yields patches, so it is tested
//! without a window.

use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::Project;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Optional pre-show countdown overlay shown on projector outputs before the first GO fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShowCountdown {
    /// Whether GO arms a countdown when no cue has fired yet.
    pub enabled: bool,
    /// Duration of the pre-show countdown in seconds (`1..=120`).
    pub seconds: f64,
    /// Banner message displayed above the countdown timer on projector outputs.
    pub message: String,
}

impl Default for ShowCountdown {
    fn default() -> Self {
        Self {
            enabled: false,
            seconds: 5.0,
            message: "Show starting".into(),
        }
    }
}

impl ShowCountdown {
    /// True when unchanged from defaults (omitted from saved TOML files).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a cue is in the show, for GO and Back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CueRole {
    /// A part of the show: GO and Back stop at it.
    Part,
    /// A flash of light inside a part, or its fall: it goes by itself, never by GO or Back.
    Hit,
}

/// How far into a part, in seconds, Back still goes to the part before instead of to its start.
pub const BACK_TO_START: f64 = 2.0;

/// A stored look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
    /// Unique id.
    pub id: String,
    /// Human name shown in the list.
    #[serde(default)]
    pub name: String,
    /// Crossfade duration in seconds.
    #[serde(default)]
    pub fade_seconds: f64,
    /// Seconds after this cue's GO at which the next cue goes by itself (on the last cue: the
    /// first, so the list loops). `None` waits for GO.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_seconds: Option<f64>,
    /// The list stops for GO once this part of the show has had its time, with its music held
    /// at that moment. The cue keeps its follow time, so the cues after it keep theirs: GO runs
    /// the show on from there as if it had never stopped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wait_for_go: bool,
    /// What it is in the show. `None`: a part, unless it is one of the hits a show made before
    /// cues had roles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<CueRole>,
    /// Parameter values, keyed by address.
    #[serde(default)]
    pub values: BTreeMap<String, ParamValue>,
}

impl Cue {
    /// True for a hit of a made show and the fall after it: GO and Back pass it by, and the
    /// running order folds it away. Shows made before cues had roles name theirs.
    #[must_use]
    pub fn is_hit(&self) -> bool {
        match self.role {
            Some(role) => role == CueRole::Hit,
            None => {
                crate::autoshow::is_made(&self.id) && matches!(self.name.as_str(), "Hit" | "Fall")
            }
        }
    }
}

/// Addresses a cue captures, for one project.
pub fn live_addresses(project: &Project) -> Vec<String> {
    let mut out = Vec::new();
    for s in &project.surfaces {
        out.push(format!("/surface/{}/opacity", s.id));
        out.push(format!("/surface/{}/visible", s.id));
    }
    for o in &project.outputs {
        for p in ["enabled", "brightness", "contrast", "gamma"] {
            out.push(format!("/output/{}/{p}", o.id));
        }
    }
    for s in &project.sources {
        if s.kind.playback().is_some() {
            for p in ["play", "loop", "speed"] {
                out.push(format!("/source/{}/{p}", s.id));
            }
        }
        if crate::lamps::light_in_cues(project, &s.id).is_some() {
            for p in crate::lamps::LIGHT_CUE_PARAMS {
                out.push(format!("/source/{}/{p}", s.id));
            }
        }
    }
    for p in ["r", "g", "b", "brightness"] {
        out.push(format!("/lightbar/{p}"));
    }
    for (number, _) in project.game.active_lamps() {
        for p in ["follow", "rgb", "brightness"] {
            out.push(format!("/game/lamp/{number}/{p}"));
        }
    }
    out
}

/// Snapshot of every live parameter built directly without parsing temporary addresses.
pub fn capture(project: &Project) -> BTreeMap<String, ParamValue> {
    use ParamValue::{Bool, Number, Text};
    let mut out = BTreeMap::new();
    for s in &project.surfaces {
        out.insert(format!("/surface/{}/opacity", s.id), Number(s.opacity));
        out.insert(format!("/surface/{}/visible", s.id), Bool(s.visible));
    }
    for o in &project.outputs {
        out.insert(format!("/output/{}/enabled", o.id), Bool(o.enabled));
        out.insert(
            format!("/output/{}/brightness", o.id),
            Number(o.color.brightness),
        );
        out.insert(
            format!("/output/{}/contrast", o.id),
            Number(o.color.contrast),
        );
        out.insert(format!("/output/{}/gamma", o.id), Number(o.color.gamma));
    }
    for s in &project.sources {
        if let Some(pb) = s.kind.playback() {
            out.insert(format!("/source/{}/play", s.id), Bool(!pb.paused));
            out.insert(format!("/source/{}/loop", s.id), Bool(pb.looping));
            out.insert(format!("/source/{}/speed", s.id), Number(pb.speed));
        }
        if let Some(light) = crate::lamps::light_in_cues(project, &s.id) {
            for p in crate::lamps::LIGHT_CUE_PARAMS {
                if let Some(value) = light.param(&[p]) {
                    out.insert(format!("/source/{}/{p}", s.id), value);
                }
            }
        }
    }
    let lb = &project.game.lightbar;
    out.insert("/lightbar/r".into(), Number(f64::from(lb.rgb[0]) / 255.0));
    out.insert("/lightbar/g".into(), Number(f64::from(lb.rgb[1]) / 255.0));
    out.insert("/lightbar/b".into(), Number(f64::from(lb.rgb[2]) / 255.0));
    out.insert(
        "/lightbar/brightness".into(),
        Number(f64::from(lb.brightness) / 100.0),
    );
    for (number, lamp) in project.game.active_lamps() {
        out.insert(
            format!("/game/lamp/{number}/follow"),
            Bool(lamp.rgb.is_none()),
        );
        out.insert(
            format!("/game/lamp/{number}/rgb"),
            Text(lamp.rgb.map_or_else(
                || "room".into(),
                |[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"),
            )),
        );
        out.insert(
            format!("/game/lamp/{number}/brightness"),
            Number(f64::from(lamp.brightness) / 100.0),
        );
    }
    out
}

/// The addresses `cue` stores that name a widget's file, folder or place
/// ([`crate::project::owner_only_address`]). A show saved before they stopped being live values
/// may hold some; the cue still opens and runs, and leaves them as they are.
pub fn owner_only_values(cue: &Cue) -> Vec<&str> {
    cue.values
        .keys()
        .map(String::as_str)
        .filter(|k| crate::project::owner_only_address(k))
        .collect()
}

/// Parses an ASCII `#rrggbb` hex colour string into RGB bytes.
fn parse_hex_rgb(s: &str) -> Option<[u8; 3]> {
    let hex = s.strip_prefix('#')?;
    if hex.len() != 6 || !hex.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

/// Interpolates between two values at `t ∈ [0,1]`.
///
/// Numbers interpolate linearly, booleans switch at the midpoint, and `#rrggbb` hex colour
/// strings interpolate smoothly in RGB. `"room"` or non-hex strings fall back cleanly to `to`.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn blend_value(from: &ParamValue, to: &ParamValue, t: f64) -> ParamValue {
    let t = t.clamp(0.0, 1.0);
    match (from, to) {
        (ParamValue::Number(a), ParamValue::Number(b)) => ParamValue::Number(a + (b - a) * t),
        (ParamValue::Bool(a), ParamValue::Bool(b)) => {
            ParamValue::Bool(if t >= 0.5 { *b } else { *a })
        }
        (ParamValue::Text(a), ParamValue::Text(b)) => {
            if let (Some(c0), Some(c1)) = (parse_hex_rgb(a), parse_hex_rgb(b)) {
                let lerp = |x: u8, y: u8| {
                    let x = f64::from(x);
                    let y = f64::from(y);
                    (x + (y - x) * t).round().clamp(0.0, 255.0) as u8
                };
                let [r, g, b] = [lerp(c0[0], c1[0]), lerp(c0[1], c1[1]), lerp(c0[2], c1[2])];
                ParamValue::Text(format!("#{r:02x}{g:02x}{b:02x}"))
            } else {
                to.clone()
            }
        }
        (_, other) => other.clone(),
    }
}

/// A fade in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Fade {
    /// Values when the fade started.
    pub from: BTreeMap<String, ParamValue>,
    /// Target values.
    pub to: BTreeMap<String, ParamValue>,
    /// Clock time the fade started.
    pub start: f64,
    /// Seconds.
    pub duration: f64,
}

impl Fade {
    /// Progress at `now`, `0..=1`.
    pub fn progress(&self, now: f64) -> f64 {
        if self.duration <= 0.0 {
            1.0
        } else {
            ((now - self.start) / self.duration).clamp(0.0, 1.0)
        }
    }
}

/// How long a list of cues runs by itself from its first cue: every follow time up to the first
/// cue that waits for GO, and that cue's fade. `None` when the first cue waits for GO, and when
/// the list loops (every cue follows on).
pub fn run_seconds(cues: &[Cue]) -> Option<f64> {
    follow_wait(cues.first()?)?;
    let mut total = 0.0;
    for cue in cues {
        match follow_wait(cue) {
            Some(wait) => total += wait,
            None => return Some(total + cue.fade_seconds.max(0.0)),
        }
    }
    None
}

/// When each cue goes, in seconds from the first cue's GO, for as far as the list runs by
/// itself: one time per cue up to and including the first that waits for GO. Empty when the
/// first cue waits for GO. This is the show's timeline, the one a soundtrack plays along.
pub fn start_times(cues: &[Cue]) -> Vec<f64> {
    let mut out = Vec::new();
    let mut t = 0.0;
    if cues.first().and_then(follow_wait).is_none() {
        return out;
    }
    for cue in cues {
        out.push(t);
        match follow_wait(cue) {
            Some(wait) => t += wait,
            None => break,
        }
    }
    out
}

/// The part of the show cue `index` belongs to: itself, or the part before it for a hit.
/// `None` for hits that no part comes before.
#[must_use]
pub fn part_of(cues: &[Cue], index: usize) -> Option<usize> {
    let end = (index + 1).min(cues.len());
    (0..end).rev().find(|i| !cues[*i].is_hit())
}

/// The first part of the show after cue `index`.
#[must_use]
pub fn part_after(cues: &[Cue], index: usize) -> Option<usize> {
    (index + 1..cues.len()).find(|i| !cues[*i].is_hit())
}

/// A cue's follow time when it has a usable one: finite, and not negative.
pub(crate) fn follow_wait(cue: &Cue) -> Option<f64> {
    cue.follow_seconds
        .filter(|w| w.is_finite())
        .map(|w| w.max(0.0))
}

/// A parsed parameter address with where a fade takes it from (when that is known) and to.
type Entry = (ParamAddress, Option<ParamValue>, ParamValue);
/// What one fade moves.
type Entries = Vec<Entry>;

/// The patch that puts one faded parameter `t` of the way from where it was.
fn faded((address, from, to): &Entry, t: f64) -> ParamPatch {
    let value = match from {
        Some(start) => blend_value(start, to, t),
        None => to.clone(),
    };
    ParamPatch {
        address: address.clone(),
        value,
    }
}

/// Drives cue playback.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CueRunner {
    /// Index of the cue GO'd last.
    pub current: Option<usize>,
    /// Running fade.
    pub fade: Option<Fade>,
    /// Clock time of the last GO, while that cue's follow-on is armed. `None` once the list is
    /// held or stopped: nothing follows on until the next GO.
    pub since: Option<f64>,
    /// The clock time the list was paused at, while it is: the fade stands still and nothing
    /// follows on until [`CueRunner::resume`], a GO or a stop.
    pub paused: Option<f64>,
    /// The clock time the list came to the end of a part that waits for GO
    /// ([`Cue::wait_for_go`]), while it waits there.
    pub waiting: Option<f64>,
    /// The fade of a part that a hit of light went during: it runs on under the hit, so a hit
    /// never leaves a look half faded in.
    under: Option<(Fade, Entries)>,
    /// The running fade is a hit's.
    hitting: bool,
    /// Pre-parsed parameter addresses and endpoint values for the running fade.
    fade_entries: Entries,
}

impl CueRunner {
    /// Starts fading to `cue` from the project's live values. A hit leaves the fade of the part
    /// it is in running, but for what the hit itself lights.
    ///
    /// A value the cue stores for a widget's file, folder or place (an older show could) is
    /// left out: those are never live values (see [`owner_only_values`]).
    pub fn go(&mut self, project: &Project, cue: &Cue, index: usize, now: f64) {
        let live = capture(project);
        let mut from = BTreeMap::new();
        let mut entries = Vec::with_capacity(cue.values.len());
        let to: BTreeMap<String, ParamValue> = cue
            .values
            .iter()
            .filter(|(k, _)| !crate::project::owner_only_address(k))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        for (k, v) in &to {
            let addr = ParamAddress::parse(k).ok();
            let start = live
                .get(k)
                .cloned()
                .or_else(|| addr.as_ref().and_then(|a| project.get_param(a)));
            if let Some(ref sv) = start {
                from.insert(k.clone(), sv.clone());
            }
            if let Some(addr) = addr {
                entries.push((addr, start, v.clone()));
            }
        }
        self.under = if cue.is_hit() {
            let mut under = if self.hitting {
                self.under.take()
            } else {
                let entries = std::mem::take(&mut self.fade_entries);
                self.fade.take().map(|fade| (fade, entries))
            };
            if let Some((_, theirs)) = &mut under {
                theirs.retain(|(address, _, _)| !cue.values.contains_key(&address.to_string()));
            }
            under
        } else {
            None
        };
        self.hitting = cue.is_hit();
        self.fade = Some(Fade {
            from,
            to,
            start: now,
            duration: cue.fade_seconds.max(0.0),
        });
        self.fade_entries = entries;
        self.current = Some(index);
        self.since = Some(now);
        self.paused = None;
        self.waiting = None;
    }

    /// The clock the list keeps at `now`: it stands still while the list is paused or waits.
    #[must_use]
    pub fn clock(&self, now: f64) -> f64 {
        self.paused.or(self.waiting).unwrap_or(now)
    }

    /// Where the list is on its timeline ([`start_times`]) at `now`, in seconds from the first
    /// cue's GO. `None` when it is stopped, and when the list does not run itself up to the
    /// current cue.
    #[must_use]
    pub fn place(&self, cues: &[Cue], now: f64) -> Option<f64> {
        let start = start_times(cues).get(self.current?).copied()?;
        Some(start + (self.clock(now) - self.since?).max(0.0))
    }

    /// True when the list stops for GO where the current cue's time is up, though the next cue
    /// has its time: the part that ends there says so ([`Cue::wait_for_go`]).
    #[must_use]
    pub fn waits_next(&self, cues: &[Cue]) -> bool {
        let Some(next) = self.following(cues.len()) else {
            return false;
        };
        let part = self.current.and_then(|i| part_of(cues, i));
        !cues[next].is_hit() && part.is_some_and(|i| cues[i].wait_for_go)
    }

    /// Stops the list for GO when it has come to the end of a part that waits for it. True when
    /// it did so now; the running fade goes on to its end.
    pub fn wait_if_due(&mut self, cues: &[Cue], now: f64) -> bool {
        let due = self.waiting.is_none()
            && self.paused.is_none()
            && self.waits_next(cues)
            && self.follow_in(cues, now).is_some_and(|left| left <= 0.0);
        if due {
            self.waiting = self.follow_at(cues);
        }
        due
    }

    /// Lets a list that waits for GO run on at `now` without one, because nothing asks it to
    /// wait any more. False when it was not waiting.
    pub fn run_on(&mut self, now: f64) -> bool {
        let Some(at) = self.waiting.take() else {
            return false;
        };
        if let (Some(since), true) = (&mut self.since, (now - at).is_finite()) {
            *since += now - at;
        }
        true
    }

    /// The cue that follows the current one by itself, once the current cue's follow time has
    /// passed since its GO. The last cue is followed by the first, so a list whose every cue
    /// follows on loops; a last cue without a follow time ends the run, and a part that waits
    /// for GO is followed by nothing until then.
    #[must_use]
    pub fn follow_due(&self, cues: &[Cue], now: f64) -> Option<usize> {
        let stands = self.paused.is_some() || self.waiting.is_some();
        if stands || self.follow_in(cues, now)? > 0.0 || self.waits_next(cues) {
            return None;
        }
        self.following(cues.len())
    }

    /// The clock time the current cue is followed at: its GO plus its follow time. `None` when
    /// nothing will follow. A follow-on that goes at this time, not at the frame that noticed
    /// it, keeps a long list in step with a soundtrack: a frame's lateness never adds up.
    #[must_use]
    pub fn follow_at(&self, cues: &[Cue]) -> Option<f64> {
        let wait = follow_wait(cues.get(self.current?)?)?;
        self.following(cues.len())?;
        Some(self.since? + wait)
    }

    /// Seconds until the current cue is followed, `0` when it is due. `None` when nothing will
    /// follow: no cue has gone, the current one waits for GO, or the list is held. While the
    /// list is paused it is what was left when the pause began.
    #[must_use]
    pub fn follow_in(&self, cues: &[Cue], now: f64) -> Option<f64> {
        Some((self.follow_at(cues)? - self.clock(now)).max(0.0))
    }

    /// Seconds until the list stops running by itself: the time to the next follow-on, every
    /// follow time after it, and the fade of the cue that ends the run. `None` when nothing
    /// will follow, and when the list loops.
    #[must_use]
    pub fn run_left(&self, cues: &[Cue], now: f64) -> Option<f64> {
        let mut total = self.follow_in(cues, now)?;
        for cue in cues.get(self.current? + 1..)? {
            match follow_wait(cue) {
                Some(wait) => total += wait,
                None => return Some(total + cue.fade_seconds.max(0.0)),
            }
        }
        None
    }

    /// The cue after the current one for a follow-on: the next, or the first after the last
    /// (never the only cue again).
    fn following(&self, count: usize) -> Option<usize> {
        self.next_index(count)
            .or_else(|| (count > 1 && self.current.is_some()).then_some(0))
    }

    /// Holds the list: the running fade finishes, nothing follows on until the next GO.
    pub fn hold(&mut self) {
        self.since = None;
        self.waiting = None;
    }

    /// Moves the follow-on `seconds` later (earlier when negative): the music the list plays
    /// along turned out to be heard that far behind it, so the next cue waits for it. The fade
    /// that is running is left alone: moving it would make the picture jump.
    pub fn delay(&mut self, seconds: f64) {
        if let (Some(since), true) = (&mut self.since, seconds.is_finite()) {
            *since += seconds;
        }
    }

    /// Pauses the list at `now`: the running fade stands still where it is and nothing follows
    /// on, until [`CueRunner::resume`]. A GO or a stop ends the pause too. False when it is
    /// paused already.
    pub fn pause(&mut self, now: f64) -> bool {
        if self.paused.is_some() {
            return false;
        }
        self.paused = Some(now);
        true
    }

    /// Lets a paused list run on at `now` as if no time had passed: the fade and the follow-on
    /// are moved by how long it was paused. False when it is not paused.
    pub fn resume(&mut self, now: f64) -> bool {
        let Some(at) = self.paused.take() else {
            return false;
        };
        let waited = now - at;
        if waited.is_finite() {
            if let Some(since) = &mut self.since {
                *since += waited;
            }
            let under = self.under.as_mut().map(|(fade, _)| fade);
            for fade in self.fade.iter_mut().chain(under) {
                fade.start += waited;
            }
        }
        true
    }

    /// True while a follow-on is armed.
    #[must_use]
    pub fn is_running(&self, cues: &[Cue]) -> bool {
        self.since.is_some()
            && self
                .current
                .and_then(|i| cues.get(i))
                .is_some_and(|c| follow_wait(c).is_some())
    }

    /// The cue GO would run next out of `count` cues: the one after the current one, or the
    /// first when none has run. `None` after the last cue: GO never wraps back to the opening
    /// look by accident; GO a cue by name (or click it) to start again.
    #[must_use]
    pub fn next_index(&self, count: usize) -> Option<usize> {
        let index = self.current.map_or(0, |i| i + 1);
        (index < count).then_some(index)
    }

    /// The cue GO fades to: the next part of the show, past the hits inside this one. `None`
    /// after the last part, but for a list that loops and waits for GO there: then the first.
    #[must_use]
    pub fn next_stop(&self, cues: &[Cue]) -> Option<usize> {
        if self.waiting.is_some() {
            return self.following(cues.len());
        }
        (self.next_index(cues.len())?..cues.len()).find(|i| !cues[*i].is_hit())
    }

    /// The cue Back fades to. As in a music player: more than [`BACK_TO_START`] seconds into a
    /// part of a list that runs itself it is the start of that part, else the part before.
    /// `None` when there is none.
    #[must_use]
    pub fn back_stop(&self, cues: &[Cue], now: f64) -> Option<usize> {
        let current = self.current.filter(|i| *i < cues.len())?;
        let before = |end: usize| (0..end).rev().find(|i| !cues[*i].is_hit());
        let part = before(current + 1)?;
        if self.is_running(cues) {
            let times = start_times(cues);
            let gone = self.clock(now) - self.since.unwrap_or(now);
            if let (Some(start), Some(here)) = (times.get(part), times.get(current)) {
                if here - start + gone > BACK_TO_START {
                    return Some(part);
                }
            }
        }
        before(part)
    }

    /// GO to the cue after the current one, if any. Returns its index.
    pub fn go_next(&mut self, project: &Project, now: f64) -> Option<usize> {
        let index = self.next_index(project.cues.len())?;
        let cue = project.cues.get(index)?.clone();
        self.go(project, &cue, index, now);
        Some(index)
    }

    /// Patches to apply at `now`. Empty when no fade is running.
    pub fn tick(&mut self, now: f64) -> Vec<ParamPatch> {
        let now = self.paused.unwrap_or(now);
        let mut patches = Vec::new();
        if let Some((fade, entries)) = &self.under {
            let t = fade.progress(now);
            patches.extend(entries.iter().map(|entry| faded(entry, t)));
            if t >= 1.0 {
                self.under = None;
            }
        }
        let Some(fade) = &self.fade else {
            return patches;
        };
        let t = fade.progress(now);
        if !self.fade_entries.is_empty() || fade.to.is_empty() {
            patches.extend(self.fade_entries.iter().map(|entry| faded(entry, t)));
        } else {
            for (address, to) in &fade.to {
                let Ok(addr) = ParamAddress::parse(address) else {
                    continue;
                };
                let value = match fade.from.get(address) {
                    Some(from) => blend_value(from, to, t),
                    None => to.clone(),
                };
                patches.push(ParamPatch {
                    address: addr,
                    value,
                });
            }
        }
        if t >= 1.0 {
            self.fade = None;
            self.fade_entries.clear();
        }
        patches
    }

    /// Cancels any running fade (values stay where they are) and holds the list.
    pub fn stop(&mut self) {
        self.fade = None;
        self.under = None;
        self.fade_entries.clear();
        self.since = None;
        self.paused = None;
        self.waiting = None;
    }

    /// True while a fade runs.
    pub fn is_fading(&self) -> bool {
        self.fade.is_some() || self.under.is_some()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
