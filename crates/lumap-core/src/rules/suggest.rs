//! Plain-sentence automation suggestions filtered by what the room can currently do.
//!
//! Each suggestion is a single everyday sentence with one or two blanks to pick from,
//! optionally paired with *"And when does it end?"* (already defaulted) when the action lasts.
//! At most four ready cards are featured at the top; the rest sit under *More ideas*, each
//! clearly stating what this room currently lacks.

use super::presets::PresetNeed;
use super::remap::RuleTargets;
use super::{Notification, Rule, RuleAction, RuleEnd, RuleTrigger};
use crate::project::{Project, SourceKind};
use crate::sun::{format_hour, part_hours, SunTimes};

#[path = "suggest_cards.rs"]
mod cards;

/// Maximum number of featured suggestion cards shown above *More ideas*.
pub const MAX_FEATURED_CARDS: usize = 4;

/// Prompt shown beneath a suggestion card when its chosen action lasts.
pub const END_QUESTION: &str = "And when does it end?";

/// What this room and computer can currently do, used to choose the top four automation cards
/// and explain what any remaining idea lacks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct RoomCapabilities {
    /// A camera is set up or reporting movement.
    pub has_camera: bool,
    /// At least one camera motion zone is drawn.
    pub has_camera_zones: bool,
    /// A laptop or linked phone battery reading is available.
    pub has_battery: bool,
    /// Wi-Fi status can be read on this computer.
    pub has_wifi: bool,
    /// A game controller is connected or assigned a role.
    pub has_controller: bool,
    /// At least one mapped wall surface exists in the show.
    pub has_surfaces: bool,
    /// At least one show cue exists.
    pub has_cues: bool,
    /// At least one ambient piece exists in the scene.
    pub has_ambient_pieces: bool,
    /// A room pet is present in the show.
    pub has_pet: bool,
    /// Music playback or a soundtrack is available.
    pub has_music: bool,
    /// At least one outbound smart home target or webhook is configured.
    pub has_smart_home: bool,
    /// Phone remote or inbound webhook support is active or configured.
    pub has_remote: bool,
}

impl RoomCapabilities {
    /// Derives project-level capabilities from `project` (callers in `lumap-session` enrich
    /// this with live hardware such as connected cameras, batteries, and controllers).
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        Self {
            has_camera: !project.camera.all_slots().is_empty()
                || !project.camera.zones.is_empty()
                || project.ambient.presence.enabled,
            has_camera_zones: !project.camera.zones.is_empty(),
            has_battery: false,
            has_wifi: false,
            has_controller: !project.game.controller_roles.is_empty(),
            has_surfaces: !project.surfaces.is_empty(),
            has_cues: !project.cues.is_empty(),
            has_ambient_pieces: !project.ambient.pieces.is_empty(),
            has_pet: project
                .sources
                .iter()
                .any(|s| matches!(s.kind, SourceKind::Pet(_))),
            has_music: !project.soundtrack.tracks.is_empty() || project.outside_music,
            has_smart_home: !project.smart_home.targets.is_empty(),
            has_remote: !project.smart_home.inbound_hooks.is_empty(),
        }
    }

    /// True when `need` is satisfied by this room.
    #[must_use]
    pub const fn satisfies(&self, need: PresetNeed) -> bool {
        match need {
            PresetNeed::Camera => self.has_camera,
            PresetNeed::CameraZone => self.has_camera_zones,
            PresetNeed::Battery => self.has_battery,
            PresetNeed::Wifi => self.has_wifi,
            PresetNeed::Controller => self.has_controller,
            PresetNeed::Surface => self.has_surfaces,
            PresetNeed::Cue => self.has_cues,
            PresetNeed::Music => self.has_music,
            PresetNeed::SmartHome => self.has_smart_home,
        }
    }

    /// Plain-English list of missing requirements among `needs`.
    #[must_use]
    pub fn missing_for(&self, needs: &[PresetNeed]) -> Vec<String> {
        needs
            .iter()
            .filter(|n| !self.satisfies(**n))
            .map(|n| n.lacking_label().to_string())
            .collect()
    }
}

