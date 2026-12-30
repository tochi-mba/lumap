//! Endings and slow life for Timer, Countdown, Moon and Photo frame widgets
//! (`widgets-with-an-ending`).
//!
//! All endings stay calm and photosafe: at most one gentle swell well under 3 flashes a second,
//! capped below full white, and over within ten seconds.
//!
//! User toggles (**Celebrate at the end** and **Start the next one by itself**) are stored as
//! tokens in [`WidgetConfig::mode`] so existing show files stay unchanged (both default to on
//! when `mode` is empty).

use super::kinds::{pomodoro, Countdown, Pomodoro};
use lumap_core::project::WidgetConfig;
use std::f64::consts::TAU;

/// Seconds the Timer displays `"Done"` and names the next block before moving on.
pub const TIMER_DONE_SECS: f64 = 4.0;
/// Seconds the Countdown celebrates once its target moment arrives (strictly under 10 s).
pub const COUNTDOWN_CELEBRATE_SECS: f64 = 6.0;
/// Maximum brightness share of any ending glow (never full white).
pub const MAX_ENDING_PEAK: f32 = 0.85;
/// Period in seconds of the moon's subtle evening turn.
const MOON_TURN_PERIOD_SECS: f64 = 3600.0;

const NO_CELEBRATE: &str = "no_celebrate";
const NO_AUTO_NEXT: &str = "no_auto_next";

fn has_token(cfg: &WidgetConfig, token: &str) -> bool {
    cfg.mode
        .split(',')
        .map(str::trim)
        .any(|t| t.eq_ignore_ascii_case(token))
}

fn set_token(cfg: &mut WidgetConfig, token: &str, present: bool) {
    let mut parts: Vec<&str> = cfg
        .mode
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case(token))
        .collect();
    if present {
        parts.push(token);
    }
    cfg.mode = parts.join(",");
}

/// Whether **Celebrate at the end** is enabled for this widget (defaults to `true`).
#[must_use]
pub fn celebrate_enabled(cfg: &WidgetConfig) -> bool {
    !has_token(cfg, NO_CELEBRATE)
}

/// Sets **Celebrate at the end** on `cfg`, keeping `mode` empty when both defaults are on.
pub fn set_celebrate(cfg: &mut WidgetConfig, enabled: bool) {
    set_token(cfg, NO_CELEBRATE, !enabled);
}

/// Whether **Start the next one by itself** is enabled for a Timer (defaults to `true`).
#[must_use]
pub fn auto_next_enabled(cfg: &WidgetConfig) -> bool {
    !has_token(cfg, NO_AUTO_NEXT)
}

/// Sets **Start the next one by itself** on `cfg`, keeping `mode` empty when both defaults are on.
pub fn set_auto_next(cfg: &mut WidgetConfig, enabled: bool) {
    set_token(cfg, NO_AUTO_NEXT, !enabled);
}

/// What a Timer widget is showing right now.
#[derive(Debug, Clone, PartialEq)]
pub enum TimerMoment {
    /// Active focus or break block counting down.
    Running(Pomodoro),
    /// Block reached zero: shows `"Done"` (and names the next block if one will follow).
    Done {
        /// Plain-English description of what comes next (for example `"Break, 5 minutes"`),
        /// or `None` when a plain timer has stopped at zero.
        next_label: Option<String>,
        /// Progress `0.0..=1.0` through the soft closing moment.
        progress: f32,
    },
}

fn minutes_word(mins: u32) -> &'static str {
    if mins == 1 {
        "minute"
    } else {
        "minutes"
    }
}

