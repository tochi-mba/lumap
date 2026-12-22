//! The lights of the Library: what a light is, how warm it burns and how it lives.
//!
//! A light is a [`SourceKind::Solid`] with an entry of its own in `Project::extra["solid_light"]`,
//! so an older lumap still opens the show (it draws the light with a soft edge). An entry without
//! a `shape` was saved before lights had shapes and keeps the look it had.
//!
//! The picture on the wall and the lamp in a hand both ask here for the colour and the flicker,
//! which is why they agree.

use crate::params::ParamValue;
use crate::project::{Project, SourceKind};

/// The kind of table [`Project::extra`] is.
pub type ExtraTable = toml::Table;

/// Key under [`Project::extra`] holding the lights' settings by source id.
pub const LIGHTS_EXTRA_KEY: &str = "solid_light";
/// The warmest light, in kelvin (deep candlelight).
pub const MIN_WARMTH_K: f32 = 1800.0;
/// The coolest light, in kelvin (neutral daylight).
pub const MAX_WARMTH_K: f32 = 6500.0;
/// The warmth of a light nobody chose one for, in kelvin.
pub const DEFAULT_WARMTH_K: f32 = 3000.0;
/// The widest soft edge, as a percentage of the shorter side: [`LightSettings::softness`] 1.
pub const MAX_SOFT_EDGE_PCT: f32 = 40.0;
/// The soft edge of a light nobody chose one for, as a percentage of the shorter side.
pub const DEFAULT_SOFT_EDGE_PCT: f32 = 15.0;
/// How warm a light makes itself when the evening wind-down is on, in kelvin.
pub const NIGHT_WARMTH_K: f32 = 2200.0;

/// What kind of light a surface holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LightShape {
    /// The flat, soft-edged light of shows saved before lights had shapes.
    #[default]
    Flat,
    /// A hot middle that falls away on every side.
    Lamplight,
    /// A shaded lamp: light thrown up and down, the shade's dark band between.
    TableLamp,
    /// A candle just out of sight.
    CandleGlow,
    /// A picture light above, washing down.
    PictureLight,
    /// An even wash with no hot middle.
    SoftWash,
}

impl LightShape {
    /// The lights the Library offers, in its order.
    pub const OFFERED: [Self; 5] = [
        Self::Lamplight,
        Self::TableLamp,
        Self::CandleGlow,
        Self::PictureLight,
        Self::SoftWash,
    ];

    /// The name a person reads.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Flat => "Flat light",
            Self::Lamplight => "Lamplight",
            Self::TableLamp => "Table lamp",
            Self::CandleGlow => "Candle glow",
            Self::PictureLight => "Picture light",
            Self::SoftWash => "Soft wash",
        }
    }

    /// What a person gets, in one sentence.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::Flat => "One even colour with a soft edge.",
            Self::Lamplight => "A lamp close to the wall, bright in the middle and fading away.",
            Self::TableLamp => "A shaded lamp, throwing light up and down the wall.",
            Self::CandleGlow => "A candle just out of sight, flickering on the wall.",
            Self::PictureLight => "Light falling from above, as over a picture.",
            Self::SoftWash => "An even, quiet glow over the whole surface.",
        }
    }

    /// The name in the show file, and the start of a new light's id.
    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Lamplight => "lamplight",
            Self::TableLamp => "table-lamp",
            Self::CandleGlow => "candle-glow",
            Self::PictureLight => "picture-light",
            Self::SoftWash => "soft-wash",
        }
    }

    /// The shape a show file names. A name this lumap does not know is a flat light.
    #[must_use]
    pub fn from_slug(slug: &str) -> Self {
        Self::OFFERED
            .into_iter()
            .find(|s| s.slug() == slug)
            .unwrap_or_default()
    }

    /// The warmth a new one starts with, in kelvin.
    #[must_use]
    pub const fn warmth_k(self) -> f32 {
        match self {
            Self::Lamplight | Self::TableLamp => 2700.0,
            Self::CandleGlow => 2400.0,
            Self::Flat | Self::PictureLight | Self::SoftWash => DEFAULT_WARMTH_K,
        }
    }

    /// How much cooler-burning (redder) the faint far light is than the middle.
    const fn far_ratio(self) -> f32 {
        match self {
            Self::Flat => 1.0,
            Self::Lamplight | Self::TableLamp => 0.815,
            Self::CandleGlow => 0.79,
            Self::PictureLight | Self::SoftWash => 0.9,
        }
    }

    /// How the light lives at `seconds`. The same second always gives the same answer; `calm`
    /// (reduced motion) holds it still.
    #[must_use]
    pub fn life(self, seconds: f64, calm: bool) -> Life {
        let t = if seconds.is_finite() { seconds } else { 0.0 };
        let turn = |period: f64| (std::f64::consts::TAU * t / period).sin();
        match self {
            Self::Flat | Self::PictureLight => Life::STILL,
            Self::CandleGlow if calm => Life {
                level: 0.86,
                ..Life::STILL
            },
            _ if calm => Life::STILL,
            Self::Lamplight | Self::TableLamp => Life {
                level: (0.985 + 0.0085 * turn(25.0) + 0.0065 * turn(39.7)) as f32,
                ..Life::STILL
            },
            Self::SoftWash => Life {
                level: (0.96 + 0.04 * turn(60.0)) as f32,
                ..Life::STILL
            },
            Self::CandleGlow => candle(t),
        }
    }
}

