//! A pet's character and autonomous life: four sliders (`energy`, `boldness`, `cheekiness`,
//! `voice`) that change what it chooses to do, kind interactions that need no camera, social
//! moments when two pets share a room, quiet darkness during night hours, and strict obedience
//! to cues and blackout during a show.
//!
//! Being away changes nothing: there is no hunger death, no begging, and no sulk caused by
//! absence. Every daytime state has a finite duration, so no state lasts forever.

use super::PetPose;
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// Default night start hour (23:00 local).
pub const DEFAULT_NIGHT_START: u8 = 23;
/// Default night end hour (07:00 local).
pub const DEFAULT_NIGHT_END: u8 = 7;

/// Four persisted personality sliders, each `0.0..=1.0` (default `0.5`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetCharacter {
    /// Lazy (`0.0`) to lively (`1.0`).
    pub energy: f64,
    /// Shy (`0.0`) to bold (`1.0`).
    pub boldness: f64,
    /// Sweet (`0.0`) to cheeky (`1.0`).
    pub cheekiness: f64,
    /// Quiet (`0.0`) to noisy (`1.0`).
    pub voice: f64,
}

impl Default for PetCharacter {
    fn default() -> Self {
        Self {
            energy: 0.5,
            boldness: 0.5,
            cheekiness: 0.5,
            voice: 0.5,
        }
    }
}

fn clamp01(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    }
}

fn trait_word(v: f64, low: &'static str, mid: &'static str, high: &'static str) -> &'static str {
    let v = clamp01(v);
    if v < 0.35 {
        low
    } else if v > 0.65 {
        high
    } else {
        mid
    }
}

impl PetCharacter {
    /// Returns a copy with every slider clamped to `0.0..=1.0`.
    #[must_use]
    pub fn clamped(self) -> Self {
        Self {
            energy: clamp01(self.energy),
            boldness: clamp01(self.boldness),
            cheekiness: clamp01(self.cheekiness),
            voice: clamp01(self.voice),
        }
    }

    /// Plain-English summary shown under the four sliders, e.g. `"Lively, shy, sweet, quiet"`.
    #[must_use]
    pub fn summary(self) -> String {
        let e = trait_word(self.energy, "Lazy", "Steady", "Lively");
        let b = trait_word(self.boldness, "shy", "calm", "bold");
        let c = trait_word(self.cheekiness, "sweet", "gentle", "cheeky");
        let v = trait_word(self.voice, "quiet", "soft", "noisy");
        format!("{e}, {b}, {c}, {v}")
    }

    /// Reads `/source/<id>/character/<slider>`.
    #[must_use]
    pub fn param(self, name: &str) -> Option<ParamValue> {
        match name {
            "energy" => Some(ParamValue::Number(clamp01(self.energy))),
            "boldness" => Some(ParamValue::Number(clamp01(self.boldness))),
            "cheekiness" => Some(ParamValue::Number(clamp01(self.cheekiness))),
            "voice" => Some(ParamValue::Number(clamp01(self.voice))),
            _ => None,
        }
    }

    /// Writes `/source/<id>/character/<slider>`.
    pub fn apply(&mut self, name: &str, value: &ParamValue) -> Option<bool> {
        let num = || value.as_f64().filter(|v| v.is_finite()).map(clamp01);
        match name {
            "energy" => Some(num().map(|v| self.energy = v).is_some()),
            "boldness" => Some(num().map(|v| self.boldness = v).is_some()),
            "cheekiness" => Some(num().map(|v| self.cheekiness = v).is_some()),
            "voice" => Some(num().map(|v| self.voice = v).is_some()),
            _ => None,
        }
    }
}

/// The single state a pet is in right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetState {
    /// Resting nap on its ledge.
    #[default]
    Nap,
    /// Slow stretch after waking.
    Stretch,
    /// Watches the room or a person.
    LookAtYou,
    /// Follows a controller's light bar.
    ChaseLight,
    /// Bounces gently to music.
    Dance,
    /// Tucks away shyly near cover.
    Hide,
    /// Cheekily nudges a nearby widget.
    NudgeWidget,
    /// Looks guilty right after nudging a widget.
    Guilty,
    /// Enjoying being stroked.
    Stroked,
    /// Chasing a thrown ball.
    Fetch,
    /// Happily eating a snack.
    Eat,
    /// Hurrying over when called by name.
    ComeWhenCalled,
    /// Greeting another pet nearby.
    GreetPeer,
    /// Playfully chasing another pet.
    ChasePeer,
    /// Sleeping curled in a heap with another pet.
    HeapSleep,
    /// Asleep and unlit during night hours.
    NightSleep,
}