/// Computes the Timer's current state after `run` active seconds (excluding pauses).
///
/// - A plain timer (`break_minutes == 0`) always stops at zero and never restarts by itself.
/// - With **Start the next one by itself** unchecked, a Pomodoro timer also stops after focus.
/// - Otherwise, each block finishes with a brief `"Done"` moment naming what comes next.
#[must_use]
pub fn timer_moment(cfg: &WidgetConfig, run: f64) -> TimerMoment {
    let (work, rest) = cfg.pomodoro_seconds();
    let run = run.max(0.0);
    let celebrate = celebrate_enabled(cfg);
    let hold = if celebrate { TIMER_DONE_SECS } else { 0.0 };

    if rest <= 0.0 {
        if run < work {
            return TimerMoment::Running(pomodoro(work, 0.0, run));
        }
        let progress = ((run - work) / TIMER_DONE_SECS).clamp(0.0, 1.0) as f32;
        return TimerMoment::Done {
            next_label: None,
            progress,
        };
    }

    if !auto_next_enabled(cfg) {
        if run < work {
            return TimerMoment::Running(pomodoro(work, 0.0, run));
        }
        let progress = ((run - work) / TIMER_DONE_SECS).clamp(0.0, 1.0) as f32;
        let next_label = format!(
            "Break, {} {}",
            cfg.break_minutes,
            minutes_word(cfg.break_minutes)
        );
        return TimerMoment::Done {
            next_label: Some(next_label),
            progress,
        };
    }

    let cycle = work + hold + rest + hold;
    let round = (run / cycle).floor() as u32 + 1;
    let pos = run.rem_euclid(cycle);
    if pos < work {
        let remaining = work - pos;
        TimerMoment::Running(Pomodoro {
            focus: true,
            remaining,
            share: (remaining / work) as f32,
            round,
        })
    } else if pos < work + hold {
        let progress = ((pos - work) / hold.max(1e-3)).clamp(0.0, 1.0) as f32;
        let next_label = format!(
            "Break, {} {}",
            cfg.break_minutes,
            minutes_word(cfg.break_minutes)
        );
        TimerMoment::Done {
            next_label: Some(next_label),
            progress,
        }
    } else if pos < work + hold + rest {
        let remaining = work + hold + rest - pos;
        TimerMoment::Running(Pomodoro {
            focus: false,
            remaining,
            share: (remaining / rest.max(1e-9)) as f32,
            round,
        })
    } else {
        let progress = ((pos - work - hold - rest) / hold.max(1e-3)).clamp(0.0, 1.0) as f32;
        let mins = cfg.minutes.max(1);
        let next_label = format!("Focus, {mins} {}", minutes_word(mins));
        TimerMoment::Done {
            next_label: Some(next_label),
            progress,
        }
    }
}

/// Counts up cleanly after a Countdown moment has passed, so it is never a dead zero.
#[must_use]
pub fn countdown_since_label(left: &Countdown) -> String {
    if left.days >= 1 {
        let unit = if left.days == 1 { "day" } else { "days" };
        format!("Since {} {unit} ago", left.days)
    } else if left.hours >= 1 {
        format!("Since {}h {:02}m ago", left.hours, left.minutes)
    } else if left.minutes >= 1 {
        format!("Since {}m {:02}s ago", left.minutes, left.seconds)
    } else {
        format!("Since {}s ago", left.seconds)
    }
}

/// Smooth single-swell brightness envelope `0.0..=MAX_ENDING_PEAK` for ending moments.
/// Rises once gently and fades back to zero (strictly under 3 flashes per second).
#[must_use]
pub fn gentle_envelope(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let raw = (x * 6.0).min(1.0) * (1.0 - x);
    (raw * MAX_ENDING_PEAK).min(MAX_ENDING_PEAK)
}

/// Slow evening rotation angle (radians, +/- 4 degrees) for subtle moon depth.
#[must_use]
pub fn moon_turn_angle(elapsed: f64) -> f32 {
    let t = if elapsed.is_finite() { elapsed } else { 0.0 };
    let max_rad = 4.0_f64.to_radians();
    (max_rad * (TAU * t / MOON_TURN_PERIOD_SECS).sin()) as f32
}

