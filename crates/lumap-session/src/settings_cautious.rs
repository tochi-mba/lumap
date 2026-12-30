//! A setting that was written but cannot be read takes the cautious side, not lumap's default.
//!
//! Three cases are kept apart:
//! - a key that is missing (the file is older than the setting) takes the documented default;
//! - a key that is there but cannot be read is dropped by [`super::salvage`], and each one
//!   named in [`CAUTIONS`] is then set to its cautious choice;
//! - a whole file that cannot be read starts from [`super::Settings::cautious`]: lumap's own
//!   settings with every caution applied.
//!
//! The cautious choice for the network is closed, for the updater to say a newer version
//! exists and fetch nothing unasked, for recording off (shows
//! are not recorded unless asked), for the camera the dot shown, for the assistant off, asking
//! before every call, with the lowest limits the settings offer, and today's Claude spending
//! stopped until midnight (lumap cannot say how much was spent). Cameras stay off if
//! `camera_off` or the whole file cannot be read. Closing during a show asks.

use super::{RecordPolicy, Settings};

/// The lowest session limit the Claude settings offer, in US dollars.
pub const CAUTIOUS_BUDGET_USD: f64 = 0.10;

/// The lowest daily limit the companion settings offer, in US dollars.
pub const CAUTIOUS_DAY_LIMIT_USD: f64 = 0.05;

/// The settings that have a cautious side, by dotted name, in the order they are applied (the
/// daily limits come before the spending of the day, which is set to them).
pub const CAUTIONS: [&str; 22] = [
    "osc_lan",
    "osc_port",
    "osc_feedback",
    "remote_port",
    "allow_close_during_show",
    "update.mode",
    "record_policy",
    "record_cameras",
    "record_flash",
    "camera_dot",
    "camera_off",
    "prove_camera",
    "beam_dimming_acknowledged",
    "assistant.enabled",
    "assistant.allow_photos",
    "assistant.auto_approve_read_only",
    "assistant.companion_use_full_model",
    "assistant.max_budget_usd",
    "assistant.companion_day_limit_usd",
    "assistant.copilot_day_limit_usd",
    "assistant.today_cost_usd",
    "assistant.copilot_today_cost_usd",
];

/// Sets the setting called `name` (one of [`CAUTIONS`], or `assistant.today_day`) to its
/// cautious choice. `today` is the local day the spending stop lasts for.
fn apply(settings: &mut Settings, name: &str, today: u64) {
    match name {
        // An unreadable port keeps lumap's own, on this computer only.
        "osc_lan" | "osc_port" => settings.osc_lan = false,
        "osc_feedback" => settings.osc_feedback.clear(),
        "remote_port" => settings.remote_port = 0,
        "allow_close_during_show" => settings.allow_close_during_show = false,
        // Say a newer version exists, never fetch it unasked: off would be written back and
        // stop every later offer after one status line.
        "update.mode" => settings.update.mode = crate::update::flow::Mode::Notify,
        "record_policy" => settings.record_policy = RecordPolicy::Off,
        "record_cameras" => settings.record_cameras.clear(),
        "record_flash" => settings.record_flash = false,
        "camera_dot" => settings.camera_dot = true,
        "camera_off" => settings.camera_off = true,
        "prove_camera" => settings.prove_camera = true,
        "beam_dimming_acknowledged" => settings.beam_dimming_acknowledged = false,
        "assistant.enabled" => settings.assistant.enabled = false,
        "assistant.allow_photos" => settings.assistant.allow_photos = false,
        "assistant.auto_approve_read_only" => settings.assistant.auto_approve_read_only = false,
        "assistant.companion_use_full_model" => {
            settings.assistant.companion_use_full_model = false;
        }
        "assistant.max_budget_usd" => settings.assistant.max_budget_usd = CAUTIOUS_BUDGET_USD,
        "assistant.companion_day_limit_usd" => {
            settings.assistant.companion_day_limit_usd = CAUTIOUS_DAY_LIMIT_USD;
        }
        "assistant.copilot_day_limit_usd" => {
            settings.assistant.copilot_day_limit_usd = CAUTIOUS_DAY_LIMIT_USD;
        }
        "assistant.today_cost_usd" | "assistant.today_day" => {
            // Today counts as spent up to the daily limit, so nothing more is spent before
            // midnight. A limit of nothing is the person's own choice of no daily limit.
            let limit = settings.assistant.companion_day_limit_usd;
            settings.assistant.today_day = today;
            settings.assistant.today_cost_usd = if limit.is_finite() && limit > 0.0 {
                limit
            } else {
                0.0
            };
            if name == "assistant.today_day" {
                let copilot_limit = settings.assistant.copilot_day_limit_usd;
                if !copilot_limit.is_finite() || copilot_limit < 0.0 {
                    settings.assistant.copilot_day_limit_usd = CAUTIOUS_DAY_LIMIT_USD;
                    settings.assistant.copilot_today_cost_usd = CAUTIOUS_DAY_LIMIT_USD;
                } else if copilot_limit > 0.0 {
                    settings.assistant.copilot_today_cost_usd = copilot_limit;
                } else {
                    settings.assistant.copilot_today_cost_usd = 0.0;
                }
            }
        }
        "assistant.copilot_today_cost_usd" => {
            // Today counts as spent up to the Co-Pilot daily limit, so nothing more is spent
            // before midnight. Only an exact 0.0 is the person's own choice of no daily limit.
            let limit = settings.assistant.copilot_day_limit_usd;
            settings.assistant.today_day = today;
            if !limit.is_finite() || limit < 0.0 {
                settings.assistant.copilot_day_limit_usd = CAUTIOUS_DAY_LIMIT_USD;
                settings.assistant.copilot_today_cost_usd = CAUTIOUS_DAY_LIMIT_USD;
            } else if limit > 0.0 {
                settings.assistant.copilot_today_cost_usd = limit;
            } else {
                settings.assistant.copilot_today_cost_usd = 0.0;
            }
        }
        _ => {}
    }
}