/// What one blank option contributes to the resulting [`Rule`].
#[derive(Debug, Clone, PartialEq)]
pub enum BlankPayload {
    /// Sets the rule's trigger and cooldown.
    Trigger {
        /// Trigger (`WHEN`).
        trigger: RuleTrigger,
        /// Cooldown in seconds.
        cooldown_seconds: f64,
    },
    /// Sets the rule's action list (`THEN DO`).
    Actions(Vec<RuleAction>),
}

/// One selectable choice inside a sentence blank.
#[derive(Debug, Clone, PartialEq)]
pub struct BlankOption {
    /// Plain-English phrase placed inside the sentence.
    pub label: String,
    /// Rule payload selected by this phrase.
    pub payload: BlankPayload,
}

/// One inline dropdown blank in a plain-sentence card.
#[derive(Debug, Clone, PartialEq)]
pub struct BlankSpec {
    /// Accessible role label for this blank (e.g. `"When"`, `"What happens"`).
    pub accessible_label: String,
    /// Selectable choices (at least one; index 0 is the default).
    pub options: Vec<BlankOption>,
}

/// One choice for *"And when does it end?"* on a lasting automation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndChoice {
    /// Plain-English answer (e.g. `"At sunrise"`).
    pub label: String,
    /// End policy applied when this choice is active.
    pub end: RuleEnd,
}

/// A plain-sentence automation card with 1 or 2 blanks and optional ending choice.
#[derive(Debug, Clone, PartialEq)]
pub struct SuggestionCard {
    /// Stable card identifier.
    pub id: String,
    /// Static text pieces surrounding the blanks (`segments.len() == blanks.len() + 1`).
    pub segments: Vec<String>,
    /// One or two inline blanks to pick from.
    pub blanks: Vec<BlankSpec>,
    /// Base trigger when a card only customizes actions via its single blank.
    pub base_trigger: Option<(RuleTrigger, f64)>,
    /// Base actions when a card only customizes the trigger via its single blank.
    pub base_actions: Option<Vec<RuleAction>>,
    /// Default end-policy options offered when the chosen action lasts.
    pub end_choices: Vec<EndChoice>,
    /// Missing room features (`empty` when ready right now).
    pub missing: Vec<String>,
}

