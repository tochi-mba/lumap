//! Autonomous character, schedule, kindness rules, and room reactions for a room pet.
//!
//! Keeps a pet in exactly one [`PetActivity`] at a time, shaped by four character sliders
//! (*Lazy to lively*, *Shy to bold*, *Sweet to cheeky*, *Quiet to noisy*). The sliders change
//! *what* the pet chooses to do (not merely walk speed): a lazy pet spends far more than twice
//! as much time resting as a lively one.
//!
//! Kindness and safety guarantees:
//! - The pet never dies, never begs, and never sulks or degrades after being left alone (even
//!   for a week or longer).
//! - During night hours it sleeps completely dark (`lit == false`, not merely dim).
//! - While a live show runs, the cue's [`PetPose`] always wins over autonomous character.
//! - Blackout always forces `lit == false`.
//!
//! Reuses [`crate::pet::PetPose`] and [`crate::pet::PetMood`] directly.

use crate::pet::{PetMood, PetPose};
use serde::{Deserialize, Serialize};

/// Default local hour when night sleep starts (23:00).
pub const DEFAULT_NIGHT_START_HOUR: f64 = 23.0;
/// Default local hour when night sleep ends (07:00).
pub const DEFAULT_NIGHT_END_HOUR: f64 = 7.0;
/// Maximum daytime brightness multiplier (never full blinding white).
pub const MAX_PET_BRIGHTNESS: f32 = 0.82;
/// Plain-English reason when interaction buttons are greyed out before placing a pet.
pub const NO_PET_ON_WALL_REASON: &str = "Put the pet on a surface first";
/// Quiet card note shown when a camera is attached.
pub const CAMERA_LOCAL_NOTE: &str =
    "It can also see hands and people. The pictures stay on this computer.";

/// Accessible name for the energy slider.
pub const SLIDER_ENERGY_NAME: &str = "Lazy to lively";
/// Accessible name for the boldness slider.
pub const SLIDER_BOLDNESS_NAME: &str = "Shy to bold";
/// Accessible name for the cheekiness slider.
pub const SLIDER_CHEEKINESS_NAME: &str = "Sweet to cheeky";
/// Accessible name for the noisiness slider.
pub const SLIDER_NOISE_NAME: &str = "Quiet to noisy";

/// Four personality sliders defining what a pet chooses to do (`0.0..=1.0` each).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetCharacter {
    /// `0.0` = lazy (rests most of the day), `1.0` = lively (active & playful).
    pub energy: f32,
    /// `0.0` = shy (hides more often), `1.0` = bold (greets & investigates openly).
    pub boldness: f32,
    /// `0.0` = sweet (calm company), `1.0` = cheeky (occasionally knocks a widget & looks guilty).
    pub cheekiness: f32,
    /// `0.0` = quiet, `1.0` = noisy.
    pub noise: f32,
}

impl Default for PetCharacter {
    fn default() -> Self {
        Self {
            energy: 0.45,
            boldness: 0.55,
            cheekiness: 0.35,
            noise: 0.25,
        }
    }
}

impl PetCharacter {
    /// Clamps every slider safely into `0.0..=1.0`.
    #[must_use]
    pub fn sanitised(self) -> Self {
        Self {
            energy: clamp_unit(self.energy),
            boldness: clamp_unit(self.boldness),
            cheekiness: clamp_unit(self.cheekiness),
            noise: clamp_unit(self.noise),
        }
    }

    /// Plain-English one-line summary (for example `"Lively, shy, sweet, quiet"`).
    #[must_use]
    pub fn summary(self) -> String {
        let c = self.sanitised();
        let e = if c.energy >= 0.5 { "Lively" } else { "Lazy" };
        let b = if c.boldness >= 0.5 { "bold" } else { "shy" };
        let k = if c.cheekiness >= 0.5 {
            "cheeky"
        } else {
            "sweet"
        };
        let n = if c.noise >= 0.5 { "noisy" } else { "quiet" };
        format!("{e}, {b}, {k}, {n}")
    }
}