/// Whether the dropped key `dropped` takes the setting `name` with it (it is the setting or a
/// table holding it). A dropped entry of a list, `recent[2]`, takes nothing else.
fn covers(dropped: &str, name: &str) -> bool {
    dropped == name
        || name
            .strip_prefix(dropped)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// Sets every setting `dropped` takes with it to its cautious choice, and says which ones were
/// (by dotted name, the order of [`CAUTIONS`]).
pub fn after_dropping(settings: &mut Settings, dropped: &[String], today: u64) -> Vec<String> {
    let mut set = Vec::new();
    for name in CAUTIONS {
        // The spending of the day is two keys; either one lost loses the count.
        let also = (name == "assistant.today_cost_usd").then_some("assistant.today_day");
        for each in std::iter::once(name).chain(also) {
            if dropped.iter().any(|d| covers(d, each)) {
                apply(settings, each, today);
                set.push(each.to_string());
            }
        }
    }
    set
}

/// Every caution applied to `settings`.
pub fn all(settings: &mut Settings, today: u64) {
    for name in CAUTIONS {
        apply(settings, name, today);
    }
}

/// What the cautious start means, in a sentence for the status line.
pub const WHOLE_FILE_SAYS: &str = "Recording, the phone remote and the AI assistant are off, and \
                                   updates are only offered, until you change them in Settings.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_dropped_whole_takes_its_keys_and_a_list_entry_takes_nothing() {
        assert!(covers("assistant", "assistant.enabled"));
        assert!(covers("update.mode", "update.mode"));
        assert!(!covers("update.mode", "update"));
        assert!(!covers("assist", "assistant.enabled"));
        assert!(!covers("record_cameras[1]", "record_cameras"));
    }

    #[test]
    fn every_caution_changes_or_keeps_the_cautious_side() {
        let mut s = Settings {
            osc_lan: true,
            remote_port: 8123,
            allow_close_during_show: true,
            camera_dot: false,
            record_policy: RecordPolicy::EveryLiveShow,
            ..Settings::default()
        };
        s.assistant.auto_approve_read_only = true;
        all(&mut s, 20_000);
        assert!(!s.osc_lan);
        assert_eq!(s.remote_port, 0);
        assert!(!s.allow_close_during_show);
        assert!(s.camera_dot);
        assert!(s.camera_off);
        assert_eq!(s.record_policy, RecordPolicy::Off);
        assert_eq!(s.update.mode, crate::update::flow::Mode::Notify);
        assert!(!s.assistant.enabled);
        assert!(!s.assistant.auto_approve_read_only);
        assert_eq!(s.assistant.today_day, 20_000);
        assert!((s.assistant.today_cost_usd - CAUTIOUS_DAY_LIMIT_USD).abs() < 1e-12);
        assert!((s.assistant.copilot_day_limit_usd - CAUTIOUS_DAY_LIMIT_USD).abs() < 1e-12);
        assert!((s.assistant.copilot_today_cost_usd - CAUTIOUS_DAY_LIMIT_USD).abs() < 1e-12);
    }

    #[test]
    fn dropped_copilot_limit_or_spend_fails_closed() {
        let mut s = Settings::default();
        s.assistant.copilot_day_limit_usd = 3.0;
        s.assistant.copilot_today_cost_usd = 0.0;
        let dropped = after_dropping(&mut s, &["assistant.copilot_today_cost_usd".into()], 20_100);
        assert_eq!(
            dropped,
            vec!["assistant.copilot_today_cost_usd".to_string()]
        );
        assert_eq!(s.assistant.today_day, 20_100);
        assert!((s.assistant.copilot_today_cost_usd - 3.0).abs() < 1e-12);

        let mut s = Settings::default();
        s.assistant.copilot_day_limit_usd = 5.0;
        let dropped = after_dropping(&mut s, &["assistant.copilot_day_limit_usd".into()], 20_100);
        assert_eq!(dropped, vec!["assistant.copilot_day_limit_usd".to_string()]);
        assert!((s.assistant.copilot_day_limit_usd - CAUTIOUS_DAY_LIMIT_USD).abs() < 1e-12);

        let mut s = Settings::default();
        s.assistant.copilot_day_limit_usd = 4.0;
        s.assistant.copilot_today_cost_usd = 0.1;
        let dropped = after_dropping(&mut s, &["assistant.today_day".into()], 20_101);
        assert_eq!(dropped, vec!["assistant.today_day".to_string()]);
        assert_eq!(s.assistant.today_day, 20_101);
        assert!((s.assistant.copilot_today_cost_usd - 4.0).abs() < 1e-12);
    }
}