impl SuggestionCard {
    /// True when this room has everything needed to run the automation now.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        self.missing.is_empty()
    }

    /// Plain-English summary of what this room lacks (e.g. `"Needs a camera"`), or `None` if ready.
    #[must_use]
    pub fn missing_reason(&self) -> Option<String> {
        match self.missing.len() {
            0 => None,
            1 => Some(format!("Needs {}", self.missing[0])),
            _ => {
                let last = &self.missing[self.missing.len() - 1];
                let head = &self.missing[..self.missing.len() - 1];
                Some(format!("Needs {} and {last}", head.join(", ")))
            }
        }
    }

    /// Clamped option indices for `selected`.
    #[must_use]
    pub fn normalized_selected(&self, selected: &[usize]) -> Vec<usize> {
        self.blanks
            .iter()
            .enumerate()
            .map(|(i, blank)| {
                let idx = selected.get(i).copied().unwrap_or(0);
                if blank.options.is_empty() {
                    0
                } else {
                    idx.min(blank.options.len() - 1)
                }
            })
            .collect()
    }

    /// Plain-English sentence with the selected blanks filled in.
    #[must_use]
    pub fn sentence(&self, selected: &[usize]) -> String {
        let picks = self.normalized_selected(selected);
        let mut out = String::new();
        for (i, seg) in self.segments.iter().enumerate() {
            out.push_str(seg);
            if let Some(blank) = self.blanks.get(i) {
                if let Some(opt) = blank.options.get(picks[i]) {
                    out.push_str(&opt.label);
                }
            }
        }
        out
    }

    /// Resolved actions for `selected`.
    #[must_use]
    pub fn current_actions(&self, selected: &[usize]) -> Vec<RuleAction> {
        let picks = self.normalized_selected(selected);
        for (i, blank) in self.blanks.iter().enumerate() {
            if let Some(opt) = blank.options.get(picks[i]) {
                if let BlankPayload::Actions(actions) = &opt.payload {
                    return actions.clone();
                }
            }
        }
        self.base_actions.clone().unwrap_or_default()
    }

    /// True when the currently selected actions change persistent state and should ask
    /// *"And when does it end?"*.
    #[must_use]
    pub fn action_lasts(&self, selected: &[usize]) -> bool {
        !self.end_choices.is_empty() && self.current_actions(selected).iter().any(action_is_lasting)
    }

    /// Clamped end-choice index, defaulting to `0`.
    #[must_use]
    pub fn normalized_end(&self, selected_end: usize) -> usize {
        if self.end_choices.is_empty() {
            0
        } else {
            selected_end.min(self.end_choices.len() - 1)
        }
    }

    /// Builds a ready-to-run [`Rule`] from the current blank and ending choices, fitted to `targets`.
    #[must_use]
    pub fn build_rule(
        &self,
        selected: &[usize],
        selected_end: usize,
        targets: &RuleTargets,
    ) -> Rule {
        let picks = self.normalized_selected(selected);
        if self.id == crate::bedside_dock::NIGHT_STANDUP_PRESET_ID {
            let zone = self
                .blanks
                .first()
                .and_then(|b| b.options.get(picks[0]))
                .and_then(|opt| match &opt.payload {
                    BlankPayload::Trigger {
                        trigger: RuleTrigger::CameraZone { zone },
                        ..
                    } => Some(zone.as_str()),
                    _ => None,
                });
            let mut rule = crate::bedside_dock::night_standup_path_light_preset(zone).rule;
            let _ = rule.fit_to(targets);
            return rule;
        }
        let (mut trigger, mut cooldown) = self
            .base_trigger
            .clone()
            .unwrap_or((RuleTrigger::WifiLost, 60.0));
        let mut actions = self.base_actions.clone().unwrap_or_default();

        for (i, blank) in self.blanks.iter().enumerate() {
            if let Some(opt) = blank.options.get(picks[i]) {
                match &opt.payload {
                    BlankPayload::Trigger {
                        trigger: t,
                        cooldown_seconds,
                    } => {
                        trigger = t.clone();
                        cooldown = *cooldown_seconds;
                    }
                    BlankPayload::Actions(a) => actions.clone_from(a),
                }
            }
        }

        let mut rule = Rule {
            id: self.id.clone(),
            name: self.sentence(&picks),
            enabled: true,
            trigger,
            conditions: Vec::new(),
            run_during_show: false,
            actions,
            cooldown_seconds: cooldown,
        };
        if self.action_lasts(&picks) {
            let end_idx = self.normalized_end(selected_end);
            if let Some(choice) = self.end_choices.get(end_idx) {
                rule.set_end_policy(choice.end.clone());
            }
        }
        let _ = rule.fit_to(targets);
        rule
    }
}

/// Top featured cards (at most 4) plus the remaining ideas for *More ideas*.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestions {
    /// At most four ready-to-use plain-sentence cards suited to this room right now.
    pub featured: Vec<SuggestionCard>,
    /// Remaining cards (either lacking something in this room, or ready beyond the top four).
    pub more_ideas: Vec<SuggestionCard>,
}

const fn action_is_lasting(action: &RuleAction) -> bool {
    matches!(
        action,
        RuleAction::Blackout { .. }
            | RuleAction::ShowSurface { .. }
            | RuleAction::AmbientPieceVisible { .. }
            | RuleAction::LampMode { .. }
            | RuleAction::Ambient { .. }
            | RuleAction::AmbientPreset { .. }
            | RuleAction::StylePack { .. }
    )
}