/// Every single-state activity the pet can occupy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetActivity {
    /// Quiet lounging or napping on the shelf.
    Resting,
    /// Slow stretch after waking or resting.
    Stretching,
    /// Watching the person in the room.
    WatchingYou,
    /// Following a controller's light spot.
    ChasingLight,
    /// Bobbing gently to music.
    Dancing,
    /// Tucked slightly out of sight (shyness).
    Hiding,
    /// Nudging a widget edge and looking guilty (cheekiness).
    KnockingWidget,
    /// Enjoying being stroked.
    Stroked,
    /// Chasing a thrown ball.
    PlayingBall,
    /// Snacking after being fed.
    Eating,
    /// Walking over when called by name.
    ComingWhenCalled,
    /// Greeting another pet nearby.
    GreetingPet,
    /// Playing chase with another pet.
    ChasingPet,
    /// Sleeping curled in a heap with another pet.
    HeapSleep,
    /// Asleep during night hours (completely dark, `lit == false`).
    NightSleep,
    /// Driven exclusively by a show cue.
    ShowCue,
}

impl PetActivity {
    /// True when the activity counts as resting/lounging (used to verify lazy vs lively spread).
    #[must_use]
    pub const fn is_resting(self) -> bool {
        matches!(self, Self::Resting | Self::HeapSleep | Self::NightSleep)
    }

    /// Corresponding visual pose for the existing pet renderer.
    #[must_use]
    pub const fn pose(self) -> PetPose {
        match self {
            Self::Resting | Self::HeapSleep | Self::NightSleep => PetPose::Sleep,
            Self::Stretching | Self::GreetingPet | Self::ComingWhenCalled => PetPose::Greet,
            Self::WatchingYou | Self::Hiding | Self::Stroked => PetPose::Sit,
            Self::ChasingLight | Self::PlayingBall | Self::ChasingPet => PetPose::Walk,
            Self::Dancing => PetPose::Leap,
            Self::KnockingWidget | Self::Eating | Self::ShowCue => PetPose::Idle,
        }
    }

    /// Corresponding emotional mood for the existing pet renderer.
    #[must_use]
    pub const fn mood(self) -> PetMood {
        match self {
            Self::Resting | Self::HeapSleep | Self::NightSleep => PetMood::Sleepy,
            Self::ChasingLight | Self::Dancing | Self::PlayingBall | Self::ChasingPet => {
                PetMood::Playful
            }
            Self::WatchingYou
            | Self::Hiding
            | Self::KnockingWidget
            | Self::ComingWhenCalled
            | Self::GreetingPet => PetMood::Curious,
            Self::Stretching | Self::Stroked | Self::Eating | Self::ShowCue => PetMood::Calm,
        }
    }
}

/// Interactive button actions usable from the card or permitted phone links.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetInteraction {
    /// Gentle stroke (allowed on Full, Room, and Guest phone links).
    Stroke,
    /// Toss a ball along the shelf (Full and Room links).
    ThrowBall,
    /// Give a treat (Full and Room links).
    Feed,
    /// Call the pet over by its name (Full and Room links).
    CallIt,
}

impl PetInteraction {
    /// Plain-English button label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stroke => "Stroke",
            Self::ThrowBall => "Throw a ball",
            Self::Feed => "Feed",
            Self::CallIt => "Call it",
        }
    }
}

/// Phone link scope for pet interaction gating.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PetPhoneRole {
    /// Owner's full phone link (all four buttons).
    Full,
    /// Room remote link (all four buttons).
    Room,
    /// Guest phone link (*Stroke* only).
    Guest,
    /// Show or Game links (no pet buttons).
    Other,
}

impl PetPhoneRole {
    /// True when `self` may trigger `action` from the phone remote.
    #[must_use]
    pub const fn may_do(self, action: PetInteraction) -> bool {
        match self {
            Self::Full | Self::Room => true,
            Self::Guest => matches!(action, PetInteraction::Stroke),
            Self::Other => false,
        }
    }
}

/// Inputs sampled on each mind step (`< 0.5 ms`, pure arithmetic, zero allocations).
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct PetLifeInput {
    /// Elapsed seconds since the previous tick (may be a week; never causes sulking).
    pub dt_secs: f64,
    /// Local wall-clock hour in `0.0..24.0`.
    pub local_hour: f64,
    /// True while a live show runs (forces cue pose override).
    pub in_show: bool,
    /// Pose mandated by the active show cue while `in_show` is true.
    pub cue_pose: Option<PetPose>,
    /// True when Blackout is active (`lit == false`).
    pub blackout: bool,
    /// True when a controller light is held on the wall.
    pub controller_light: bool,
    /// True when music is actively playing.
    pub music_playing: bool,
    /// True when someone is present near the wall (optional camera or UI).
    pub person_present: bool,
    /// True when another pet is on the same surface or nearby.
    pub other_pet_nearby: bool,
}