/// A light at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    /// How bright against its own full, in linear light, `0..=1`.
    pub level: f32,
    /// How far its middle has drifted to the right, in shorter sides.
    pub dx: f32,
    /// How far its middle has drifted down, in shorter sides.
    pub dy: f32,
}

impl Life {
    /// Full and not moving.
    pub const STILL: Self = Self {
        level: 1.0,
        dx: 0.0,
        dy: 0.0,
    };
}

/// Seconds in which a candle ducks at most once.
const DUCK_EVERY: f64 = 30.0;

fn candle(t: f64) -> Life {
    let mut level =
        0.86 + 0.07 * (5.3 * t).sin() + 0.04 * (11.7 * t + 1.1).sin() + 0.03 * (1.9 * t).cos();
    // Now and then a draught: down in a third of a second, back in about one.
    let cell = (t / DUCK_EVERY).floor();
    let at = DUCK_EVERY * 0.2 + DUCK_EVERY * 0.6 * hash(cell);
    let since = t - cell * DUCK_EVERY - at;
    if (0.0..1.5).contains(&since) {
        let down = ease(since / 0.35);
        let back = ease((since - 0.35) / 1.15);
        level -= 0.26 * (down - back);
    }
    Life {
        level: level.clamp(0.0, 1.0) as f32,
        dx: (0.008 * (1.3 * t).sin() + 0.004 * (3.1 * t + 0.7).sin()) as f32,
        dy: (0.014 * (1.7 * t + 2.0).sin() + 0.006 * (4.3 * t).sin()) as f32,
    }
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A number in `0..1` that a whole number always gives.
fn hash(n: f64) -> f64 {
    ((n * 12.9898 + 4.1414).sin() * 43_758.545).rem_euclid(1.0)
}

/// One light's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSettings {
    /// What kind of light it is.
    pub shape: LightShape,
    /// How warm it burns at full, in kelvin.
    pub warmth_k: f32,
    /// Its soft edge as a percentage of the shorter side; [`Self::softness`] is the same dial
    /// from 0 to 1.
    pub soft_edge_pct: f32,
    /// How bright it looks, `0..=1`.
    pub brightness: f32,
    /// The controllers glow as this light does.
    pub match_controllers: bool,
}

impl Default for LightSettings {
    fn default() -> Self {
        Self {
            shape: LightShape::Flat,
            warmth_k: DEFAULT_WARMTH_K,
            soft_edge_pct: DEFAULT_SOFT_EDGE_PCT,
            brightness: 1.0,
            match_controllers: false,
        }
    }
}

impl LightSettings {
    /// A plain colour: no warmth and no soft edge.
    #[must_use]
    pub const fn flat() -> Self {
        Self {
            shape: LightShape::Flat,
            warmth_k: MAX_WARMTH_K,
            soft_edge_pct: 0.0,
            brightness: 1.0,
            match_controllers: false,
        }
    }