pub(super) fn trig_opt(label: &str, trigger: RuleTrigger, cooldown_seconds: f64) -> BlankOption {
    BlankOption {
        label: label.to_string(),
        payload: BlankPayload::Trigger {
            trigger,
            cooldown_seconds,
        },
    }
}

pub(super) fn act_opt(label: &str, actions: Vec<RuleAction>) -> BlankOption {
    BlankOption {
        label: label.to_string(),
        payload: BlankPayload::Actions(actions),
    }
}

pub(super) fn end_choice(label: &str, end: RuleEnd) -> EndChoice {
    EndChoice {
        label: label.to_string(),
        end,
    }
}

/// Builds the filtered top-4 suggestions and *More ideas* for `project` and `caps`.
#[must_use]
pub fn suggest_for_room(project: &Project, caps: &RoomCapabilities) -> Suggestions {
    let targets = RuleTargets::of(project);
    let all = cards::all_cards(caps, &targets);
    let mut featured = Vec::new();
    let mut more_ideas = Vec::new();
    for card in all {
        if card.is_ready() && featured.len() < MAX_FEATURED_CARDS {
            featured.push(card);
        } else {
            more_ideas.push(card);
        }
    }
    Suggestions {
        featured,
        more_ideas,
    }
}

/// Explains in plain English what `rule` will do and when it is expected to run next.
#[must_use]
pub fn describe_kept_rule(rule: &Rule, now_hour: f64, today_sun: Option<SunTimes>) -> String {
    let what = if rule.name.trim().is_empty() {
        rule.trigger.summary()
    } else {
        rule.name.trim().to_string()
    };
    let end = match rule.end_policy() {
        RuleEnd::Never => String::new(),
        _ => format!(" ({})", rule.end_summary().to_ascii_lowercase()),
    };
    let next = next_moment(&rule.trigger, now_hour, today_sun);
    format!("Kept: {what}{end}. Next: {next}")
}

fn next_moment(trigger: &RuleTrigger, now_hour: f64, today_sun: Option<SunTimes>) -> String {
    let h = now_hour.rem_euclid(24.0);
    match trigger {
        RuleTrigger::SunEvent { event } => {
            let is_rise = event.trim().eq_ignore_ascii_case("sunrise");
            let target = if is_rise {
                today_sun.map_or(7.0, |s| s.sunrise)
            } else {
                today_sun.map_or(18.0, |s| s.sunset)
            };
            let day = if h < target { "today" } else { "tomorrow" };
            format!("{day} at {}.", format_hour(target))
        }
        RuleTrigger::DayPart { part } => {
            let target = today_sun
                .map(crate::sun::day_parts_for_sun)
                .and_then(|parts| part_hours(&parts, part))
                .or_else(|| crate::project::day_part(part).map(|p| p.hours))
                .map_or(18.0, |hrs| hrs.from);
            let day = if h < target { "today" } else { "tomorrow" };
            format!("{day} at {}.", format_hour(target))
        }
        RuleTrigger::Schedule {
            weekday,
            hour,
            minute,
        } => {
            let target = f64::from(*hour) + f64::from(*minute) / 60.0;
            if let Some(day) = weekday.as_deref().filter(|s| !s.trim().is_empty()) {
                format!("{day} at {hour:02}:{minute:02}.")
            } else {
                let day = if h < target { "today" } else { "tomorrow" };
                format!("{day} at {hour:02}:{minute:02}.")
            }
        }
        RuleTrigger::Notification { .. } => "whenever a matching alert arrives.".into(),
        RuleTrigger::RoomActive => "the next time someone comes into the room.".into(),
        RuleTrigger::RoomEmpty { minutes } => {
            format!("after the room stays quiet for {minutes} minutes.")
        }
        RuleTrigger::BatteryLow { threshold_pct } => {
            format!("when the battery drops to {threshold_pct} % off the charger.")
        }
        RuleTrigger::GamepadButton { .. } => {
            "the next time you press that button on the controller.".into()
        }
        RuleTrigger::CameraZone { zone } => {
            if zone.trim().is_empty() {
                "when someone walks into a camera zone.".into()
            } else {
                format!("when someone walks into {zone}.")
            }
        }
        RuleTrigger::MusicChanged { .. } => "the next time the music changes.".into(),
        RuleTrigger::WifiLost => "if Wi-Fi disconnects.".into(),
        RuleTrigger::CueGo { .. } => "when a cue starts.".into(),
        RuleTrigger::AmbientChanged { on: true } => "when the ambient scene turns on.".into(),
        RuleTrigger::AmbientChanged { on: false } => "when the ambient scene turns off.".into(),
        RuleTrigger::HandGesture { .. } => "when the camera sees that hand gesture.".into(),
        RuleTrigger::ProjectorMoved => "if the projector shifts out of alignment.".into(),
        RuleTrigger::Presence { .. } => "when the room's presence state changes.".into(),
        RuleTrigger::GamepadShake => "when the controller is shaken.".into(),
        RuleTrigger::InboundHook { .. } => "when an external hook calls lumap.".into(),
    }
}