impl Default for PetLifeInput {
    fn default() -> Self {
        Self {
            dt_secs: 0.0,
            local_hour: 14.0,
            in_show: false,
            cue_pose: None,
            blackout: false,
            controller_light: false,
            music_playing: false,
            person_present: false,
            other_pet_nearby: false,
        }
    }
}

/// Output frame decision from [`PetMind::tick`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetLifeOutput {
    /// The single active state for this frame.
    pub activity: PetActivity,
    /// Visual pose to render (cue pose unconditionally during shows).
    pub pose: PetPose,
    /// Visual mood to render.
    pub mood: PetMood,
    /// True when the pet should be drawn lit (always `false` at night or blackout).
    pub lit: bool,
    /// Brightness multiplier (`0.0..=MAX_PET_BRIGHTNESS`).
    pub brightness: f32,
    /// True when looking guilty right after knocking a widget.
    pub guilty: bool,
    /// True when making a tiny quiet sound cue (scaled by `noise`).
    pub wants_sound: bool,
}

/// Autonomous state machine for one pet.
#[derive(Debug, Clone, PartialEq)]
pub struct PetMind {
    /// Pet's display name.
    pub name: String,
    /// Personality sliders.
    pub character: PetCharacter,
    /// Night sleep start hour (`0.0..24.0`).
    pub night_start_hour: f64,
    /// Night sleep end hour (`0.0..24.0`).
    pub night_end_hour: f64,
    activity: PetActivity,
    state_elapsed_secs: f64,
    state_duration_secs: f64,
    rng_state: u64,
    sulk_level: f32,
}

impl PetMind {
    /// Creates a new calm pet mind with a deterministic seed.
    #[must_use]
    pub fn new(name: impl Into<String>, character: PetCharacter, seed: u64) -> Self {
        Self {
            name: name.into(),
            character: character.sanitised(),
            night_start_hour: DEFAULT_NIGHT_START_HOUR,
            night_end_hour: DEFAULT_NIGHT_END_HOUR,
            activity: PetActivity::Resting,
            state_elapsed_secs: 0.0,
            state_duration_secs: 60.0,
            rng_state: seed.max(1),
            sulk_level: 0.0,
        }
    }

    /// Returns the single current activity.
    #[must_use]
    pub const fn activity(&self) -> PetActivity {
        self.activity
    }

    /// Seconds spent in the current activity so far.
    #[must_use]
    pub const fn state_elapsed_secs(&self) -> f64 {
        self.state_elapsed_secs
    }

    /// Current sulk level (always `0.0` from absence; this pet never punishes being away).
    #[must_use]
    pub const fn sulk_level(&self) -> f32 {
        self.sulk_level
    }

    /// Updates character sliders cleanly.
    pub fn set_character(&mut self, character: PetCharacter) {
        self.character = character.sanitised();
    }

    /// Responds immediately to a person's button press (unless asleep or in a show).
    pub fn interact(&mut self, action: PetInteraction, local_hour: f64, in_show: bool) -> bool {
        if in_show || self.is_night_hour(local_hour) {
            return false;
        }
        let (next, dur) = match action {
            PetInteraction::Stroke => (PetActivity::Stroked, 6.0),
            PetInteraction::ThrowBall => (PetActivity::PlayingBall, 14.0),
            PetInteraction::Feed => (PetActivity::Eating, 10.0),
            PetInteraction::CallIt => (PetActivity::ComingWhenCalled, 8.0),
        };
        self.enter(next, dur);
        true
    }

    /// True when `hour` falls inside the configured night sleep window.
    #[must_use]
    pub fn is_night_hour(&self, hour: f64) -> bool {
        if !hour.is_finite() {
            return false;
        }
        let h = hour.rem_euclid(24.0);
        let start = self.night_start_hour.rem_euclid(24.0);
        let end = self.night_end_hour.rem_euclid(24.0);
        let span = (end - start).rem_euclid(24.0);
        if span <= 1e-6 {
            return false;
        }
        (h - start).rem_euclid(24.0) < span
    }

