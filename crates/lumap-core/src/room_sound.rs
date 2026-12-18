//! Pure directional room sound model: where a sound sits around the listener (`Place`),
//! which speakers are in the room (`Layout`), how much each speaker carries (`shares`), and
//! how a position on the mapped wall translates to a room place (`place_on_wall`).
//!
//! Everything here is pure math with no platform or audio backend dependencies.

use serde::{Deserialize, Serialize};
use std::f64::consts::{FRAC_PI_2, PI};

/// Brightness of a sound on the near wall, in Hz.
pub const NEAREST_HZ: f64 = 18_000.0;
/// Brightness of a sound at the far end of the scene, in Hz.
pub const FARTHEST_HZ: f64 = 1_500.0;
/// Loudness of a sound at the far end of the scene, relative to the near wall.
pub const FARTHEST_GAIN: f64 = 0.3;
/// How wide the mapped wall spans between stereo speakers (`1.0` reaches hard left/right).
pub const WALL_WIDTH: f64 = 0.8;
/// Loudness multiplier when a sounding object is hidden behind cover.
pub const HIDDEN_GAIN: f64 = 0.45;
/// Maximum brightness in Hz when a sounding object is hidden behind cover.
pub const HIDDEN_HZ: f64 = 900.0;
/// Standard stereo half-angle in degrees (`±30°`).
pub const STEREO_ANGLE_DEG: f64 = 30.0;
/// Angular gap in degrees above which neighbouring speakers do not pan at full power.
pub const GAP_THRESHOLD_DEG: f64 = 150.0;
/// Maximum amplitude dip at the midpoint of a `360°` angular gap.
const GAP_ATTEN_DEPTH: f64 = 0.35;

/// Where a sound is heard from relative to the listener in the middle of the room.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Horizontal angle around the listener in degrees (`0` front centre, `+90` right,
    /// `±180` behind, `-90` left).
    #[serde(default)]
    pub round: f64,
    /// Distance away from the near wall (`0.0` near, `1.0` far down the hallway).
    #[serde(default)]
    pub far: f64,
    /// How wide the sound sits in the room (`0.0` a single point, `1.0` equal across all
    /// speakers).
    #[serde(default)]
    pub spread: f64,
}

impl Default for Place {
    fn default() -> Self {
        Self::center()
    }
}

impl Place {
    /// Creates a [`Place`] with explicit angle (`round` degrees), `far` (`0..=1`), and
    /// `spread` (`0..=1`).
    #[must_use]
    pub fn new(round: f64, far: f64, spread: f64) -> Self {
        Self { round, far, spread }.clamped()
    }

    /// Creates a point-source [`Place`] (`spread = 0.0`) at `round` degrees and `far` depth.
    #[must_use]
    pub fn at(round: f64, far: f64) -> Self {
        Self::new(round, far, 0.0)
    }

    /// Front centre on the near wall (`round = 0`, `far = 0`, `spread = 0`).
    #[must_use]
    pub const fn center() -> Self {
        Self {
            round: 0.0,
            far: 0.0,
            spread: 0.0,
        }
    }

    /// Normalises `round` into `[-180, 180)` and clamps `far` and `spread` into `0..=1`,
    /// replacing non-finite values safely.
    #[must_use]
    pub fn clamped(self) -> Self {
        let round = if self.round.is_finite() {
            wrap_signed_deg(self.round)
        } else {
            0.0
        };
        let far = if self.far.is_finite() {
            self.far.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let spread = if self.spread.is_finite() {
            self.spread.clamp(0.0, 1.0)
        } else {
            0.0
        };
        Self { round, far, spread }
    }
}

/// One physical speaker in a room [`Layout`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Speaker {
    /// Short speaker label (`"L"`, `"R"`, `"C"`, `"LS"`, `"RS"`, etc.).
    pub id: String,
    /// Angle around the listener in degrees (`0` front, `+90` right, `±180` behind, `-90` left).
    pub round_deg: f64,
}

impl Speaker {
    /// Creates a speaker with label `id` at `round_deg`.
    #[must_use]
    pub fn new(id: impl Into<String>, round_deg: f64) -> Self {
        Self {
            id: id.into(),
            round_deg: if round_deg.is_finite() {
                wrap_signed_deg(round_deg)
            } else {
                0.0
            },
        }
    }
}