/// Formats a trial notice without technical jargon (`""` uses `"notice"` internally).
#[must_use]
pub fn sample_notification_for(rule: &Rule) -> Option<Notification> {
    if let RuleTrigger::Notification { topic } = &rule.trigger {
        let t = if topic.trim().is_empty() || topic.trim() == "*" {
            "notice"
        } else {
            topic.trim()
        };
        return Some(Notification::new(t, &rule.name, "Tried from Automations"));
    }
    None
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;
    use crate::rules::RuleEndEvent;

    #[test]
    fn no_camera_or_battery_filters_out_those_cards_and_keeps_at_most_four() {
        let project = demo_project();
        let caps = RoomCapabilities::from_project(&project);
        assert!(!caps.has_camera);
        assert!(!caps.has_battery);
        let sug = suggest_for_room(&project, &caps);
        assert!(sug.featured.len() <= MAX_FEATURED_CARDS);
        assert!(!sug.featured.is_empty());
        assert_eq!(sug.featured[0].id, "sun_evening");
        assert_eq!(
            sug.featured[0].sentence(&[0, 0]),
            "When the sun sets, put up the evening scene"
        );
        assert!(!sug.featured.iter().any(|c| c.id == "welcome_back"));
        assert!(!sug.featured.iter().any(|c| c.id == "nobody_home_blackout"));
        assert!(!sug.featured.iter().any(|c| c.id == "battery_low"));

        let welcome = sug
            .more_ideas
            .iter()
            .find(|c| c.id == "welcome_back")
            .unwrap();
        assert_eq!(welcome.missing_reason().as_deref(), Some("Needs a camera"));
        let battery = sug
            .more_ideas
            .iter()
            .find(|c| c.id == "battery_low")
            .unwrap();
        assert_eq!(
            battery.missing_reason().as_deref(),
            Some("Needs a laptop or phone battery")
        );
    }

    #[test]
    fn visible_cards_contain_no_arrows_topic_or_asterisks() {
        let project = demo_project();
        let all_caps = RoomCapabilities {
            has_camera: true,
            has_camera_zones: true,
            has_battery: true,
            has_wifi: true,
            has_controller: true,
            has_surfaces: true,
            has_cues: true,
            has_ambient_pieces: true,
            has_pet: true,
            has_music: true,
            has_smart_home: true,
            has_remote: true,
        };
        for caps in [RoomCapabilities::from_project(&project), all_caps] {
            let sug = suggest_for_room(&project, &caps);
            assert!(sug.featured.len() <= MAX_FEATURED_CARDS);
            for card in sug.featured.iter().chain(&sug.more_ideas) {
                assert!((1..=2).contains(&card.blanks.len()), "{}", card.id);
                let sentence = card.sentence(&[0, 0]);
                for text in std::iter::once(sentence.as_str())
                    .chain(card.missing_reason().as_deref())
                    .chain(card.end_choices.iter().map(|e| e.label.as_str()))
                {
                    assert!(!text.contains("->"), "arrow in {text}");
                    assert!(!text.contains('*'), "asterisk in {text}");
                    assert!(
                        !text.to_ascii_lowercase().contains("topic"),
                        "jargon 'topic' in {text}"
                    );
                }
            }
        }
    }

    #[test]
    fn lasting_actions_ask_when_it_ends_with_default_selected() {
        let project = demo_project();
        let caps = RoomCapabilities::from_project(&project);
        let sug = suggest_for_room(&project, &caps);
        let blackout = sug
            .featured
            .iter()
            .find(|c| c.id == "night_schedule")
            .unwrap();
        assert!(blackout.action_lasts(&[0, 0]));
        assert!(!blackout.end_choices.is_empty());

        let hide = sug
            .featured
            .iter()
            .find(|c| c.id == "hide_surface")
            .unwrap();
        assert!(hide.action_lasts(&[0, 0]));

        let notify = sug.featured.iter().find(|c| c.id == "notify_wall").unwrap();
        assert!(!notify.action_lasts(&[0, 0]));
    }

    #[test]
    fn kept_rule_explanation_states_what_and_when_next() {
        let project = demo_project();
        let caps = RoomCapabilities::from_project(&project);
        let sug = suggest_for_room(&project, &caps);
        let rule = sug.featured[0].build_rule(&[0, 0], 0, &RuleTargets::of(&project));
        assert_eq!(rule.name, "When the sun sets, put up the evening scene");
        assert_eq!(
            rule.end_policy(),
            RuleEnd::UntilEvent {
                event: RuleEndEvent::SunEvent {
                    event: "sunrise".into()
                }
            }
        );
        let before = describe_kept_rule(&rule, 15.0, None);
        assert!(before.contains("When the sun sets, put up the evening scene"));
        assert!(before.contains("today at 18:00"), "{before}");
        let after = describe_kept_rule(
            &rule,
            20.0,
            Some(SunTimes {
                sunrise: 6.5,
                sunset: 17.5,
            }),
        );
        assert!(after.contains("tomorrow at 17:30"), "{after}");
    }

    #[test]
    fn night_standup_card_needs_camera_and_uses_single_builder() {
        use crate::bedside_dock::NIGHT_STANDUP_PRESET_ID;
        let project = demo_project();
        let no_cam = suggest_for_room(&project, &RoomCapabilities::from_project(&project));
        let idea = no_cam
            .more_ideas
            .iter()
            .find(|c| c.id == NIGHT_STANDUP_PRESET_ID)
            .unwrap();
        assert_eq!(idea.missing_reason().as_deref(), Some("Needs a camera"));
        assert_eq!(
            idea.sentence(&[0]),
            "When someone gets up at night, light the way softly"
        );
        assert!(!idea
            .sentence(&[0])
            .to_ascii_lowercase()
            .contains("blueprint"));
        assert!(!idea.sentence(&[0]).to_ascii_lowercase().contains("preset"));

        let mut with_cam_project = demo_project();
        with_cam_project.camera.zones.push(crate::project::Zone {
            id: "bedside".into(),
            points: vec![],
            sensitivity: 0.5,
        });
        let caps = RoomCapabilities::from_project(&with_cam_project);
        let sug = suggest_for_room(&with_cam_project, &caps);
        let idx = sug
            .featured
            .iter()
            .position(|c| c.id == NIGHT_STANDUP_PRESET_ID)
            .unwrap();
        let sched_idx = sug
            .featured
            .iter()
            .position(|c| c.id == "night_schedule")
            .unwrap();
        assert_eq!(idx, sched_idx + 1, "card sits beside night schedule");
        let built = sug.featured[idx].build_rule(&[1], 0, &RuleTargets::of(&with_cam_project));
        assert_eq!(
            built,
            crate::bedside_dock::night_standup_path_light_preset(Some("bedside")).rule
        );
    }
}
