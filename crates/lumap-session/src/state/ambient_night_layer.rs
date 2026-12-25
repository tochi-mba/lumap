//! Layering math and Path Light fade envelope helpers for `ambient_night`.

use super::{
    NightRuntime, NightStatus, SceneNight, PATH_LIGHT_FADE_IN_SECS, PATH_LIGHT_FADE_OUT_SECS,
    PATH_LIGHT_MAX_LUM,
};
use lumap_core::project::Project;

/// `st` brought `share` of the way (`0.0..=1.0`) from nothing to the night it is: how the
/// night comes back over a wall a show has just given back.
pub(super) fn share_of(st: NightStatus, share: f64) -> NightStatus {
    let s = share as f32;
    NightStatus {
        mix: st.mix * s,
        warmth: st.warmth * s,
        max_luminance: 1.0 - (1.0 - st.max_luminance) * s,
        sleep_fade: st.sleep_fade * share,
        ..st
    }
}

/// The night as it is this moment, ready to be laid over a picture.
pub(super) struct NightLayer {
    pub(super) st: NightStatus,
    pub(super) path_lvl: f32,
    pub(super) path_warmth: f32,
}

impl NightLayer {
    /// `share` (`0.0..=1.0`) of the night `st` with a Path Light at `path_lvl`.
    pub(super) fn of(st: NightStatus, share: f64, path_lvl: f32, path_warmth: f32) -> Self {
        Self {
            st: share_of(st, share),
            path_lvl: path_lvl * share as f32,
            path_warmth,
        }
    }

    pub(super) fn path_on(&self) -> bool {
        self.path_lvl > 1e-4
    }

    pub(super) fn warmth(&self) -> f32 {
        self.st.warmth.max(if self.path_on() {
            self.path_warmth
        } else {
            0.0
        })
    }

    pub(super) fn cap(&self) -> f32 {
        if self.path_on() && self.st.sleep_fade >= 0.5 {
            self.path_lvl.clamp(0.05, PATH_LIGHT_MAX_LUM)
        } else {
            self.st.max_luminance
        }
    }

    /// `master` as the sleep and the glow leave it, before the night filter's cap.
    pub(super) fn master(&self, master: f64) -> f64 {
        if self.st.sleep_fade <= 1e-6 {
            return master;
        }
        let sleep_master = master * (1.0 - self.st.sleep_fade);
        if !self.path_on() {
            return sleep_master.clamp(0.0, 1.0);
        }
        let lift = f64::from(self.path_lvl) / f64::from(self.cap().clamp(0.05, 1.0));
        sleep_master.max(lift).clamp(0.0, 1.0)
    }

    /// What this night does to the ambient scene, which is drawn at a Master of 1.
    pub(super) fn on_scene(&self) -> SceneNight {
        let light = self.master(1.0) * f64::from(self.cap().clamp(0.05, 1.0));
        SceneNight {
            dark: (1.0 - light).clamp(0.0, 1.0),
            warmth: self.warmth(),
        }
    }

    pub(super) fn lay_over(&self, p: &mut Project) {
        p.night_mode.enabled = self.st.mix > 1e-6 || self.path_on();
        p.night_mode.warmth = self.warmth();
        p.night_mode.max_luminance = self.cap();
        p.master = self.master(p.master);
        if self.st.sleep_fade >= 0.999 && !self.path_on() && !self.st.orientation_sliver {
            p.blackout = true;
        }
    }
}

/// Begins the 8-second fade-out of a running Path Light; one already fading out keeps its
/// nearer end. The one way a Path Light ends early: cancelled, or a show taking the wall.
pub(super) fn fade_out_path_light(rt: &mut NightRuntime, now: f64) {
    if path_light_running(rt, now) {
        let fade_end = now + PATH_LIGHT_FADE_OUT_SECS;
        rt.path_light_end = rt.path_light_end.map(|end| end.min(fade_end));
    }
}

/// True from the moment a Path Light is turned on until its end, its first instant included.
pub(super) fn path_light_running(rt: &NightRuntime, now: f64) -> bool {
    match (rt.path_light_start, rt.path_light_end) {
        (Some(start), Some(end)) => now.is_finite() && start <= now && now < end,
        _ => false,
    }
}

pub(super) fn compute_path_light_level(rt: &NightRuntime, now: f64) -> f32 {
    let (Some(start), Some(end)) = (rt.path_light_start, rt.path_light_end) else {
        return 0.0;
    };
    if !now.is_finite() || now < start || now >= end {
        return 0.0;
    }
    let cap = rt.path_light_max_luma.clamp(0.01, PATH_LIGHT_MAX_LUM);
    let fade_in = ((now - start) / PATH_LIGHT_FADE_IN_SECS).clamp(0.0, 1.0);
    let fade_out = ((end - now) / PATH_LIGHT_FADE_OUT_SECS).clamp(0.0, 1.0);
    let s = |t: f64| t * t * (3.0 - 2.0 * t);
    let env = s(fade_in).min(s(fade_out)) as f32;
    (cap * env).clamp(0.0, PATH_LIGHT_MAX_LUM)
}