/// Directional speaker layout of the room.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    /// Ordered list of directional speakers corresponding to output channels `0..N`.
    pub speakers: Vec<Speaker>,
}

impl Default for Layout {
    fn default() -> Self {
        Self::stereo()
    }
}

impl Layout {
    /// Mono single-speaker layout (`M` at `0°`).
    #[must_use]
    pub fn mono() -> Self {
        Self {
            speakers: vec![Speaker::new("M", 0.0)],
        }
    }

    /// Standard two-speaker stereo (`L` at `-30°`, `R` at `+30°`).
    #[must_use]
    pub fn stereo() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -STEREO_ANGLE_DEG),
                Speaker::new("R", STEREO_ANGLE_DEG),
            ],
        }
    }

    /// Four-corner quadraphonic layout (`±45°`, `±135°`).
    #[must_use]
    pub fn quad() -> Self {
        Self {
            speakers: vec![
                Speaker::new("FL", -45.0),
                Speaker::new("FR", 45.0),
                Speaker::new("RR", 135.0),
                Speaker::new("RL", -135.0),
            ],
        }
    }

    /// Five directional surround channels (`L`, `R`, `C`, `LS`, `RS`) following ITU-R BS.775.
    #[must_use]
    pub fn surround_5_1() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -30.0),
                Speaker::new("R", 30.0),
                Speaker::new("C", 0.0),
                Speaker::new("LS", -110.0),
                Speaker::new("RS", 110.0),
            ],
        }
    }

    /// Seven directional surround channels (`L`, `R`, `C`, `LS`, `RS`, `LB`, `RB`).
    #[must_use]
    pub fn surround_7_1() -> Self {
        Self {
            speakers: vec![
                Speaker::new("L", -30.0),
                Speaker::new("R", 30.0),
                Speaker::new("C", 0.0),
                Speaker::new("LS", -90.0),
                Speaker::new("RS", 90.0),
                Speaker::new("LB", -150.0),
                Speaker::new("RB", 150.0),
            ],
        }
    }

    /// Custom speaker layout from an arbitrary speaker list.
    #[must_use]
    pub fn custom(speakers: Vec<Speaker>) -> Self {
        Self { speakers }
    }

    /// Number of speaker channels in this layout.
    #[must_use]
    pub fn channels(&self) -> usize {
        self.speakers.len()
    }
}

/// Wraps an angle in degrees into `[-180.0, 180.0)`.
fn wrap_signed_deg(deg: f64) -> f64 {
    (deg + 180.0).rem_euclid(360.0) - 180.0
}

/// Wraps an angle in degrees into `[0.0, 360.0)`.
fn wrap_360(deg: f64) -> f64 {
    deg.rem_euclid(360.0)
}

/// Equal-power panning gains for `place` across `layout.speakers`.
///
/// Adjacent speakers around `place.round` share power with `cos`/`sin` equal-power weights so
/// `sum(g^2) == 1.0` away from large speaker gaps (`<= 150°`). When an angular gap exceeds
/// `150°` (such as behind the listener in stereo), attenuation dips smoothly across the gap
/// without stepping or jumping. `place.spread` blends smoothly in power toward equal energy
/// (`1 / sqrt(N)`) across all speakers.
#[must_use]
pub fn shares(place: Place, layout: &Layout) -> Vec<f64> {
    let n = layout.speakers.len();
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![1.0];
    }

    let place = place.clamped();
    let mut ring: Vec<(usize, f64)> = layout
        .speakers
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            let deg = if s.round_deg.is_finite() {
                wrap_360(s.round_deg)
            } else {
                0.0
            };
            (idx, deg)
        })
        .collect();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)));

    let target = wrap_360(place.round);
    let mut point = vec![0.0_f64; n];
    let mut chosen = (0usize, 1usize, 0.0_f64, 360.0_f64);

    for i in 0..n {
        let next = (i + 1) % n;
        let a = ring[i].1;
        let b = ring[next].1;
        let span = if next == 0 { (b + 360.0) - a } else { b - a };
        let delta = wrap_360(target - a);
        if span > 1e-9 && delta <= span + 1e-9 {
            chosen = (ring[i].0, ring[next].0, delta.clamp(0.0, span), span);
            break;
        }
    }

    let (idx_a, idx_b, delta, span) = chosen;
    if span <= 1e-9 {
        point[idx_a] = 1.0;
    } else {
        let t = (delta / span).clamp(0.0, 1.0);
        let atten = gap_attenuation(span, t);
        point[idx_a] = (t * FRAC_PI_2).cos() * atten;
        point[idx_b] += (t * FRAC_PI_2).sin() * atten;
    }

    if place.spread <= 0.0 {
        return point;
    }

    let equal_p = 1.0 / n as f64;
    let s = place.spread;
    point
        .into_iter()
        .map(|g| ((1.0 - s) * (g * g) + s * equal_p).sqrt())
        .collect()
}