    /// A new light of `shape`, as the Library makes it.
    #[must_use]
    pub const fn new(shape: LightShape) -> Self {
        Self {
            shape,
            warmth_k: shape.warmth_k(),
            soft_edge_pct: MAX_SOFT_EDGE_PCT / 2.0,
            brightness: 1.0,
            match_controllers: false,
        }
    }

    /// How soft it is, `0..=1`.
    #[must_use]
    pub fn softness(&self) -> f32 {
        self.soft_edge_pct / MAX_SOFT_EDGE_PCT
    }

    /// The settings with every number in its range.
    #[must_use]
    pub fn sanitised(self) -> Self {
        let within = |v: f32, low: f32, high: f32, or: f32| {
            if v.is_finite() {
                v.clamp(low, high)
            } else {
                or
            }
        };
        Self {
            warmth_k: within(self.warmth_k, MIN_WARMTH_K, MAX_WARMTH_K, DEFAULT_WARMTH_K),
            soft_edge_pct: within(
                self.soft_edge_pct,
                0.0,
                MAX_SOFT_EDGE_PCT,
                DEFAULT_SOFT_EDGE_PCT,
            ),
            brightness: within(self.brightness, 0.0, 1.0, 1.0),
            ..self
        }
    }

    /// The settings of `source_id`, when it is a light.
    #[must_use]
    pub fn read(project: &Project, source_id: &str) -> Option<Self> {
        let entry = project
            .extra
            .get(LIGHTS_EXTRA_KEY)?
            .get(source_id)?
            .as_table()?;
        let number = |key: &str, or: f32| {
            entry
                .get(key)
                .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64)))
                .map_or(or, |v| v as f32)
        };
        Some(
            Self {
                shape: entry
                    .get("shape")
                    .and_then(toml::Value::as_str)
                    .map_or(LightShape::Flat, LightShape::from_slug),
                warmth_k: number("warmth_k", DEFAULT_WARMTH_K),
                soft_edge_pct: number("soft_edge_pct", DEFAULT_SOFT_EDGE_PCT),
                brightness: number("brightness", 1.0),
                match_controllers: entry
                    .get("match_controllers")
                    .and_then(toml::Value::as_bool)
                    .unwrap_or(false),
            }
            .sanitised(),
        )
    }

    /// Writes the settings of `source_id`. Anything else a newer lumap keeps there stays.
    pub fn write(self, project: &mut Project, source_id: &str) {
        let clean = self.sanitised();
        let lights = project
            .extra
            .entry(LIGHTS_EXTRA_KEY)
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        if !lights.is_table() {
            *lights = toml::Value::Table(toml::Table::new());
        }
        let Some(lights) = lights.as_table_mut() else {
            return;
        };
        let mut entry = lights
            .get(source_id)
            .and_then(|v| v.as_table().cloned())
            .unwrap_or_default();
        entry.insert("warmth_k".into(), f64::from(clean.warmth_k).into());
        entry.insert(
            "soft_edge_pct".into(),
            f64::from(clean.soft_edge_pct).into(),
        );
        // What an old light never had is written once it is there to say.
        if clean.shape != LightShape::Flat {
            entry.insert("shape".into(), clean.shape.slug().into());
        }
        if clean.brightness < 1.0 || entry.contains_key("brightness") {
            entry.insert("brightness".into(), f64::from(clean.brightness).into());
        }
        if clean.match_controllers {
            entry.insert("match_controllers".into(), true.into());
        } else {
            entry.remove("match_controllers");
        }
        lights.insert(source_id.to_string(), toml::Value::Table(entry));
    }

    /// Reads `/source/<id>/<param>`.
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        match rest {
            ["brightness"] => Some(ParamValue::Number(f64::from(self.brightness))),
            ["warmth"] => Some(ParamValue::Number(f64::from(self.warmth_k))),
            ["softness"] => Some(ParamValue::Number(f64::from(self.softness()))),
            ["match_controllers"] => Some(ParamValue::Bool(self.match_controllers)),
            _ => None,
        }
    }

    /// Writes `/source/<id>/<param>`: `None` for an address a light does not have, `false` for a
    /// value it cannot take.
    pub fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        let number = |low: f32, high: f32| {
            value
                .as_f64()
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(f64::from(low), f64::from(high)) as f32)
        };
        Some(match rest {
            ["brightness"] => number(0.0, 1.0).map(|v| self.brightness = v).is_some(),
            ["warmth"] => number(MIN_WARMTH_K, MAX_WARMTH_K)
                .map(|v| self.warmth_k = v)
                .is_some(),
            ["softness"] => number(0.0, 1.0)
                .map(|v| self.soft_edge_pct = v * MAX_SOFT_EDGE_PCT)
                .is_some(),
            ["match_controllers"] => value
                .as_bool()
                .map(|on| self.match_controllers = on)
                .is_some(),
            _ => return None,
        })
    }

    /// The light's colours and level, with the evening's `night` warmth when it is on.
    #[must_use]
    pub fn burn(&self, night: Option<f32>) -> Burn {
        let clean = self.sanitised();
        let level = clean.brightness.powf(DIAL_CURVE);
        // A filament turned down burns redder.
        let mut kelvin = if clean.warmth_k > DIM_WARMTH_K {
            DIM_WARMTH_K + (clean.warmth_k - DIM_WARMTH_K) * level.powf(DIM_POWER)
        } else {
            clean.warmth_k
        };
        if let Some(night) = night.filter(|n| n.is_finite() && *n > 0.0) {
            let slide = (night / 0.5).min(1.0);
            kelvin += (kelvin.min(NIGHT_WARMTH_K) - kelvin) * slide;
        }
        let far = (kelvin * clean.shape.far_ratio())
            .max(MIN_WARMTH_K)
            .min(kelvin);
        Burn {
            level,
            hot: kelvin_to_rgb(kelvin).map(decode),
            far: kelvin_to_rgb(far).map(decode),
        }
    }

    /// The colour a lamp in the hand takes to match this light at one moment, `0..=1` a channel:
    /// the light's own middle, `share` of it for how far the surface is turned down.
    #[must_use]
    pub fn in_hand(&self, tint: [f32; 4], life: Life, share: f32, night: Option<f32>) -> [f32; 3] {
        let burn = self.burn(night);
        let share = if share.is_finite() {
            share.clamp(0.0, 1.0)
        } else {
            0.0
        };
        std::array::from_fn(|c| {
            encode(burn.hot[c] * burn.level * life.level) * tint[c].clamp(0.0, 1.0) * share
        })
    }
}