impl PetState {
    /// True when the pet is resting or sleeping.
    #[must_use]
    pub const fn is_resting(self) -> bool {
        matches!(
            self,
            Self::Nap | Self::Stretch | Self::HeapSleep | Self::NightSleep
        )
    }

    /// Finite upper bound (seconds) on how long a daytime state lasts before transitioning.
    #[must_use]
    pub const fn max_duration(self) -> f64 {
        match self {
            Self::Nap | Self::HeapSleep => 900.0,
            Self::Stretch | Self::GreetPeer => 45.0,
            Self::LookAtYou | Self::ChaseLight | Self::Dance | Self::ChasePeer => 180.0,
            Self::Hide => 150.0,
            Self::NudgeWidget => 30.0,
            Self::Guilty => 60.0,
            Self::Stroked | Self::Eat => 40.0,
            Self::Fetch | Self::ComeWhenCalled => 50.0,
            Self::NightSleep => 43_200.0,
        }
    }

    /// Closest [`PetPose`] used to draw this state.
    #[must_use]
    pub const fn suggested_pose(self) -> PetPose {
        match self {
            Self::Nap | Self::HeapSleep | Self::NightSleep => PetPose::Sleep,
            Self::Stretch | Self::Stroked | Self::Eat | Self::Hide | Self::Guilty => PetPose::Sit,
            Self::LookAtYou => PetPose::Idle,
            Self::ChaseLight | Self::Fetch | Self::ComeWhenCalled | Self::ChasePeer => {
                PetPose::Walk
            }
            Self::Dance | Self::NudgeWidget => PetPose::Leap,
            Self::GreetPeer => PetPose::Greet,
        }
    }
}

/// Kind actions a person can do with the pet (desktop or phone, no camera required).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetInteraction {
    /// Gentle stroke.
    Stroke,
    /// Toss a ball along the ledge.
    ThrowBall,
    /// Offer a snack.
    Feed,
    /// Call the pet over by name.
    CallByName,
}

impl PetInteraction {
    /// Every interaction in button order.
    pub const ALL: [Self; 4] = [Self::Stroke, Self::ThrowBall, Self::Feed, Self::CallByName];

    /// URL/parameter slug used by the phone remote (`/source/<id>/pet/<slug>`).
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Stroke => "stroke",
            Self::ThrowBall => "throw_ball",
            Self::Feed => "feed",
            Self::CallByName => "call",
        }
    }

    /// Plain button text shown in the editor and phone remote.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Stroke => "Stroke",
            Self::ThrowBall => "Throw a ball",
            Self::Feed => "Feed",
            Self::CallByName => "Call it",
        }
    }

    /// Parses a slug or label into an interaction.
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().replace('-', "_").as_str() {
            "stroke" => Some(Self::Stroke),
            "throw_ball" | "throw a ball" | "ball" => Some(Self::ThrowBall),
            "feed" => Some(Self::Feed),
            "call" | "call_it" | "call it" => Some(Self::CallByName),
            _ => None,
        }
    }

    /// Warm one-line status message after interacting with `name`.
    #[must_use]
    pub fn reaction(self, name: &str) -> String {
        match self {
            Self::Stroke => format!("{name} leans into the stroke."),
            Self::ThrowBall => format!("You threw a ball for {name}."),
            Self::Feed => format!("{name} enjoys a snack."),
            Self::CallByName => format!("You called {name} over."),
        }
    }
}