/// Smooth attenuation inside speaker gaps larger than [`GAP_THRESHOLD_DEG`], returning `1.0`
/// at both gap endpoints (`t = 0` and `t = 1`) with zero slope at the boundaries.
fn gap_attenuation(span: f64, t: f64) -> f64 {
    if span <= GAP_THRESHOLD_DEG {
        return 1.0;
    }
    let excess = ((span - GAP_THRESHOLD_DEG) / (360.0 - GAP_THRESHOLD_DEG)).clamp(0.0, 1.0);
    let dip = (t * PI).sin();
    1.0 - GAP_ATTEN_DEPTH * excess * dip * dip
}

/// Distance attenuation (`gain`) and brightness (`lowpass_hz`) for normalised depth `far`
/// (`0..=1`) and cover state `hidden`, matching [`crate::project::ambient_sound::hearing`].
#[must_use]
pub fn distance_hearing(far: f64, hidden: bool) -> (f64, f64) {
    let d = if far.is_finite() {
        far.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut gain = 1.0 - (1.0 - FARTHEST_GAIN) * d;
    let mut lowpass_hz = NEAREST_HZ * (FARTHEST_HZ / NEAREST_HZ).powf(d);
    if hidden {
        gain *= HIDDEN_GAIN;
        lowpass_hz = lowpass_hz.min(HIDDEN_HZ);
    }
    (gain, lowpass_hz)
}

/// Distance low-pass cutoff in Hz for normalised `far` (`0..=1`).
#[must_use]
pub fn lowpass_for_far(far: f64) -> f64 {
    distance_hearing(far, false).1
}

/// Maps normalised wall coordinates (`x` in `0..=1` left-to-right, `depth` in `0..=1`
/// near-to-far, `hidden` when occluded) into `(Place, gain, lowpass_hz)`.
///
/// The loudness (`gain`) and brightness (`lowpass_hz`) curves match
/// [`crate::project::ambient_sound::hearing`] so stereo shows maintain parity within `1 dB`.
#[must_use]
pub fn place_on_wall(x: f64, depth: f64, hidden: bool) -> (Place, f64, f64) {
    let x = if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let d = if depth.is_finite() {
        depth.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let round = (x * 2.0 - 1.0) * WALL_WIDTH * STEREO_ANGLE_DEG;
    let (gain, lowpass_hz) = distance_hearing(d, hidden);
    (Place::at(round, d), gain, lowpass_hz)
}

/// Speaker honesty notice for a single mono output.
pub const HONESTY_MONO: &str = "Single speaker detected (Mono) -- audio plays centered; connect stereo speakers or a surround system to hear sounds move across walls.";
/// Speaker honesty notice for a stereo pair.
pub const HONESTY_STEREO: &str =
    "Stereo (2.0) -- sounds pan cleanly Left to Right across mapped walls.";
/// Speaker honesty notice for 4.0 / 5.1 / 7.1 surround systems.
pub const HONESTY_SURROUND: &str =
    "Surround (360-degree) -- sounds localize front, left, right, and rear walls around the room.";

/// Detected or selected output channel topology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpeakerTopology {
    /// Single centered speaker (1.0).
    Mono,
    /// Standard left/right pair (2.0).
    #[default]
    Stereo,
    /// Four-corner quadraphonic (4.0).
    Surround40,
    /// Five directional speakers plus LFE subwoofer (5.1).
    Surround51,
    /// Seven directional speakers plus LFE subwoofer (7.1).
    Surround71,
}

const ROLES_51: [PcmSlotRole; 6] = [
    PcmSlotRole::FrontLeft,
    PcmSlotRole::FrontRight,
    PcmSlotRole::Center,
    PcmSlotRole::Lfe,
    PcmSlotRole::BackLeft,
    PcmSlotRole::BackRight,
];
const ROLES_71: [PcmSlotRole; 8] = [
    PcmSlotRole::FrontLeft,
    PcmSlotRole::FrontRight,
    PcmSlotRole::Center,
    PcmSlotRole::Lfe,
    PcmSlotRole::BackLeft,
    PcmSlotRole::BackRight,
    PcmSlotRole::SideLeft,
    PcmSlotRole::SideRight,
];

impl SpeakerTopology {
    /// All supported topologies in order.
    pub const ALL: [Self; 5] = [
        Self::Mono,
        Self::Stereo,
        Self::Surround40,
        Self::Surround51,
        Self::Surround71,
    ];

    /// Infers a speaker topology from an OS channel count and optional Windows channel mask.
    #[must_use]
    pub const fn from_channels_and_mask(channels: u16, _mask: u32) -> Self {
        match channels {
            1 => Self::Mono,
            4 => Self::Surround40,
            5 | 6 => Self::Surround51,
            7.. => Self::Surround71,
            _ => Self::Stereo,
        }
    }

    const fn spec(self) -> (usize, u32, &'static str, &'static [PcmSlotRole]) {
        use PcmSlotRole as R;
        match self {
            Self::Mono => (1, 0x0004, "Mono (1.0)", &[R::Mono]),
            Self::Stereo => (2, 0x0003, "Stereo (2.0)", &[R::FrontLeft, R::FrontRight]),
            Self::Surround40 => (
                4,
                0x0033,
                "Surround (4.0)",
                &[R::FrontLeft, R::FrontRight, R::BackLeft, R::BackRight],
            ),
            Self::Surround51 => (6, 0x003F, "Surround (5.1)", &ROLES_51),
            Self::Surround71 => (8, 0x063F, "Surround (7.1)", &ROLES_71),
        }
    }

    /// Total PCM channels written to the audio stream (1, 2, 4, 6, or 8).
    #[must_use]
    pub const fn pcm_channels(self) -> usize {
        self.spec().0
    }
    /// Windows `WAVEFORMATEXTENSIBLE` channel bitmask (`dwChannelMask`).
    #[must_use]
    pub const fn channel_mask(self) -> u32 {
        self.spec().1
    }
    /// True when the WAV stream must use `WAVE_FORMAT_EXTENSIBLE` (`> 2` channels).
    #[must_use]
    pub const fn is_extensible_wav(self) -> bool {
        self.pcm_channels() > 2
    }
    /// Short human-readable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        self.spec().2
    }
    /// Ordered hardware PCM channel roles matching WAV extensible channel order.
    #[must_use]
    pub const fn pcm_slot_roles(self) -> &'static [PcmSlotRole] {
        self.spec().3
    }

    /// Honest plain-English capability description for the UI.
    #[must_use]
    pub const fn honesty_notice(self) -> &'static str {
        match self {
            Self::Mono => HONESTY_MONO,
            Self::Stereo => HONESTY_STEREO,
            Self::Surround40 | Self::Surround51 | Self::Surround71 => HONESTY_SURROUND,
        }
    }
}