    /// Advances the pet mind by one step.
    pub fn tick(&mut self, input: PetLifeInput) -> PetLifeOutput {
        let dt = if input.dt_secs.is_finite() {
            input.dt_secs.max(0.0)
        } else {
            0.0
        };
        // Kindness invariant: even a week away never creates sulk, hunger, or penalty.
        self.sulk_level = 0.0;

        if input.in_show {
            self.activity = PetActivity::ShowCue;
            let pose = input.cue_pose.unwrap_or(PetPose::Idle);
            return PetLifeOutput {
                activity: PetActivity::ShowCue,
                pose,
                mood: PetMood::Calm,
                lit: !input.blackout,
                brightness: if input.blackout { 0.0 } else { 0.65 },
                guilty: false,
                wants_sound: false,
            };
        }

        if self.is_night_hour(input.local_hour) {
            self.activity = PetActivity::NightSleep;
            return PetLifeOutput {
                activity: PetActivity::NightSleep,
                pose: PetPose::Sleep,
                mood: PetMood::Sleepy,
                lit: false,
                brightness: 0.0,
                guilty: false,
                wants_sound: false,
            };
        }

        if self.activity == PetActivity::NightSleep || self.activity == PetActivity::ShowCue {
            self.enter(PetActivity::Stretching, 8.0);
        }

        // Advance timer safely; long absence gaps only finish the current finite state once
        // without fast-forwarding sulks or locking into any state forever.
        self.state_elapsed_secs += dt.min(3_600.0);
        if self.state_elapsed_secs >= self.state_duration_secs {
            let (next, dur) = self.choose_next(input);
            self.enter(next, dur);
        }

        let lit = !input.blackout;
        let base_bright = match self.activity {
            PetActivity::Resting | PetActivity::HeapSleep => 0.36,
            PetActivity::Hiding => 0.25,
            _ => 0.68,
        };
        let brightness = if lit {
            (base_bright + self.character.energy * 0.12).min(MAX_PET_BRIGHTNESS)
        } else {
            0.0
        };
        let wants_sound = lit
            && self.character.noise > 0.35
            && matches!(
                self.activity,
                PetActivity::PlayingBall
                    | PetActivity::GreetingPet
                    | PetActivity::ComingWhenCalled
                    | PetActivity::Dancing
            );

        PetLifeOutput {
            activity: self.activity,
            pose: self.activity.pose(),
            mood: self.activity.mood(),
            lit,
            brightness,
            guilty: self.activity == PetActivity::KnockingWidget,
            wants_sound,
        }
    }

    fn enter(&mut self, activity: PetActivity, duration_secs: f64) {
        self.activity = activity;
        self.state_elapsed_secs = 0.0;
        self.state_duration_secs = duration_secs.max(1.0);
    }

    fn next_rand(&mut self) -> f32 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.rng_state >> 40) as f32) / ((1u64 << 24) as f32)
    }

    fn choose_next(&mut self, input: PetLifeInput) -> (PetActivity, f64) {
        let c = self.character;
        let r = self.next_rand();
        // Lazy rests ~80% of the time; lively rests ~20% (> 2x difference in resting share).
        let rest_prob = 0.84 - c.energy * 0.64;
        if r < rest_prob {
            let dur = 45.0 + f64::from(1.0 - c.energy) * 90.0;
            if input.other_pet_nearby && self.next_rand() < 0.45 {
                return (PetActivity::HeapSleep, dur);
            }
            return (PetActivity::Resting, dur);
        }

        if input.controller_light {
            return (PetActivity::ChasingLight, 20.0 + f64::from(c.energy) * 20.0);
        }
        if input.music_playing && c.energy > 0.2 {
            return (PetActivity::Dancing, 22.0 + f64::from(c.energy) * 18.0);
        }
        if input.other_pet_nearby {
            return if self.next_rand() < 0.5 {
                (PetActivity::GreetingPet, 12.0)
            } else {
                (PetActivity::ChasingPet, 18.0)
            };
        }

        let trait_roll = self.next_rand();
        if trait_roll < (1.0 - c.boldness) * 0.45 {
            (PetActivity::Hiding, 18.0)
        } else if trait_roll < (1.0 - c.boldness) * 0.45 + c.cheekiness * 0.35 {
            (PetActivity::KnockingWidget, 14.0)
        } else if input.person_present {
            (PetActivity::WatchingYou, 20.0)
        } else {
            (PetActivity::Stretching, 12.0)
        }
    }
}

fn clamp_unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

#[cfg(test)]
#[allow(
    clippy::float_cmp,
    reason = "These fixtures check exact values and off states."
)]
mod tests {
    use super::*;

