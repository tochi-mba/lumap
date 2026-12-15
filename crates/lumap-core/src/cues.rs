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
    }
    for p in ["r", "g", "b", "brightness"] {
        out.push(format!("/lightbar/{p}"));
    }
    out
}

/// Snapshot of every live parameter built directly without parsing temporary addresses.
pub fn capture(project: &Project) -> BTreeMap<String, ParamValue> {
    use ParamValue::{Bool, Number};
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
    }
    let lb = &project.game.lightbar;
    out.insert("/lightbar/r".into(), Number(f64::from(lb.rgb[0]) / 255.0));
    out.insert("/lightbar/g".into(), Number(f64::from(lb.rgb[1]) / 255.0));
    out.insert("/lightbar/b".into(), Number(f64::from(lb.rgb[2]) / 255.0));
    out.insert(
        "/lightbar/brightness".into(),
        Number(f64::from(lb.brightness) / 100.0),
    );
    out
}

/// Interpolates between two values at `t ∈ [0,1]`.
pub fn blend_value(from: &ParamValue, to: &ParamValue, t: f64) -> ParamValue {
    match (from, to) {
        (ParamValue::Number(a), ParamValue::Number(b)) => {
            ParamValue::Number(a + (b - a) * t.clamp(0.0, 1.0))
        }
        (ParamValue::Bool(a), ParamValue::Bool(b)) => {
            ParamValue::Bool(if t >= 0.5 { *b } else { *a })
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

/// A cue's follow time when it has a usable one: finite, and not negative.
fn follow_wait(cue: &Cue) -> Option<f64> {
    cue.follow_seconds
        .filter(|w| w.is_finite())
        .map(|w| w.max(0.0))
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
    /// Pre-parsed parameter addresses and endpoint values for the running fade.
    fade_entries: Vec<(ParamAddress, Option<ParamValue>, ParamValue)>,
}

impl CueRunner {
    /// Starts fading to `cue` from the project's live values.
    pub fn go(&mut self, project: &Project, cue: &Cue, index: usize, now: f64) {
        let live = capture(project);
        let mut from = BTreeMap::new();
        let mut entries = Vec::with_capacity(cue.values.len());
        for (k, v) in &cue.values {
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
        self.fade = Some(Fade {
            from,
            to: cue.values.clone(),
            start: now,
            duration: cue.fade_seconds.max(0.0),
        });
        self.fade_entries = entries;
        self.current = Some(index);
        self.since = Some(now);
        self.paused = None;
    }

    /// The cue that follows the current one by itself, once the current cue's follow time has
    /// passed since its GO. The last cue is followed by the first, so a list whose every cue
    /// follows on loops; a last cue without a follow time ends the run.
    #[must_use]
    pub fn follow_due(&self, cues: &[Cue], now: f64) -> Option<usize> {
        if self.paused.is_some() || self.follow_in(cues, now)? > 0.0 {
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
        Some((self.follow_at(cues)? - self.paused.unwrap_or(now)).max(0.0))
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
            if let Some(fade) = &mut self.fade {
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
    /// after the last part.
    #[must_use]
    pub fn next_stop(&self, cues: &[Cue]) -> Option<usize> {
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
            let gone = self.paused.unwrap_or(now) - self.since.unwrap_or(now);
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
        let Some(fade) = &self.fade else {
            return Vec::new();
        };
        let t = fade.progress(now);
        let mut patches = Vec::new();
        if !self.fade_entries.is_empty() || fade.to.is_empty() {
            patches.reserve(self.fade_entries.len());
            for (addr, from, to) in &self.fade_entries {
                let value = match from {
                    Some(start) => blend_value(start, to, t),
                    None => to.clone(),
                };
                patches.push(ParamPatch {
                    address: addr.clone(),
                    value,
                });
            }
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
        self.fade_entries.clear();
        self.since = None;
        self.paused = None;
    }

    /// True while a fade runs.
    pub fn is_fading(&self) -> bool {
        self.fade.is_some()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::{demo_project, Playback, Source, SourceKind};

    fn project_with_cues() -> Project {
        let mut p = demo_project();
        p.sources.push(Source {
            id: "clip".into(),
            kind: SourceKind::Video {
                path: "c.mp4".into(),
                playback: Playback::default(),
            },
        });
        let mut dark = capture(&p);
        dark.insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
        dark.insert("/show/blackout".into(), ParamValue::Bool(true));
        let mut bright = capture(&p);
        bright.insert("/surface/logo/opacity".into(), ParamValue::Number(1.0));
        p.cues = vec![
            Cue {
                role: None,
                id: "dark".into(),
                name: "Dark".into(),
                fade_seconds: 2.0,
                follow_seconds: None,
                values: dark,
            },
            Cue {
                role: None,
                id: "bright".into(),
                name: "Bright".into(),
                fade_seconds: 0.0,
                follow_seconds: None,
                values: bright,
            },
        ];
        p
    }

    #[test]
    fn capture_covers_every_live_address() {
        let p = project_with_cues();
        let addrs = live_addresses(&p);
        assert!(!addrs.contains(&"/show/blackout".to_string()));
        assert!(!addrs.contains(&"/show/master".to_string()));
        assert!(addrs.contains(&"/surface/logo/visible".to_string()));
        assert!(addrs.contains(&"/output/left/gamma".to_string()));
        assert!(addrs.contains(&"/source/clip/speed".to_string()));
        assert!(
            !addrs.iter().any(|a| a.starts_with("/source/grid")),
            "patterns have no transport"
        );
        let snap = capture(&p);
        assert_eq!(snap.len(), addrs.len(), "every live address resolves");
        assert_eq!(snap["/surface/logo/opacity"], ParamValue::Number(0.8));
    }

    #[test]
    fn values_blend() {
        assert_eq!(
            blend_value(&ParamValue::Number(0.0), &ParamValue::Number(1.0), 0.25),
            ParamValue::Number(0.25)
        );
        assert_eq!(
            blend_value(&ParamValue::Number(0.0), &ParamValue::Number(1.0), 7.0),
            ParamValue::Number(1.0)
        );
        assert_eq!(
            blend_value(&ParamValue::Bool(false), &ParamValue::Bool(true), 0.49),
            ParamValue::Bool(false)
        );
        assert_eq!(
            blend_value(&ParamValue::Bool(false), &ParamValue::Bool(true), 0.5),
            ParamValue::Bool(true)
        );
        assert_eq!(
            blend_value(&ParamValue::Text("a".into()), &ParamValue::Number(2.0), 0.0),
            ParamValue::Number(2.0)
        );
    }

    #[test]
    fn runner_fades_numbers_and_switches_bools_at_midpoint() {
        let mut p = project_with_cues();
        let mut r = CueRunner::default();
        assert!(r.tick(0.0).is_empty());
        assert_eq!(r.go_next(&p, 10.0), Some(0));
        assert!(r.is_fading());
        let apply = |p: &mut Project, patches: Vec<ParamPatch>| {
            for patch in patches {
                p.apply_patch(&patch).unwrap();
            }
        };
        apply(&mut p, r.tick(10.5));
        assert!(
            (p.surface("logo").unwrap().opacity - 0.6).abs() < 1e-9,
            "quarter way: 0.8 -> 0.0"
        );
        assert!(!p.blackout, "bools hold until half way");
        apply(&mut p, r.tick(11.0));
        assert!(p.blackout);
        assert!(r.is_fading());
        apply(&mut p, r.tick(12.5));
        assert_eq!(p.surface("logo").unwrap().opacity, 0.0);
        assert!(!r.is_fading(), "fade finished");
        assert!(r.tick(13.0).is_empty());
        // Next cue has zero fade: lands immediately.
        assert_eq!(r.go_next(&p, 20.0), Some(1));
        apply(&mut p, r.tick(20.0));
        assert_eq!(p.surface("logo").unwrap().opacity, 1.0);
        assert!(!r.is_fading());
        assert_eq!(r.next_index(p.cues.len()), None);
        assert_eq!(r.go_next(&p, 21.0), None, "stops after the last cue");
        assert_eq!(r.current, Some(1), "the last cue stays current");
        r.stop();
        assert!(!r.is_fading());
        let empty = Project::default();
        assert_eq!(r.go_next(&empty, 0.0), None);
    }

    fn timed(id: &str, fade: f64, follow: Option<f64>) -> Cue {
        Cue {
            role: None,
            id: id.into(),
            name: String::new(),
            fade_seconds: fade,
            follow_seconds: follow,
            values: BTreeMap::new(),
        }
    }

    #[test]
    fn a_list_with_follow_times_runs_itself_and_ends() {
        let mut p = demo_project();
        p.cues = vec![
            timed("a", 2.0, Some(10.0)),
            timed("b", 2.0, Some(5.0)),
            timed("c", 3.0, None),
            timed("d", 1.0, Some(4.0)),
        ];
        assert_eq!(run_seconds(&p.cues), Some(18.0));
        assert_eq!(start_times(&p.cues), vec![0.0, 10.0, 15.0]);
        let mut r = CueRunner::default();
        assert_eq!(r.follow_in(&p.cues, 0.0), None, "nothing has gone");
        assert_eq!(r.follow_due(&p.cues, 99.0), None);
        assert_eq!(r.run_left(&p.cues, 99.0), None);
        assert!(!r.is_running(&p.cues));
        assert_eq!(r.go_next(&p, 100.0), Some(0));
        assert!(r.is_running(&p.cues));
        assert_eq!(r.follow_at(&p.cues), Some(110.0));
        assert_eq!(r.follow_in(&p.cues, 104.0), Some(6.0));
        assert_eq!(r.run_left(&p.cues, 104.0), Some(6.0 + 5.0 + 3.0));
        assert_eq!(r.follow_due(&p.cues, 109.9), None);
        assert_eq!(r.follow_due(&p.cues, 110.0), Some(1));
        let b = p.cues[1].clone();
        r.go(&p, &b, 1, 110.0);
        assert_eq!(r.follow_due(&p.cues, 114.0), None);
        assert_eq!(r.follow_due(&p.cues, 115.5), Some(2));
        assert_eq!(r.follow_in(&p.cues, 400.0), Some(0.0), "never negative");
        let c = p.cues[2].clone();
        r.go(&p, &c, 2, 115.0);
        assert_eq!(r.follow_in(&p.cues, 500.0), None, "this cue waits for GO");
        assert_eq!(r.follow_due(&p.cues, 500.0), None);
        assert_eq!(r.run_left(&p.cues, 500.0), None);
        assert!(!r.is_running(&p.cues));
    }

    #[test]
    fn go_and_back_stop_at_parts_and_pass_the_hits() {
        let hit = |id: &str, follow| Cue {
            role: Some(CueRole::Hit),
            ..timed(id, 0.0, Some(follow))
        };
        let mut cues = vec![
            timed("dawn", 1.0, Some(10.0)),
            timed("drop", 1.0, Some(2.0)),
            hit("flash", 0.0),
            hit("dim", 2.0),
            hit("flash-2", 0.0),
            hit("dim-2", 2.0),
            timed("end", 1.0, None),
        ];
        let mut r = CueRunner::default();
        assert_eq!(
            (r.next_stop(&cues), r.back_stop(&cues, 0.0)),
            (Some(0), None)
        );
        // In the fall of the second hit, four and a half seconds into its part.
        (r.current, r.since) = (Some(5), Some(100.0));
        assert_eq!(r.next_stop(&cues), Some(6));
        assert_eq!(r.back_stop(&cues, 100.5), Some(1), "the part's own start");
        // Just into the part: the one before, whether a hit has gone yet or not.
        (r.current, r.since) = (Some(1), Some(100.0));
        assert_eq!(r.back_stop(&cues, 101.5), Some(0));
        assert_eq!(r.back_stop(&cues, 102.5), Some(1));
        r.paused = Some(101.0);
        assert_eq!(r.back_stop(&cues, 900.0), Some(0), "a pause takes no time");
        r.paused = None;
        // A part that waits for GO never goes back to itself, nor does a list that is held.
        (r.current, r.since) = (Some(6), Some(100.0));
        assert_eq!(r.back_stop(&cues, 500.0), Some(1));
        assert_eq!(r.next_stop(&cues), None);
        (r.current, r.since) = (Some(5), None);
        assert_eq!(r.back_stop(&cues, 500.0), Some(0));
        // A show made before cues had roles names its hits; your own cue of that name stays.
        for (id, made) in [("show-003-hit", true), ("hit", false)] {
            let old = Cue {
                id: id.into(),
                name: "Hit".into(),
                ..timed("x", 0.0, None)
            };
            assert_eq!(old.is_hit(), made, "{id}");
        }
        cues.truncate(3);
        assert_eq!(
            r.back_stop(&cues, 0.0),
            None,
            "a cue that is no longer there"
        );
        let text = toml::to_string(&cues[2]).unwrap();
        assert!(text.contains("role = \"hit\""), "{text}");
        assert_eq!(toml::from_str::<Cue>(&text).unwrap(), cues[2]);
        assert!(!toml::to_string(&cues[0]).unwrap().contains("role"));
    }

    #[test]
    fn hold_and_stop_disarm_the_follow_on_until_the_next_go() {
        let mut p = demo_project();
        p.cues = vec![timed("a", 4.0, Some(1.0)), timed("b", 0.0, None)];
        let mut r = CueRunner::default();
        r.go_next(&p, 0.0);
        r.hold();
        assert!(r.is_fading(), "hold lets the fade finish");
        assert_eq!(r.follow_due(&p.cues, 60.0), None);
        assert!(!r.is_running(&p.cues));
        let a = p.cues[0].clone();
        r.go(&p, &a, 0, 70.0);
        assert_eq!(r.follow_due(&p.cues, 71.0), Some(1));
        r.stop();
        assert!(!r.is_fading());
        assert_eq!(r.follow_due(&p.cues, 99.0), None);
        assert_eq!(r.current, Some(0), "the cue stays current");
        r.delay(1.0);
        assert_eq!(r.since, None, "nothing to delay");
    }

    #[test]
    fn a_paused_list_stands_still_and_runs_on_as_if_no_time_had_passed() {
        let mut p = demo_project();
        p.cues = vec![timed("a", 4.0, Some(10.0)), timed("b", 0.0, None)];
        let mut r = CueRunner::default();
        assert!(!r.resume(0.0), "not paused");
        r.go_next(&p, 100.0);
        assert!(r.pause(102.0));
        assert!(!r.pause(103.0), "paused already");
        // However long it is paused, the fade stays half done and nothing follows on.
        assert_eq!(r.follow_in(&p.cues, 500.0), Some(8.0));
        assert_eq!(r.follow_due(&p.cues, 500.0), None);
        r.tick(500.0);
        assert!(r.is_fading(), "the fade is not over");
        assert_eq!(r.fade.as_ref().unwrap().progress(r.paused.unwrap()), 0.5);
        // Let go 400 s later: two seconds of fade and eight of waiting are still to come.
        assert!(r.resume(502.0));
        assert_eq!(r.paused, None);
        assert_eq!(r.fade.as_ref().unwrap().progress(502.0), 0.5);
        assert_eq!(r.follow_at(&p.cues), Some(510.0));
        assert_eq!(r.follow_due(&p.cues, 509.0), None);
        assert_eq!(r.follow_due(&p.cues, 510.0), Some(1));
        r.tick(504.0);
        assert!(!r.is_fading());
        // A list paused at the moment its next cue is due does not let it go.
        assert!(r.pause(510.0));
        assert_eq!(r.follow_due(&p.cues, 510.0), None);
        // A GO ends the pause, and so does a stop.
        let b = p.cues[1].clone();
        r.go(&p, &b, 1, 600.0);
        assert_eq!(r.paused, None);
        r.pause(601.0);
        r.stop();
        assert_eq!(r.paused, None);
        // A pause that ends at no time at all moves nothing.
        let a = p.cues[0].clone();
        r.go(&p, &a, 0, 700.0);
        r.pause(701.0);
        assert!(r.resume(f64::NAN));
        assert_eq!(r.follow_at(&p.cues), Some(710.0));
    }

    #[test]
    fn a_delay_moves_the_follow_on_and_leaves_the_fade_alone() {
        let mut p = demo_project();
        p.cues = vec![timed("a", 4.0, Some(10.0)), timed("b", 0.0, None)];
        let mut r = CueRunner::default();
        r.go_next(&p, 100.0);
        r.delay(0.5);
        assert_eq!(r.follow_at(&p.cues), Some(110.5));
        assert_eq!(r.fade.as_ref().unwrap().start, 100.0);
        assert_eq!(
            r.fade.as_ref().unwrap().progress(102.0),
            0.5,
            "no jump in the picture"
        );
        r.delay(-0.25);
        assert_eq!(r.follow_at(&p.cues), Some(110.25));
        r.delay(f64::NAN);
        assert_eq!(r.follow_at(&p.cues), Some(110.25), "not a number: ignored");
    }

    #[test]
    fn a_list_whose_every_cue_follows_on_loops() {
        let mut p = demo_project();
        p.cues = vec![timed("a", 0.0, Some(1.0)), timed("b", 0.0, Some(2.0))];
        assert_eq!(run_seconds(&p.cues), None, "no end");
        assert_eq!(start_times(&p.cues), vec![0.0, 1.0]);
        let mut r = CueRunner::default();
        let b = p.cues[1].clone();
        r.go(&p, &b, 1, 10.0);
        assert_eq!(r.follow_due(&p.cues, 11.0), None);
        assert_eq!(
            r.follow_due(&p.cues, 12.0),
            Some(0),
            "the first follows the last"
        );
        assert_eq!(r.run_left(&p.cues, 11.0), None);
        // A lone cue is never followed by itself.
        p.cues.truncate(1);
        let a = p.cues[0].clone();
        r.go(&p, &a, 0, 20.0);
        assert_eq!(r.follow_due(&p.cues, 99.0), None);
        assert_eq!(run_seconds(&p.cues), None);
        assert_eq!(run_seconds(&[]), None);
        assert!(start_times(&[]).is_empty());
        assert!(start_times(&[timed("x", 0.0, None)]).is_empty());
    }

    #[test]
    fn odd_follow_times_are_tolerated_and_follow_times_round_trip() {
        let mut p = demo_project();
        p.cues = vec![
            timed("a", 0.0, Some(-5.0)),
            timed("b", 0.0, Some(f64::NAN)),
            timed("c", 0.0, None),
        ];
        let mut r = CueRunner::default();
        r.go_next(&p, 0.0);
        assert_eq!(
            r.follow_due(&p.cues, 0.0),
            Some(1),
            "a negative time is none"
        );
        let b = p.cues[1].clone();
        r.go(&p, &b, 1, 1.0);
        assert_eq!(
            r.follow_due(&p.cues, 1e9),
            None,
            "not a number: wait for GO"
        );
        assert_eq!(run_seconds(&p.cues), Some(0.0));
        p.cues = vec![timed("a", 1.5, Some(12.25)), timed("b", 0.0, None)];
        let text = p.to_toml().unwrap();
        assert!(text.contains("follow_seconds = 12.25"));
        assert_eq!(
            text.matches("follow_seconds").count(),
            1,
            "left out when unset"
        );
        let back = Project::from_toml(&text).unwrap();
        assert_eq!(back.cues, p.cues);
    }

    #[test]
    fn missing_from_values_and_bad_addresses_are_tolerated() {
        let mut p = demo_project();
        let mut values = BTreeMap::new();
        values.insert("/surface/ghost/opacity".into(), ParamValue::Number(0.5));
        values.insert("not an address".into(), ParamValue::Number(0.5));
        values.insert("/show/master".into(), ParamValue::Number(0.25));
        let cue = Cue {
            role: None,
            id: "c".into(),
            name: String::new(),
            fade_seconds: 1.0,
            follow_seconds: None,
            values,
        };
        let mut r = CueRunner::default();
        r.go(&p, &cue, 0, 0.0);
        let patches = r.tick(0.5);
        assert_eq!(patches.len(), 2, "the unparseable address is skipped");
        for patch in patches {
            let _ = p.apply_patch(&patch);
        }
        assert!((p.master - 0.625).abs() < 1e-9);
        assert_eq!(
            Fade {
                from: BTreeMap::new(),
                to: BTreeMap::new(),
                start: 0.0,
                duration: 0.0
            }
            .progress(0.0),
            1.0
        );
        let text = p.to_toml().unwrap();
        assert!(text.contains("[[cues]]") || p.cues.is_empty());
    }

    #[test]
    fn cue_crossfades_controller_lamp_colours() {
        let mut p = project_with_cues();
        p.game.lightbar.rgb = [0, 0, 255];
        let a_vals = capture(&p);
        p.game.lightbar.rgb = [255, 100, 0];
        let b_vals = capture(&p);

        p.cues = vec![
            Cue {
                role: None,
                id: "blue".into(),
                name: "Blue".into(),
                fade_seconds: 0.0,
                follow_seconds: None,
                values: a_vals,
            },
            Cue {
                role: None,
                id: "amber".into(),
                name: "Amber".into(),
                fade_seconds: 2.0,
                follow_seconds: None,
                values: b_vals,
            },
        ];

        let mut r = CueRunner::default();
        r.go(&p, &p.cues[0], 0, 0.0);
        for patch in r.tick(0.0) {
            let _ = p.apply_patch(&patch);
        }
        assert_eq!(p.game.lightbar.rgb, [0, 0, 255]);

        r.go(&p, &p.cues[1], 1, 10.0);
        for patch in r.tick(11.0) {
            let _ = p.apply_patch(&patch);
        }
        assert!((126..=129).contains(&p.game.lightbar.rgb[0]));
        assert!((48..=52).contains(&p.game.lightbar.rgb[1]));
        assert!((126..=129).contains(&p.game.lightbar.rgb[2]));
    }

    #[test]
    fn show_countdown_omits_defaults_and_round_trips() {
        let def = Project::default();
        assert!(def.countdown.is_empty());
        let toml_def = def.to_toml().unwrap();
        assert!(!toml_def.contains("countdown"));

        let mut custom = def;
        custom.countdown = ShowCountdown {
            enabled: true,
            seconds: 12.0,
            message: "Curtain up".into(),
        };
        let toml_custom = custom.to_toml().unwrap();
        assert!(toml_custom.contains("Curtain up"), "{toml_custom}");
        let parsed = Project::from_toml(&toml_custom).unwrap();
        assert_eq!(parsed.countdown, custom.countdown);
    }
}