/// Role of one hardware PCM channel in standard WAV order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PcmSlotRole {
    /// Single mono speaker.
    Mono,
    /// Front left (`FL`).
    FrontLeft,
    /// Front right (`FR`).
    FrontRight,
    /// Front center (`C`).
    Center,
    /// Low-frequency effects subwoofer (`LFE`).
    Lfe,
    /// Back/surround left (`BL`).
    BackLeft,
    /// Back/surround right (`BR`).
    BackRight,
    /// Side left (`SL`).
    SideLeft,
    /// Side right (`SR`).
    SideRight,
}

impl PcmSlotRole {
    /// `(short_id, plain_name, default_7_1_angle)` metadata for this role.
    #[must_use]
    pub const fn meta(self) -> (&'static str, &'static str, f64) {
        match self {
            Self::Mono => ("M", "Main speaker", 0.0),
            Self::FrontLeft => ("FL", "Front left", -STEREO_ANGLE_DEG),
            Self::FrontRight => ("FR", "Front right", STEREO_ANGLE_DEG),
            Self::Center => ("C", "Center", 0.0),
            Self::Lfe => ("LFE", "Subwoofer (Low)", 0.0),
            Self::BackLeft => ("BL", "Back left", -150.0),
            Self::BackRight => ("BR", "Back right", 150.0),
            Self::SideLeft => ("SL", "Side left", -90.0),
            Self::SideRight => ("SR", "Side right", 90.0),
        }
    }