/// Gentle opposing drift offsets `(outgoing_dx_dy, incoming_dx_dy)` during a photo crossfade.
#[must_use]
pub fn photo_crossfade_drift(fade: f32, body_w: f32, body_h: f32) -> ((f32, f32), (f32, f32)) {
    let f = fade.clamp(0.0, 1.0);
    let pan_x = body_w * 0.02;
    let pan_y = body_h * 0.01;
    let out = (-pan_x * f, -pan_y * f);
    let inc = (pan_x * (1.0 - f), pan_y * (1.0 - f));
    (out, inc)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::WidgetKind;

    #[test]
    fn toggles_default_on_and_keep_mode_clean() {
        let mut cfg = WidgetConfig::preset(WidgetKind::TimerPomodoro);
        assert!(celebrate_enabled(&cfg));
        assert!(auto_next_enabled(&cfg));
        assert!(cfg.mode.is_empty());

        set_celebrate(&mut cfg, false);
        assert!(!celebrate_enabled(&cfg));
        assert!(auto_next_enabled(&cfg));

        set_auto_next(&mut cfg, false);
        assert!(!celebrate_enabled(&cfg));
        assert!(!auto_next_enabled(&cfg));

        set_celebrate(&mut cfg, true);
        set_auto_next(&mut cfg, true);
        assert!(celebrate_enabled(&cfg) && auto_next_enabled(&cfg));
        assert!(cfg.mode.is_empty());
    }

    #[test]
    fn pomodoro_shows_done_then_next_block_and_plain_timer_stops_at_zero() {
        let mut pom = WidgetConfig::preset(WidgetKind::TimerPomodoro);
        pom.minutes = 1;
        pom.break_minutes = 5;
        assert!(matches!(timer_moment(&pom, 30.0), TimerMoment::Running(p) if p.focus));
        assert_eq!(
            timer_moment(&pom, 61.0),
            TimerMoment::Done {
                next_label: Some("Break, 5 minutes".into()),
                progress: 0.25,
            }
        );
        assert!(matches!(timer_moment(&pom, 65.0), TimerMoment::Running(p) if !p.focus));
        assert_eq!(
            timer_moment(&pom, 64.0 + 300.0 + 2.0),
            TimerMoment::Done {
                next_label: Some("Focus, 1 minute".into()),
                progress: 0.5,
            }
        );

        let mut plain = pom.clone();
        plain.break_minutes = 0;
        assert_eq!(
            timer_moment(&plain, 600.0),
            TimerMoment::Done {
                next_label: None,
                progress: 1.0,
            }
        );
    }

    #[test]
    fn auto_next_off_holds_at_done_until_reset() {
        let mut pom = WidgetConfig::preset(WidgetKind::TimerPomodoro);
        pom.minutes = 1;
        pom.break_minutes = 5;
        set_auto_next(&mut pom, false);
        assert_eq!(
            timer_moment(&pom, 120.0),
            TimerMoment::Done {
                next_label: Some("Break, 5 minutes".into()),
                progress: 1.0,
            }
        );
    }

    #[test]
    fn countdown_past_counts_up_with_since_label() {
        let secs = Countdown {
            days: 0,
            hours: 0,
            minutes: 0,
            seconds: 12,
            past: true,
            today: true,
        };
        assert_eq!(countdown_since_label(&secs), "Since 12s ago");
        let days = Countdown {
            days: 2,
            hours: 3,
            minutes: 0,
            seconds: 0,
            past: true,
            today: false,
        };
        assert_eq!(countdown_since_label(&days), "Since 2 days ago");
    }

    #[test]
    fn moon_turn_and_photo_drift_move_smoothly() {
        let a0 = moon_turn_angle(0.0);
        let a1 = moon_turn_angle(900.0);
        assert!(a1 > a0 && a1.abs() <= 4.1_f32.to_radians());

        let (o0, i0) = photo_crossfade_drift(0.0, 400.0, 300.0);
        let (o1, i1) = photo_crossfade_drift(1.0, 400.0, 300.0);
        assert!((o0.0 - 0.0).abs() < 1e-6 && (i1.0 - 0.0).abs() < 1e-6);
        assert!(o1.0 < 0.0 && i0.0 > 0.0);
    }

    #[test]
    fn ending_envelope_is_under_ten_seconds_below_white_and_flash_safe() {
        const { assert!(TIMER_DONE_SECS <= 10.0 && COUNTDOWN_CELEBRATE_SECS <= 10.0) };
        let mut prev = 0.0_f32;
        let mut rises = 0_u32;
        let mut rising = false;
        let steps = 300;
        for i in 0..=steps {
            let x = i as f32 / steps as f32;
            let v = gentle_envelope(x);
            assert!((0.0..=MAX_ENDING_PEAK).contains(&v), "x={x} v={v}");
            assert!(v < 1.0, "never full white");
            if v > prev + 1e-4 {
                if !rising {
                    rises += 1;
                    rising = true;
                }
            } else if v < prev - 1e-4 {
                rising = false;
            }
            prev = v;
        }
        assert_eq!(rises, 1, "at most one gentle swell");
    }

    fn mean_luma(frame: &crate::Frame) -> f32 {
        let mut sum = 0.0_f64;
        let px = frame.rgba.chunks_exact(4);
        let n = px.len().max(1) as f64;
        for p in px {
            let a = f64::from(p[3]) / 255.0;
            let l =
                (0.2126 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.0722 * f64::from(p[2]))
                    / 255.0;
            sum += l * a;
        }
        (sum / n) as f32
    }

    fn count_flash_reversals(lumas: &[f32]) -> u32 {
        let mut reversals = 0_u32;
        let mut last_dir = 0_i8;
        let mut anchor = lumas.first().copied().unwrap_or(0.0);
        for &l in lumas.iter().skip(1) {
            let delta = l - anchor;
            if delta.abs() >= 0.05 {
                let dir = if delta > 0.0 { 1 } else { -1 };
                if last_dir != 0 && dir != last_dir {
                    reversals += 1;
                }
                last_dir = dir;
                anchor = l;
            }
        }
        reversals
    }

    #[test]
    fn rendered_timer_and_countdown_moments_are_calm_and_reset_ends_done() {
        use crate::widget::{
            compose, motion::Motion, peak_of, stage::Stage, Around, WidgetLive, WidgetSource,
            WidgetTime,
        };
        use crate::FrameSource;
        use lumap_core::project::SourceKind;

        let font = crate::banner::font();
        let live = WidgetLive::default();

        // Timer Done moment rendered across 4 seconds: never white, < 3 flashes/s.
        let mut timer = WidgetConfig::preset(WidgetKind::TimerPomodoro);
        timer.minutes = 1;
        timer.break_minutes = 5;
        let mut motion = Motion::default();
        let mut lumas = Vec::new();
        for step in 0..=20 {
            let t = f64::from(step) * 0.2;
            let time = WidgetTime {
                elapsed: t,
                timer: 60.0 + t,
                ..WidgetTime::sample()
            };
            let around = Around {
                time: &time,
                light: None,
                font: font.as_ref(),
                live: &live,
            };
            let scene = compose(&timer, (224, 144), &around, &mut motion);
            let frame =
                Stage::default().paint(scene, (224, 144), font.as_ref(), peak_of(&timer), (0, 0));
            let l = mean_luma(&frame);
            assert!(l < 0.5, "timer Done frame filled too bright: {l}");
            lumas.push(l);
        }
        assert!(count_flash_reversals(&lumas) <= 2);

        // Countdown arrival celebration across 6 seconds: never white, < 3 flashes/s.
        let mut cd = WidgetConfig::preset(WidgetKind::Countdown);
        cd.target_date = "2026-06-09 21:00".into();
        let mut cd_motion = Motion::default();
        let mut cd_lumas = Vec::new();
        for step in 0..=24 {
            let dt = f64::from(step) * 0.25 - 0.5;
            let time = WidgetTime {
                elapsed: 10.0 + f64::from(step) * 0.25,
                unix: WidgetTime::sample().unix + dt.floor() as i64,
                ..WidgetTime::sample()
            };
            let around = Around {
                time: &time,
                light: None,
                font: font.as_ref(),
                live: &live,
            };
            let scene = compose(&cd, (224, 144), &around, &mut cd_motion);
            let frame =
                Stage::default().paint(scene, (224, 144), font.as_ref(), peak_of(&cd), (0, 0));
            let l = mean_luma(&frame);
            assert!(l < 0.5, "countdown celebration filled too bright: {l}");
            cd_lumas.push(l);
        }
        assert!(count_flash_reversals(&cd_lumas) <= 2);

        // Reset during a Done moment ends it immediately.
        let mut src = WidgetSource::new(timer.clone());
        let _ = src.frame(0.0);
        let _ = src.frame(60.0);
        let _ = src.frame(61.0);
        assert!(matches!(
            timer_moment(&timer, src.timer()),
            TimerMoment::Done { .. }
        ));
        timer.reset += 1;
        src.configure(&SourceKind::Widget(timer.clone()));
        assert!(src.timer().abs() < 1e-9);
        assert!(matches!(
            timer_moment(&timer, src.timer()),
            TimerMoment::Running(_)
        ));
    }
}
