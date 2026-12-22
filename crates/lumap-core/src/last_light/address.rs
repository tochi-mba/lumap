//! `/ambient/last_light/...`: the settings of Last Light as live values, for OSC, a controller
//! and undo.

use super::{Bedtime, ClockTime, LastLightConfig, MAX_NIGHT_GLOW_PCT};
use super::{MAX_TAKES_MINUTES, MIN_TAKES_MINUTES};
use crate::params::ParamValue;
use crate::project::Project;

fn minutes(t: ClockTime) -> ParamValue {
    ParamValue::Number((t.decimal_hour() * 60.0).round())
}

fn clock(minutes: f64) -> ClockTime {
    let m = minutes.round().clamp(0.0, 1439.0) as u32;
    ClockTime::new((m / 60) as u8, (m % 60) as u8)
}

/// Reads `/ambient/last_light/<what>`; `None` for no such address, and for `wake` while it is
/// off.
pub(crate) fn param(project: &Project, what: &str) -> Option<ParamValue> {
    let cfg = LastLightConfig::from_project_extra(project);
    match what {
        "bedtime" => Some(minutes(match cfg.bedtime {
            Bedtime::Clock(t) => t,
            Bedtime::RealSunset => ClockTime::default(),
        })),
        "real_sunset" => Some(ParamValue::Bool(cfg.bedtime == Bedtime::RealSunset)),
        "takes" => Some(ParamValue::Number(f64::from(cfg.takes_minutes))),
        "glow" => Some(ParamValue::Number(f64::from(cfg.night_glow_pct))),
        "wake" => cfg.wake_me.map(minutes),
        _ => None,
    }
}

/// Writes `/ambient/last_light/<what>`. `None`: no such address. `Some(false)`: a value of the
/// wrong type.
pub(crate) fn apply(project: &mut Project, what: &str, value: &ParamValue) -> Option<bool> {
    let mut cfg = LastLightConfig::from_project_extra(project);
    let number = value.as_f64().filter(|v| v.is_finite());
    match what {
        "bedtime" => match number {
            Some(m) => cfg.bedtime = Bedtime::Clock(clock(m)),
            None => return Some(false),
        },
        "real_sunset" => match (value.as_bool(), cfg.bedtime) {
            (Some(true), _) => cfg.bedtime = Bedtime::RealSunset,
            (Some(false), Bedtime::RealSunset) => cfg.bedtime = Bedtime::default(),
            (Some(false), Bedtime::Clock(_)) => {}
            (None, _) => return Some(false),
        },
        "takes" => match number {
            Some(m) => {
                let (least, most) = (f64::from(MIN_TAKES_MINUTES), f64::from(MAX_TAKES_MINUTES));
                cfg.takes_minutes = m.round().clamp(least, most) as u32;
            }
            None => return Some(false),
        },
        "glow" => match number {
            Some(pct) => cfg.night_glow_pct = pct.clamp(0.0, f64::from(MAX_NIGHT_GLOW_PCT)) as f32,
            None => return Some(false),
        },
        "wake" => cfg.wake_me = number.map(clock),
        _ => return None,
    }
    cfg.save_to_project_extra(project);
    Some(true)
}