    /// Default horizontal azimuth in degrees for this role under `topology`.
    #[must_use]
    pub const fn default_angle_deg(self, topology: SpeakerTopology) -> f64 {
        match (self, topology) {
            (Self::FrontLeft, SpeakerTopology::Surround40) => -45.0,
            (Self::FrontRight, SpeakerTopology::Surround40) => 45.0,
            (Self::BackLeft, SpeakerTopology::Surround40) => -135.0,
            (Self::BackLeft, SpeakerTopology::Surround51) => -110.0,
            (Self::BackRight, SpeakerTopology::Surround40) => 135.0,
            (Self::BackRight, SpeakerTopology::Surround51) => 110.0,
            _ => self.meta().2,
        }
    }
}

/// Twelve named positions around the listener's seat (`0`, `+/-30`, ..., `180` deg): `(label, angle_deg)`.
pub const CLOCK_PLACES: [(&str, f64); 12] = [
    ("Front", 0.0),
    ("Front right", 30.0),
    ("Right front", 60.0),
    ("Right", 90.0),
    ("Right back", 120.0),
    ("Back right", 150.0),
    ("Behind", 180.0),
    ("Back left", -150.0),
    ("Left back", -120.0),
    ("Left", -90.0),
    ("Left front", -60.0),
    ("Front left", -30.0),
];

/// Closest named `(label, angle_deg)` from [`CLOCK_PLACES`] to `angle_deg`.
#[must_use]
pub fn nearest_clock_place(angle_deg: f64) -> (&'static str, f64) {
    let target = wrap_signed_deg(if angle_deg.is_finite() {
        angle_deg
    } else {
        0.0
    });
    *CLOCK_PLACES
        .iter()
        .min_by(|a, b| {
            wrap_signed_deg(a.1 - target)
                .abs()
                .total_cmp(&wrap_signed_deg(b.1 - target).abs())
        })
        .unwrap_or(&CLOCK_PLACES[0])
}

/// Which room wall the main speaker pair faces relative to the projected screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomWall {
    /// Speakers sit by the mapped front wall (`0 deg`).
    #[default]
    FrontWall,
    /// Speakers sit along the right wall (`+90 deg`).
    RightWall,
    /// Speakers sit on the rear/projector wall (`180 deg`).
    RearWall,
    /// Speakers sit along the left wall (`-90 deg`).
    LeftWall,
}

impl RoomWall {
    /// All four walls.
    pub const ALL: [Self; 4] = [
        Self::FrontWall,
        Self::RightWall,
        Self::RearWall,
        Self::LeftWall,
    ];

    /// Plain-English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::FrontWall => "Front wall (screen)",
            Self::RightWall => "Right wall",
            Self::RearWall => "Back wall (projector)",
            Self::LeftWall => "Left wall",
        }
    }

    /// Rotation offset in degrees.
    #[must_use]
    pub const fn azimuth_deg(self) -> f64 {
        match self {
            Self::FrontWall => 0.0,
            Self::RightWall => 90.0,
            Self::RearWall => 180.0,
            Self::LeftWall => -90.0,
        }
    }
}

fn default_level_one() -> f64 {
    1.0
}