/// The dial's curve: half way looks half as bright.
const DIAL_CURVE: f32 = 2.2;
/// The kelvin a light slides towards as it is turned down.
const DIM_WARMTH_K: f32 = 1900.0;
const DIM_POWER: f32 = 0.2;

/// What a light gives off, in linear light.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Burn {
    /// How bright, `0..=1`.
    pub level: f32,
    /// The colour of its middle.
    pub hot: [f32; 3],
    /// The colour of its faint far light.
    pub far: [f32; 3],
}

/// What the evening wind-down takes from green and blue on the way to the projector at `warmth`,
/// as `[red, green, blue]` multipliers. A light that warmed itself divides by these, so the tint
/// is not laid on it twice. `lumap-render`'s `amber_gain` is the same rule, held there by a test.
#[must_use]
pub fn evening_tint(warmth: f32) -> [f32; 3] {
    let w = if warmth.is_finite() {
        warmth.clamp(0.0, 1.0)
    } else {
        0.0
    };
    [1.0, 1.0 - 0.28 * w, 1.0 - 0.78 * w]
}

/// Linear light to the picture's encoded value.
#[must_use]
pub fn encode(linear: f32) -> f32 {
    let v = linear.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// The picture's encoded value to linear light.
#[must_use]
pub fn decode(encoded: f32) -> f32 {
    let v = encoded.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// The colour of `kelvin` (`1800..=6500`) as encoded `[red, green, blue]`, with 6500 K as white.
#[must_use]
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
    let k = if kelvin.is_finite() {
        kelvin.clamp(MIN_WARMTH_K, MAX_WARMTH_K)
    } else {
        DEFAULT_WARMTH_K
    };
    let temp = k / 100.0;
    let green = |temp: f32| (99.470_8 * temp.ln() - 161.119_57) / 255.0;
    let blue = |temp: f32| (138.517_73 * (temp - 10.0).max(1.0).ln() - 305.044_8) / 255.0;
    let g = green(temp).clamp(0.0, 1.0);
    let b = if temp >= 65.0 {
        1.0
    } else if temp <= 19.0 {
        blue(temp).clamp(0.0, 0.20)
    } else {
        blue(temp).clamp(0.0, 1.0)
    };
    [
        1.0,
        (g / green(65.0).clamp(0.01, 1.0)).clamp(0.0, 1.0),
        (b / blue(65.0).clamp(0.01, 1.0)).clamp(0.0, 1.0),
    ]
}

/// Makes `source_id` a plain colour again, when it was a light.
pub fn forget_light(project: &mut Project, source_id: &str) {
    if let Some(lights) = project
        .extra
        .get_mut(LIGHTS_EXTRA_KEY)
        .and_then(toml::Value::as_table_mut)
    {
        lights.remove(source_id);
        if lights.is_empty() {
            project.extra.remove(LIGHTS_EXTRA_KEY);
        }
    }
}

/// Whether anything shows the light `source_id`: a surface, a room view or an ambient piece.
#[must_use]
pub fn light_in_use(project: &Project, source_id: &str) -> bool {
    project.source_in_use(source_id)
        || project
            .ambient
            .pieces
            .iter()
            .any(|p| p.source == source_id || p.layers.iter().any(|l| l.source == source_id))
}

/// The settings of `source_id` when it is a light: a solid colour with an entry of its own.
#[must_use]
pub fn light_of(project: &Project, source_id: &str) -> Option<LightSettings> {
    let kind = &project.source(source_id)?.kind;
    matches!(kind, SourceKind::Solid { .. })
        .then(|| LightSettings::read(project, source_id))
        .flatten()
}

/// Reads `/source/<source_id>/<rest>` when it is a light's.
#[must_use]
pub fn light_param(project: &Project, source_id: &str, rest: &[&str]) -> Option<ParamValue> {
    light_of(project, source_id)?.param(rest)
}

/// Writes `/source/<source_id>/<rest>` when it is a light's; see [`LightSettings::apply`]. The
/// controllers match one light at a time, so asking for this one lets go of the others.
pub fn apply_light(
    project: &mut Project,
    source_id: &str,
    rest: &[&str],
    value: &ParamValue,
) -> Option<bool> {
    let mut light = light_of(project, source_id)?;
    let ok = light.apply(rest, value)?;
    if ok {
        if light.match_controllers && rest == ["match_controllers"] {
            let others: Vec<String> = project
                .sources
                .iter()
                .filter(|s| s.id != source_id)
                .map(|s| s.id.clone())
                .collect();
            for id in others {
                if let Some(mut other) = light_of(project, &id).filter(|l| l.match_controllers) {
                    other.match_controllers = false;
                    other.write(project, &id);
                }
            }
        }
        light.write(project, source_id);
    }
    Some(ok)
}

/// What a cue stores and fades of a light.
pub const LIGHT_CUE_PARAMS: [&str; 3] = ["brightness", "warmth", "softness"];

/// The light `source_id` as a cue sees it: `None` for one that belongs to an ambient piece,
/// which is the room's and not the show's.
#[must_use]
pub fn light_in_cues(project: &Project, source_id: &str) -> Option<LightSettings> {
    if source_id.starts_with(crate::project::OWN_SOURCE) {
        return None;
    }
    light_of(project, source_id)
}

/// The one light the controllers are asked to match: the first that says so.
#[must_use]
pub fn matched_light(project: &Project) -> Option<(&str, [f32; 4], LightSettings)> {
    let lights = project.extra.get(LIGHTS_EXTRA_KEY)?.as_table()?;
    project.sources.iter().find_map(|s| {
        let SourceKind::Solid { color } = s.kind else {
            return None;
        };
        lights.get(&s.id)?;
        let light = LightSettings::read(project, &s.id)?;
        light
            .match_controllers
            .then_some((s.id.as_str(), color, light))
    })
}

#[cfg(test)]
#[path = "lamps_tests.rs"]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;