/// Another pet sharing the room so two pets can greet, chase, or sleep in a heap.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetPeer {
    /// Stable identifier of the other pet.
    pub id: u64,
    /// Position along the shared ledge (`0.0..=1.0`).
    pub position: f64,
    /// Whether the peer is currently resting or sleeping.
    pub resting: bool,
}

/// Night hours window during which the pet sleeps unlit (dark, not dim).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NightWindow {
    /// Local hour (`0..=23`) night begins.
    pub start_hour: u8,
    /// Local hour (`0..=23`) night ends.
    pub end_hour: u8,
}

impl Default for NightWindow {
    fn default() -> Self {
        Self {
            start_hour: DEFAULT_NIGHT_START,
            end_hour: DEFAULT_NIGHT_END,
        }
    }
}

impl NightWindow {
    /// True when `hour_of_day` (`0.0..24.0`) lies inside the night window.
    #[must_use]
    pub fn is_night(self, hour_of_day: f64) -> bool {
        let h = if hour_of_day.is_finite() {
            hour_of_day.rem_euclid(24.0)
        } else {
            12.0
        };
        let start = f64::from(self.start_hour % 24);
        let end = f64::from(self.end_hour % 24);
        if start < end {
            h >= start && h < end
        } else if start > end {
            h >= start || h < end
        } else {
            false
        }
    }
}

/// Room signals read once per step (optional local camera input is never required).
#[derive(Debug, Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // Independent observations from the room.
pub struct PetContext<'a> {
    /// Local hour of day (`0.0..24.0`).
    pub hour_of_day: f64,
    /// Night-sleep hours (defaults to `23:00..07:00`).
    pub night: NightWindow,
    /// Music energy (`0.0..=1.0`).
    pub music_energy: f64,
    /// Located controller light position (`0.0..=1.0`), when visible.
    pub lamp_near: Option<f64>,
    /// Whether a mapped widget sits near the pet's ledge.
    pub has_widget: bool,
    /// Optional local camera hand position (`0.0..=1.0`); `None` when no camera is used.
    pub hands_near: Option<f64>,
    /// Optional local camera presence indicator; always `false` without a camera.
    pub person_present: bool,
    /// Other pets visible in the same room.
    pub peers: &'a [PetPeer],
    /// True while a live show is running.
    pub in_show: bool,
    /// Active cue's commanded pose during a show (wins over autonomous life).
    pub cue_pose: Option<PetPose>,
    /// True while blackout is active.
    pub blackout: bool,
}

impl Default for PetContext<'_> {
    fn default() -> Self {
        Self {
            hour_of_day: 14.0,
            night: NightWindow::default(),
            music_energy: 0.0,
            lamp_near: None,
            has_widget: false,
            hands_near: None,
            person_present: false,
            peers: &[],
            in_show: false,
            cue_pose: None,
            blackout: false,
        }
    }
}

/// One frame's decision from [`PetLife::step`].
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Independent events emitted by the active state.
pub struct PetStep {
    /// The single active state.
    pub state: PetState,
    /// Pose to draw.
    pub pose: PetPose,
    /// Single ledge position (`0.0..=1.0`).
    pub position: f64,
    /// False during night hours and blackout (dark, not dim).
    pub lit: bool,
    /// True when a show cue overrode autonomous behaviour.
    pub cue_controlled: bool,
    /// True while looking guilty after nudging a widget.
    pub guilty: bool,
    /// True while softly vocalising (more often when noisy).
    pub vocal: bool,
}

/// Deterministic runtime mind for one pet, stepped once per frame.
#[derive(Debug, Clone)]
pub struct PetLife {
    state: PetState,
    position: f64,
    target_x: f64,
    elapsed: f64,
    duration: f64,
    rng: u64,
}

impl PetLife {
    /// Creates a new pet life starting at `position` (`0.0..=1.0`) with deterministic `seed`.
    #[must_use]
    pub fn new(seed: u64, position: f64) -> Self {
        let p = clamp01(position);
        Self {
            state: PetState::Nap,
            position: p,
            target_x: p,
            elapsed: 0.0,
            duration: 60.0,
            rng: seed ^ 0x9e37_79b9_7f4a_7c15,
        }
    }