/// One calibrated physical speaker in [`SpeakerSetup`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CalibratedSpeaker {
    /// Short identifier (`"FL"`, `"FR"`, `"C"`, `"LFE"`, `"BL"`, `"BR"`, `"SL"`, `"SR"`, `"M"`).
    pub id: String,
    /// Human-readable name (`"Front left"`, etc.).
    pub label: String,
    /// Output device name (`""` = default system device).
    pub device_name: String,
    /// Zero-based PCM channel index on the output stream.
    pub channel_index: usize,
    /// True when this channel is an LFE subwoofer.
    pub is_lfe: bool,
    /// Calibrated angle around the listener (`0` front, `+90` right, `+/-180` behind, `-90` left).
    pub angle_deg: f64,
    /// Per-speaker trim level (`0.0..=1.5`, default `1.0`).
    #[serde(default = "default_level_one")]
    pub level: f64,
    /// Excluded from panning ("Leave it out" / "I heard nothing").
    pub omitted: bool,
    /// Result from the latest knock check (`None` = untested).
    pub heard: Option<bool>,
}

impl Default for CalibratedSpeaker {
    fn default() -> Self {
        Self {
            id: "M".into(),
            label: "Main speaker".into(),
            device_name: String::new(),
            channel_index: 0,
            is_lfe: false,
            angle_deg: 0.0,
            level: 1.0,
            omitted: false,
            heard: None,
        }
    }
}

/// Complete calibrated speaker setup stored per machine (never inside show files).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeakerSetup {
    /// Channel topology (1.0, 2.0, 4.0, 5.1, or 7.1).
    pub topology: SpeakerTopology,
    /// Ordered list of physical speakers for each hardware PCM slot.
    pub speakers: Vec<CalibratedSpeaker>,
    /// Mirror left and right azimuths (when speakers sit reversed or opposite the screen).
    pub flip_lr: bool,
    /// Wall rotation offset when speakers sit beside another wall.
    pub wall_anchor: RoomWall,
    /// Spread front-stereo songs into surround speakers at `-6 dB` and `15 ms` delay.
    pub songs_all_round: bool,
    /// Output device names this profile belongs to.
    pub device_names: Vec<String>,
    /// True once the user finished knock calibration.
    pub calibrated: bool,
}

impl Default for SpeakerSetup {
    fn default() -> Self {
        Self::from_topology(SpeakerTopology::Stereo)
    }
}

impl SpeakerSetup {
    /// Builds an uncalibrated default setup for `topology`.
    #[must_use]
    pub fn from_topology(topology: SpeakerTopology) -> Self {
        Self::from_topology_and_devices(topology, &[])
    }

    /// Builds an uncalibrated default setup for `topology` and `devices`.
    #[must_use]
    pub fn from_topology_and_devices(topology: SpeakerTopology, devices: &[String]) -> Self {
        let dev = devices.first().cloned().unwrap_or_default();
        let speakers = topology
            .pcm_slot_roles()
            .iter()
            .enumerate()
            .map(|(idx, role)| {
                let (id, label, _) = role.meta();
                CalibratedSpeaker {
                    id: id.into(),
                    label: label.into(),
                    device_name: dev.clone(),
                    channel_index: idx,
                    is_lfe: matches!(role, PcmSlotRole::Lfe),
                    angle_deg: role.default_angle_deg(topology),
                    level: 1.0,
                    omitted: false,
                    heard: None,
                }
            })
            .collect();
        Self {
            topology,
            speakers,
            flip_lr: false,
            wall_anchor: RoomWall::FrontWall,
            songs_all_round: false,
            device_names: canonical_devices(devices),
            calibrated: false,
        }
    }

    /// Effective horizontal angle in `[-180, 180)` after applying `wall_anchor` and `flip_lr`.
    #[must_use]
    pub fn effective_angle(&self, sp: &CalibratedSpeaker) -> f64 {
        let base = if sp.angle_deg.is_finite() {
            sp.angle_deg
        } else {
            0.0
        };
        let rotated = base + self.wall_anchor.azimuth_deg();
        wrap_signed_deg(if self.flip_lr { -rotated } else { rotated })
    }