    #[test]
    fn twenty_four_hour_walk_all_corners_sleeps_dark_and_single_state() {
        for e in [0.0, 1.0] {
            for b in [0.0, 1.0] {
                for k in [0.0, 1.0] {
                    for n in [0.0, 1.0] {
                        let ch = PetCharacter {
                            energy: e,
                            boldness: b,
                            cheekiness: k,
                            noise: n,
                        };
                        let mut mind = PetMind::new("Mote", ch, 17);
                        let mut max_run = 0u32;
                        let mut cur_run = 0u32;
                        let mut prev = mind.activity();
                        for min in 0..(24 * 60) {
                            let hour = f64::from(min) / 60.0;
                            let out = mind.tick(PetLifeInput {
                                dt_secs: 60.0,
                                local_hour: hour,
                                ..PetLifeInput::default()
                            });
                            if (7.0..23.0).contains(&hour) {
                                assert!(out.brightness <= MAX_PET_BRIGHTNESS);
                                if out.activity == prev {
                                    cur_run += 1;
                                } else {
                                    cur_run = 1;
                                    prev = out.activity;
                                }
                                max_run = max_run.max(cur_run);
                            } else {
                                assert_eq!(out.activity, PetActivity::NightSleep);
                                assert!(!out.lit);
                                assert_eq!(out.brightness, 0.0);
                            }
                        }
                        assert!(max_run < 600, "state stuck too long: {max_run} min");
                    }
                }
            }
        }
    }

    #[test]
    fn lazy_vs_lively_resting_share_differs_by_at_least_two_x() {
        let measure = |energy: f32| {
            let mut mind = PetMind::new(
                "Mote",
                PetCharacter {
                    energy,
                    boldness: 0.5,
                    cheekiness: 0.5,
                    noise: 0.2,
                },
                99,
            );
            let mut rest_steps = 0usize;
            let total = 2_000usize;
            for i in 0..total {
                let out = mind.tick(PetLifeInput {
                    dt_secs: 30.0,
                    local_hour: 10.0 + ((i % 400) as f64) * 0.02,
                    ..PetLifeInput::default()
                });
                if out.activity.is_resting() {
                    rest_steps += 1;
                }
            }
            rest_steps as f64 / total as f64
        };
        let lazy_rest = measure(0.0);
        let lively_rest = measure(1.0);
        assert!(
            lazy_rest >= lively_rest * 2.0,
            "lazy={lazy_rest:.3} vs lively={lively_rest:.3}"
        );
    }

    #[test]
    fn show_cue_overrides_character_and_blackout_darkens() {
        let mut mind = PetMind::new("Mote", PetCharacter::default(), 7);
        let out = mind.tick(PetLifeInput {
            dt_secs: 1.0,
            local_hour: 15.0,
            in_show: true,
            cue_pose: Some(PetPose::Greet),
            ..PetLifeInput::default()
        });
        assert_eq!(out.activity, PetActivity::ShowCue);
        assert_eq!(out.pose, PetPose::Greet);
        assert!(out.lit);

        let dark = mind.tick(PetLifeInput {
            dt_secs: 1.0,
            local_hour: 15.0,
            in_show: true,
            cue_pose: Some(PetPose::Greet),
            blackout: true,
            ..PetLifeInput::default()
        });
        assert!(!dark.lit);
        assert_eq!(dark.brightness, 0.0);
    }

    #[test]
    fn week_away_never_causes_sulk_or_death() {
        let mut mind = PetMind::new("Mote", PetCharacter::default(), 3);
        let out = mind.tick(PetLifeInput {
            dt_secs: 7.0 * 24.0 * 3600.0,
            local_hour: 13.0,
            ..PetLifeInput::default()
        });
        assert_eq!(mind.sulk_level(), 0.0);
        assert!(out.lit);
        assert!(mind.interact(PetInteraction::Stroke, 13.0, false));
        assert_eq!(mind.activity(), PetActivity::Stroked);
    }

    #[test]
    fn phone_role_gating_and_summary_copy() {
        assert!(PetPhoneRole::Full.may_do(PetInteraction::Feed));
        assert!(PetPhoneRole::Room.may_do(PetInteraction::CallIt));
        assert!(PetPhoneRole::Guest.may_do(PetInteraction::Stroke));
        assert!(!PetPhoneRole::Guest.may_do(PetInteraction::Feed));
        assert!(!PetPhoneRole::Other.may_do(PetInteraction::Stroke));

        let c = PetCharacter {
            energy: 0.9,
            boldness: 0.1,
            cheekiness: 0.2,
            noise: 0.1,
        };
        assert_eq!(c.summary(), "Lively, shy, sweet, quiet");
        assert_eq!(NO_PET_ON_WALL_REASON, "Put the pet on a surface first");
        assert_eq!(
            CAMERA_LOCAL_NOTE,
            "It can also see hands and people. The pictures stay on this computer."
        );
    }
}