    /// Current state.
    #[must_use]
    pub const fn state(&self) -> PetState {
        self.state
    }

    /// Current single position (`0.0..=1.0`).
    #[must_use]
    pub const fn position(&self) -> f64 {
        self.position
    }

    fn next_u64(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.rng ^ (self.rng >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn rand01(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    fn transition(&mut self, next: PetState, duration: f64, target_x: f64) {
        self.state = next;
        self.elapsed = 0.0;
        self.duration = duration.clamp(2.0, next.max_duration());
        self.target_x = clamp01(target_x);
    }

    /// Applies a kind interaction. Works without a camera; ignored under blackout, night sleep,
    /// or while a show cue controls the pet.
    pub fn interact(
        &mut self,
        action: PetInteraction,
        target_x: Option<f64>,
        ctx: &PetContext<'_>,
    ) {
        if ctx.blackout
            || (ctx.in_show && ctx.cue_pose.is_some())
            || ctx.night.is_night(ctx.hour_of_day)
        {
            return;
        }
        let goal = clamp01(target_x.unwrap_or(self.position));
        match action {
            PetInteraction::Stroke => self.transition(PetState::Stroked, 16.0, self.position),
            PetInteraction::ThrowBall => self.transition(PetState::Fetch, 20.0, goal),
            PetInteraction::Feed => self.transition(PetState::Eat, 18.0, self.position),
            PetInteraction::CallByName => self.transition(PetState::ComeWhenCalled, 22.0, goal),
        }
    }

    /// Steps the pet's mind by `dt` seconds. Long gaps (e.g. a week away) cause no sulk,
    /// hunger, or punishment.
    pub fn step(&mut self, character: &PetCharacter, dt: f64, ctx: &PetContext<'_>) -> PetStep {
        let ch = character.clamped();
        let step = if dt.is_finite() {
            dt.clamp(0.0, 60.0)
        } else {
            0.0
        };
        if ctx.blackout {
            return PetStep {
                state: self.state,
                pose: self.state.suggested_pose(),
                position: self.position,
                lit: false,
                cue_controlled: false,
                guilty: false,
                vocal: false,
            };
        }
        if ctx.in_show {
            if let Some(cue_pose) = ctx.cue_pose {
                return PetStep {
                    state: self.state,
                    pose: cue_pose,
                    position: self.position,
                    lit: true,
                    cue_controlled: true,
                    guilty: false,
                    vocal: false,
                };
            }
        }
        if ctx.night.is_night(ctx.hour_of_day) {
            self.state = PetState::NightSleep;
            self.elapsed = 0.0;
            self.duration = 60.0;
            return PetStep {
                state: PetState::NightSleep,
                pose: PetPose::Sleep,
                position: self.position,
                lit: false,
                cue_controlled: false,
                guilty: false,
                vocal: false,
            };
        }
        if self.state == PetState::NightSleep {
            self.transition(PetState::Stretch, 18.0, self.position);
        }
        self.elapsed += step;
        // Move gently toward target position (never teleports, never in two places).
        let speed = 0.06 + 0.14 * ch.energy;
        let diff = self.target_x - self.position;
        let max_move = speed * step;
        if diff.abs() <= max_move {
            self.position = self.target_x;
        } else {
            self.position += diff.signum() * max_move;
        }
        self.position = clamp01(self.position);

        if self.elapsed >= self.duration {
            self.pick_next(ch, ctx);
        }
        let vocal = ch.voice > 0.15
            && !self.state.is_resting()
            && self.state != PetState::Hide
            && ((self.elapsed * (0.25 + 0.5 * ch.voice)).sin() > 1.0 - 0.35 * ch.voice);
        PetStep {
            state: self.state,
            pose: self.state.suggested_pose(),
            position: self.position,
            lit: true,
            cue_controlled: false,
            guilty: self.state == PetState::Guilty,
            vocal,
        }
    }

    fn state_weights(
        &self,
        ch: PetCharacter,
        ctx: &PetContext<'_>,
        peer: Option<PetPeer>,
    ) -> [(PetState, f64); 9] {
        let w_nap = 0.25 + 5.2 * (1.0 - ch.energy).powi(2);
        let w_look = 0.45
            + 1.4 * ch.boldness
            + if ctx.person_present {
                0.9 * ch.boldness
            } else {
                0.0
            };
        let w_light = if ctx.lamp_near.is_some() {
            0.6 + 2.2 * ch.energy * (0.4 + 0.6 * ch.boldness)
        } else {
            0.0
        };
        let w_dance = 0.15 + 2.4 * ch.energy * (0.25 + 0.75 * ctx.music_energy.clamp(0.0, 1.0));
        let w_hide = 0.15
            + 2.6 * (1.0 - ch.boldness)
            + if ctx.hands_near.is_some() || ctx.person_present {
                1.4 * (1.0 - ch.boldness)
            } else {
                0.0
            };
        let w_nudge = if ctx.has_widget {
            0.10 + 2.1 * ch.cheekiness * (0.3 + 0.7 * ch.energy)
        } else {
            0.0
        };
        let w_greet_peer = if peer.is_some() {
            0.5 + 1.0 * ch.boldness
        } else {
            0.0
        };
        let w_chase_peer = if peer.is_some() {
            0.2 + 1.5 * ch.energy
        } else {
            0.0
        };
        let w_heap_sleep = if peer.is_some_and(|p| p.resting) {
            0.6 + 1.8 * (1.0 - ch.energy)
        } else {
            0.0
        };
        [
            (PetState::Nap, w_nap),
            (PetState::LookAtYou, w_look),
            (PetState::ChaseLight, w_light),
            (PetState::Dance, w_dance),
            (PetState::Hide, w_hide),
            (PetState::NudgeWidget, w_nudge),
            (PetState::GreetPeer, w_greet_peer),
            (PetState::ChasePeer, w_chase_peer),
            (PetState::HeapSleep, w_heap_sleep),
        ]
        .map(|(st, w)| (st, if st == self.state { 0.0 } else { w }))
    }

    fn pick_next(&mut self, ch: PetCharacter, ctx: &PetContext<'_>) {
        // Follow-up transitions: nap -> stretch, nudge -> guilty.
        if self.state == PetState::Nap {
            self.transition(
                PetState::Stretch,
                14.0 + 14.0 * (1.0 - ch.energy),
                self.position,
            );
            return;
        }
        if self.state == PetState::NudgeWidget {
            self.transition(
                PetState::Guilty,
                24.0 + 20.0 * (1.0 - ch.cheekiness),
                self.position,
            );
            return;
        }
        let peer = ctx
            .peers
            .iter()
            .copied()
            .find(|p| (p.position - self.position).abs() <= 0.35);
        let options = self.state_weights(ch, ctx, peer);
        let total: f64 = options.iter().map(|(_, w)| *w).sum();
        let mut pick = self.rand01() * total.max(1e-6);
        let mut next = if self.state == PetState::LookAtYou {
            PetState::Nap
        } else {
            PetState::LookAtYou
        };
        for (st, w) in options {
            if pick < w {
                next = st;
                break;
            }
            pick -= w;
        }
        let target = match next {
            PetState::ChaseLight => ctx.lamp_near.unwrap_or(self.position),
            PetState::Hide => {
                if self.position < 0.5 {
                    0.08
                } else {
                    0.92
                }
            }
            PetState::GreetPeer | PetState::ChasePeer | PetState::HeapSleep => {
                peer.map_or(self.position, |p| p.position)
            }
            _ => (0.12 + 0.76 * self.rand01()).clamp(0.05, 0.95),
        };
        let dur = match next {
            PetState::Nap | PetState::HeapSleep => 90.0 + 360.0 * (1.0 - ch.energy),
            PetState::NudgeWidget => 10.0 + 12.0 * self.rand01(),
            PetState::Hide => 40.0 + 60.0 * (1.0 - ch.boldness),
            PetState::Dance => 35.0 + 60.0 * ch.energy,
            _ => 30.0 + 70.0 * (0.4 + 0.6 * self.rand01()),
        };
        self.transition(next, dur, target);
    }
}