    /// Active directional [`Layout`] paired with `(pcm_channel_index, level)` for each speaker.
    #[must_use]
    pub fn to_directional_layout(&self) -> (Layout, Vec<(usize, f32)>) {
        let mut speakers = Vec::new();
        let mut map = Vec::new();
        for sp in &self.speakers {
            if sp.omitted || sp.is_lfe {
                continue;
            }
            let lvl = if sp.level.is_finite() {
                sp.level.clamp(0.0, 1.5) as f32
            } else {
                1.0
            };
            speakers.push(Speaker::new(sp.id.clone(), self.effective_angle(sp)));
            map.push((sp.channel_index, lvl));
        }
        (Layout::custom(speakers), map)
    }

    /// Multi-channel VBAP panning gains indexed by hardware PCM channel (`0..pcm_channels`).
    /// LFE and omitted speakers always receive `0.0` directional gain.
    #[must_use]
    pub fn vbap_pcm_gains(&self, place: Place) -> Vec<f64> {
        let pcm_ch = self.topology.pcm_channels().max(
            self.speakers
                .iter()
                .map(|s| s.channel_index + 1)
                .max()
                .unwrap_or(0),
        );
        let mut out = vec![0.0_f64; pcm_ch];
        let (layout, map) = self.to_directional_layout();
        if layout.speakers.is_empty() {
            return out;
        }
        for ((ch_idx, level), gain) in map.into_iter().zip(shares(place, &layout)) {
            if ch_idx < out.len() {
                out[ch_idx] += gain * f64::from(level);
            }
        }
        out
    }

    /// True when this is a standard untouched stereo pair.
    #[must_use]
    pub fn is_plain_stereo(&self) -> bool {
        self.topology == SpeakerTopology::Stereo
            && !self.flip_lr
            && self.wall_anchor == RoomWall::FrontWall
            && self.speakers.len() == 2
            && self
                .speakers
                .iter()
                .all(|s| !s.omitted && (s.level - 1.0).abs() < 1e-3)
            && (self.speakers[0].angle_deg + STEREO_ANGLE_DEG).abs() < 1.0
            && (self.speakers[1].angle_deg - STEREO_ANGLE_DEG).abs() < 1.0
    }
}

/// Canonicalizes a slice of output device names (trimmed, sorted, deduplicated).
#[must_use]
pub fn canonical_devices(devices: &[String]) -> Vec<String> {
    let mut out: Vec<String> = devices
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Folds a single multi-channel `frame` down to stereo `[L, R]` using ITU-R BS.775 weights
/// (`0.707` for center and surrounds; LFE omitted for meter/beat/recorder parity).
#[must_use]
pub fn downmix_frame_to_stereo(frame: &[f32], topology: SpeakerTopology) -> [f32; 2] {
    const W: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let at = |idx: usize| frame.get(idx).copied().unwrap_or(0.0);
    let (l, r) = match topology {
        SpeakerTopology::Mono => (at(0), at(0)),
        SpeakerTopology::Stereo => (at(0), at(1)),
        SpeakerTopology::Surround40 => (at(0) + W * at(2), at(1) + W * at(3)),
        SpeakerTopology::Surround51 => {
            (at(0) + W * at(2) + W * at(4), at(1) + W * at(2) + W * at(5))
        }
        SpeakerTopology::Surround71 => (
            at(0) + W * at(2) + W * (at(4) + at(6)),
            at(1) + W * at(2) + W * (at(5) + at(7)),
        ),
    };
    [l.clamp(-1.0, 1.0), r.clamp(-1.0, 1.0)]
}

/// Safely folds stereo `(l, r)` to mono without clipping (`0.5 * (l + r)`).
#[must_use]
pub fn downmix_stereo_to_mono_safe(l: f32, r: f32) -> f32 {
    (0.5 * (l + r)).clamp(-1.0, 1.0)
}

/// Safely folds a multi-channel `frame` down to mono without clipping.
#[must_use]
pub fn downmix_frame_to_mono(frame: &[f32], topology: SpeakerTopology) -> f32 {
    let [l, r] = downmix_frame_to_stereo(frame, topology);
    downmix_stereo_to_mono_safe(l, r)
}

#[path = "room_sound_active.rs"]
mod active;
pub use active::{
    active_room_layout, active_speaker_setup, active_speaker_setup_version,
    set_active_speaker_setup,
};

#[cfg(test)]
#[allow(clippy::float_cmp)]
#[path = "room_sound_tests.rs"]
mod tests;
