//! What a pet looks like: its kind, the parts that mix, its colours, what it is made of and
//! what it wears.
//!
//! A [`PetLook`] holds only what somebody chose. Every part is optional and falls back to the
//! kind's own, and a choice that does not fit the kind it is on now (gills on a cat) is kept
//! but not used, so changing the kind and back loses nothing. [`PetBuild`] is the answer after
//! that sorting out: the one thing a drawing needs to read.

use super::{PetConfig, PetPose};
use crate::params::ParamValue;
use serde::{Deserialize, Serialize};

/// The longest name a pet can have, in characters.
pub const NAME_MAX: usize = 24;
/// How high a new pet stands, as a share of its picture's shorter side.
pub const NEW_SCALE: f64 = 0.3;
/// How fast a new pet walks, in picture widths per second.
pub const NEW_PATROL: f64 = 0.09;
/// The word at `/source/<id>/kind` for the first Mote, drawn as it always was.
pub const CLASSIC: &str = "classic";
/// The word that gives a part back to the kind (`/source/<id>/ears own`).
pub const OWN: &str = "own";

/// Sizes a pet can be picked in, smallest first: the name and [`PetConfig::scale`].
pub const SIZES: [(&str, f64); 5] = [
    ("Baby", 0.14),
    ("Small", 0.21),
    ("Medium", NEW_SCALE),
    ("Big", 0.4),
    ("Giant", 0.5),
];

/// Writes an enum whose choices each have one name: shown to people as it is, and in lower
/// case as the word a parameter address takes.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($(#[$vdoc:meta])* $variant:ident = $label:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name {
            $($(#[$vdoc])* $variant,)+
        }

        impl $name {
            /// Every choice, in the order they are shown.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// The name people read.
            #[must_use]
            pub const fn label(self) -> &'static str {
                match self { $(Self::$variant => $label,)+ }
            }

            /// The choice called `s`, in any case, with spaces, dashes or underscores.
            #[must_use]
            pub fn parse(s: &str) -> Option<Self> {
                let plain = |s: &str| s.trim().to_ascii_lowercase().replace(['_', '-'], " ");
                let want = plain(s);
                Self::ALL.iter().copied().find(|c| plain(c.label()) == want)
            }
        }
    };
}

choices! {
    /// The kinds of pet, each with its own outline, way of moving and one habit.
    PetKind {
        /// The first pet: a small creature with a light on the tip of its tail.
        Mote = "Mote",
        /// Pointed ears, an upright tail, a long stretch now and then.
        Cat = "Cat",
        /// Hanging ears and a muzzle; chases its own tail.
        Dog = "Dog",
        /// Long ears, a round tail; hops.
        Bunny = "Bunny",
        /// Small wings, horns and a light in its throat.
        Dragon = "Dragon",
        /// Huge eyes; hops, and turns its head right round.
        Owl = "Owl",
        /// Six feathery gills that wave.
        Axolotl = "Axolotl",
        /// A drop of jelly that squashes and jumps.
        Slime = "Slime",
        /// Floats, and thins out until you see through it.
        Ghost = "Ghost",
        /// Reaches along arm over arm.
        Octopus = "Octopus",
        /// A square head with an aerial on it.
        Robot = "Robot",
    }
}

choices! {
    /// What stands on its head.
    PetEars {
        /// A bare head.
        None = "None",
        /// Like a cat's.
        Pointed = "Pointed",
        /// Upright and rounded, like the first Mote's.
        Oval = "Oval",
        /// Like a bear's.
        Round = "Round",
        /// Hanging, like a hound's.
        Floppy = "Floppy",
        /// Like a rabbit's.
        Long = "Long",
        /// An owl's feathers.
        Tufts = "Tufts",
        /// Two horns.
        Horns = "Horns",
        /// Three feathery gills each side.
        Gills = "Gills",
        /// An aerial with a light on it.
        Antenna = "Aerial",
    }
}

choices! {
    /// Its tail.
    PetTail {
        /// No tail.
        None = "None",
        /// Thin, with a light on the tip.
        Light = "Light tip",
        /// Long and thin.
        Slim = "Slim",
        /// Thick and soft.
        Bushy = "Bushy",
        /// Curled over the back.
        Curl = "Curl",
        /// A round tuft.
        Puff = "Puff",
        /// Thick at the root, with an arrow at the end.
        Arrow = "Arrow",
        /// A flat fin.
        Fin = "Fin",
    }
}

choices! {
    /// Its eyes.
    PetEyes {
        /// Big and dark with a glint.
        Round = "Round",
        /// An upright slit, like a cat's.
        Slit = "Slit",
        /// Dark with a star in it.
        Sparkle = "Sparkle",
        /// Half closed.
        Dreamy = "Dreamy",
        /// Two lights, with no dark middle.
        Glow = "Glowing",
    }
}

choices! {
    /// The marks on it, in its second colour.
    PetPattern {
        /// None.
        Plain = "Plain",
        /// Round spots.
        Spots = "Spots",
        /// Stripes across its back.
        Stripes = "Stripes",
        /// A few large patches.
        Patches = "Patches",
        /// Small stars, in its glow colour.
        Stars = "Stars",
    }
}

choices! {
    /// What it is made of.
    PetMade {
        /// Its own covering: fur, feathers, scales, jelly, metal.
        Fur = "Fur",
        /// Light: bright edges you can see into.
        Light = "Light",
        /// A drawing in neon tube.
        Neon = "Neon line",
    }
}

choices! {
    /// What it wears on its head.
    PetHat {
        /// Nothing.
        None = "None",
        /// A striped cone.
        Party = "Party hat",
        /// A top hat.
        Top = "Top hat",
        /// A knitted hat with a bobble.
        Beanie = "Woolly hat",
        /// A gold crown.
        Crown = "Crown",
        /// Tall, with a brim.
        Wizard = "Wizard hat",
    }
}

choices! {
    /// What it wears round its neck.
    PetNeck {
        /// Nothing.
        None = "None",
        /// A scarf with a hanging end.
        Scarf = "Scarf",
        /// A collar with a round tag.
        Collar = "Collar",
        /// A bow tie.
        Bow = "Bow tie",
    }
}

/// What a kind is by itself: the parts and colours it has until somebody picks others.
struct Own {
    ears: PetEars,
    tail: PetTail,
    eyes: PetEyes,
    pattern: PetPattern,
    main: [f32; 3],
    second: [f32; 3],
    glow: [f32; 3],
}

impl PetKind {
    const fn own(self) -> Own {
        use {PetEars as E, PetEyes as Y, PetPattern as P, PetTail as T};
        let (ears, tail, eyes, pattern) = match self {
            Self::Mote => (E::Oval, T::Light, Y::Round, P::Plain),
            Self::Cat => (E::Pointed, T::Slim, Y::Slit, P::Stripes),
            Self::Dog => (E::Floppy, T::Bushy, Y::Round, P::Patches),
            Self::Bunny => (E::Long, T::Puff, Y::Round, P::Plain),
            Self::Dragon => (E::Horns, T::Arrow, Y::Slit, P::Plain),
            Self::Owl => (E::Tufts, T::None, Y::Round, P::Plain),
            Self::Axolotl => (E::Gills, T::Fin, Y::Round, P::Plain),
            Self::Slime | Self::Ghost => (E::None, T::None, Y::Round, P::Plain),
            Self::Octopus => (E::None, T::None, Y::Round, P::Spots),
            Self::Robot => (E::Antenna, T::None, Y::Glow, P::Plain),
        };
        let (main, second, glow) = match self {
            Self::Mote => ([1.0, 0.76, 0.34], [1.0, 0.93, 0.72], [1.0, 0.86, 0.45]),
            Self::Cat => ([1.0, 0.56, 0.2], [1.0, 0.84, 0.6], [0.55, 1.0, 0.5]),
            Self::Dog => ([0.98, 0.74, 0.46], [1.0, 0.94, 0.84], [1.0, 0.6, 0.3]),
            Self::Bunny => ([0.98, 0.82, 0.9], [1.0, 0.95, 0.94], [1.0, 0.7, 0.85]),
            Self::Dragon => ([0.3, 0.92, 0.52], [1.0, 0.86, 0.42], [1.0, 0.55, 0.15]),
            Self::Owl => ([0.68, 0.56, 1.0], [1.0, 0.9, 0.76], [1.0, 0.78, 0.3]),
            Self::Axolotl => ([1.0, 0.66, 0.78], [1.0, 0.42, 0.58], [1.0, 0.5, 0.7]),
            Self::Slime => ([0.36, 0.95, 0.5], [0.8, 1.0, 0.6], [0.5, 1.0, 0.6]),
            Self::Ghost => ([0.88, 0.95, 1.0], [0.62, 0.76, 1.0], [0.55, 0.75, 1.0]),
            Self::Octopus => ([1.0, 0.44, 0.36], [1.0, 0.76, 0.55], [1.0, 0.5, 0.65]),
            Self::Robot => ([0.5, 0.82, 0.95], [0.95, 0.97, 1.0], [0.3, 1.0, 0.95]),
        };
        Own {
            ears,
            tail,
            eyes,
            pattern,
            main,
            second,
            glow,
        }
    }

    /// Its own colour, before anybody picks another.
    #[must_use]
    pub const fn colour(self) -> [f32; 3] {
        self.own().main
    }

    /// What can stand on this kind's head. One choice or none means there is nothing to pick.
    #[must_use]
    pub const fn ears(self) -> &'static [PetEars] {
        use PetEars as E;
        match self {
            Self::Mote | Self::Cat | Self::Dog | Self::Bunny => {
                &[E::Oval, E::Pointed, E::Round, E::Floppy, E::Long, E::Horns]
            }
            Self::Dragon => &[E::Horns, E::Pointed, E::Long],
            Self::Owl => &[E::Tufts, E::Horns, E::None],
            Self::Axolotl => &[E::Gills],
            Self::Slime | Self::Ghost => &[E::None, E::Pointed, E::Round, E::Horns, E::Antenna],
            Self::Octopus => &[E::None, E::Pointed, E::Horns, E::Antenna],
            Self::Robot => &[E::Antenna, E::Pointed, E::Round, E::None],
        }
    }

    /// The tails this kind can have.
    #[must_use]
    pub const fn tails(self) -> &'static [PetTail] {
        use PetTail as T;
        match self {
            Self::Mote | Self::Cat | Self::Dog | Self::Bunny | Self::Dragon => {
                &[T::Light, T::Slim, T::Bushy, T::Curl, T::Puff, T::Arrow]
            }
            Self::Axolotl => &[T::Fin],
            Self::Owl | Self::Slime | Self::Ghost | Self::Octopus | Self::Robot => &[T::None],
        }
    }

    /// What this kind can wear round its neck: nothing where it has no neck.
    #[must_use]
    pub const fn necks(self) -> &'static [PetNeck] {
        match self {
            Self::Slime | Self::Octopus => &[PetNeck::None],
            _ => PetNeck::ALL,
        }
    }

    /// What its own covering is called, where [`PetMade::Fur`] is offered.
    #[must_use]
    pub const fn covering(self) -> &'static str {
        match self {
            Self::Mote | Self::Cat | Self::Dog | Self::Bunny => "Fur",
            Self::Dragon => "Scales",
            Self::Owl => "Feathers",
            Self::Axolotl | Self::Octopus => "Skin",
            Self::Slime => "Jelly",
            Self::Ghost => "Mist",
            Self::Robot => "Metal",
        }
    }
}

/// What somebody chose for a pet. Everything left out is the kind's own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PetLook {
    /// The kind it is.
    pub kind: PetKind,
    /// What it is called; empty until somebody names it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What stands on its head.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ears: Option<PetEars>,
    /// Its tail.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tail: Option<PetTail>,
    /// Its eyes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eyes: Option<PetEyes>,
    /// The marks on it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<PetPattern>,
    /// Its second colour: belly, marks and the inside of its ears.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub second: Option<[f32; 3]>,
    /// The colour of its light: tail tip, throat, aerial and the glow round it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glow: Option<[f32; 3]>,
    /// Its body, from round (`0.0`) to long (`1.0`).
    pub body: f64,
    /// What it is made of.
    pub made_of: PetMade,
    /// What it wears on its head.
    pub hat: PetHat,
    /// What it wears round its neck.
    pub neck: PetNeck,
    /// Whether it wears glasses: rims only, so its eyes stay the brightest thing on it.
    pub glasses: bool,
}

impl Default for PetLook {
    fn default() -> Self {
        Self::of(PetKind::Mote)
    }
}

impl PetLook {
    /// A plain `kind`, nothing chosen.
    #[must_use]
    pub const fn of(kind: PetKind) -> Self {
        Self {
            kind,
            name: String::new(),
            ears: None,
            tail: None,
            eyes: None,
            pattern: None,
            second: None,
            glow: None,
            body: 0.5,
            made_of: PetMade::Fur,
            hat: PetHat::None,
            neck: PetNeck::None,
            glasses: false,
        }
    }

    /// `name` as a pet can be called: one line, no longer than [`NAME_MAX`] characters.
    #[must_use]
    pub fn clean_name(name: &str) -> String {
        name.chars()
            .filter(|c| !c.is_control())
            .take(NAME_MAX)
            .collect()
    }

    /// The look with every part settled, in the main colour `main`: a part that was not chosen,
    /// or does not fit this kind, is the kind's own.
    #[must_use]
    pub fn build(&self, main: [f32; 4]) -> PetBuild {
        fn fits<T: Copy + PartialEq>(chosen: Option<T>, offered: &[T], own: T) -> T {
            chosen.filter(|c| offered.contains(c)).unwrap_or(own)
        }
        let own = self.kind.own();
        let safe = |c: [f32; 3], or: [f32; 3]| {
            if c.iter().all(|v| v.is_finite()) {
                c.map(|v| v.clamp(0.0, 1.0))
            } else {
                or
            }
        };
        PetBuild {
            kind: self.kind,
            ears: fits(self.ears, self.kind.ears(), own.ears),
            tail: fits(self.tail, self.kind.tails(), own.tail),
            eyes: self.eyes.unwrap_or(own.eyes),
            pattern: self.pattern.unwrap_or(own.pattern),
            main: safe([main[0], main[1], main[2]], own.main),
            second: safe(self.second.unwrap_or(own.second), own.second),
            glow: safe(self.glow.unwrap_or(own.glow), own.glow),
            body: if self.body.is_finite() {
                self.body.clamp(0.0, 1.0)
            } else {
                0.5
            },
            made_of: self.made_of,
            hat: self.hat,
            neck: fits(Some(self.neck), self.kind.necks(), PetNeck::None),
            glasses: self.glasses,
        }
    }

    fn param(&self, rest: &[&str]) -> Option<ParamValue> {
        let word = |label: &str| Some(ParamValue::Text(label.to_ascii_lowercase()));
        let own = self.kind.own();
        match rest {
            ["kind"] => word(self.kind.label()),
            ["name"] => Some(ParamValue::Text(self.name.clone())),
            ["ears"] => word(self.ears.map_or(OWN, PetEars::label)),
            ["tail"] => word(self.tail.map_or(OWN, PetTail::label)),
            ["eyes"] => word(self.eyes.map_or(OWN, PetEyes::label)),
            ["pattern"] => word(self.pattern.map_or(OWN, PetPattern::label)),
            ["made_of"] => word(self.made_of.label()),
            ["hat"] => word(self.hat.label()),
            ["neck"] => word(self.neck.label()),
            ["glasses"] => Some(ParamValue::Bool(self.glasses)),
            ["body"] => Some(ParamValue::Number(self.body)),
            ["second", part] => colour_part(self.second.unwrap_or(own.second), part),
            ["glow", part] => colour_part(self.glow.unwrap_or(own.glow), part),
            _ => None,
        }
    }

    fn apply(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        /// Sets a part by its name; `own` gives it back to the kind.
        fn part<T>(slot: &mut Option<T>, value: &ParamValue, parse: fn(&str) -> Option<T>) -> bool {
            match value {
                ParamValue::Text(t) if t.trim().eq_ignore_ascii_case(OWN) => {
                    *slot = None;
                    true
                }
                ParamValue::Text(t) => parse(t).map(|c| *slot = Some(c)).is_some(),
                _ => false,
            }
        }
        fn set<T>(slot: &mut T, value: &ParamValue, parse: fn(&str) -> Option<T>) -> bool {
            match value {
                ParamValue::Text(t) => parse(t).map(|c| *slot = c).is_some(),
                _ => false,
            }
        }
        let own = self.kind.own();
        Some(match rest {
            ["name"] => match value {
                ParamValue::Text(t) => {
                    self.name = Self::clean_name(t);
                    true
                }
                _ => false,
            },
            ["ears"] => part(&mut self.ears, value, PetEars::parse),
            ["tail"] => part(&mut self.tail, value, PetTail::parse),
            ["eyes"] => part(&mut self.eyes, value, PetEyes::parse),
            ["pattern"] => part(&mut self.pattern, value, PetPattern::parse),
            ["made_of"] => set(&mut self.made_of, value, PetMade::parse),
            ["hat"] => set(&mut self.hat, value, PetHat::parse),
            ["neck"] => set(&mut self.neck, value, PetNeck::parse),
            ["glasses"] => value.as_bool().map(|b| self.glasses = b).is_some(),
            ["body"] => value
                .as_f64()
                .filter(|v| v.is_finite())
                .map(|v| self.body = v.clamp(0.0, 1.0))
                .is_some(),
            ["second", p] => set_colour_part(&mut self.second, own.second, p, value)?,
            ["glow", p] => set_colour_part(&mut self.glow, own.glow, p, value)?,
            _ => return None,
        })
    }
}

fn part_index(part: &str) -> Option<usize> {
    ["r", "g", "b"].iter().position(|p| *p == part)
}

fn colour_part(c: [f32; 3], part: &str) -> Option<ParamValue> {
    Some(ParamValue::Number(f64::from(c[part_index(part)?])))
}

fn set_colour_part(
    slot: &mut Option<[f32; 3]>,
    own: [f32; 3],
    part: &str,
    value: &ParamValue,
) -> Option<bool> {
    let i = part_index(part)?;
    let Some(v) = value.as_f64().filter(|v| v.is_finite()) else {
        return Some(false);
    };
    let mut c = slot.unwrap_or(own);
    c[i] = v.clamp(0.0, 1.0) as f32;
    *slot = Some(c);
    Some(true)
}

/// A pet with every part settled: what is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PetBuild {
    /// The kind.
    pub kind: PetKind,
    /// What stands on its head.
    pub ears: PetEars,
    /// Its tail.
    pub tail: PetTail,
    /// Its eyes.
    pub eyes: PetEyes,
    /// The marks on it.
    pub pattern: PetPattern,
    /// Main colour.
    pub main: [f32; 3],
    /// Second colour.
    pub second: [f32; 3],
    /// The colour of its light.
    pub glow: [f32; 3],
    /// From round (`0.0`) to long (`1.0`).
    pub body: f64,
    /// What it is made of.
    pub made_of: PetMade,
    /// On its head.
    pub hat: PetHat,
    /// Round its neck.
    pub neck: PetNeck,
    /// Whether it wears glasses.
    pub glasses: bool,
}

impl PetConfig {
    /// A new pet of `kind`: it lives by itself, walking, stopping, looking, sitting and
    /// napping along its path.
    #[must_use]
    pub fn of_kind(kind: PetKind) -> Self {
        let [r, g, b] = kind.colour();
        Self {
            pose: PetPose::Roam,
            scale: NEW_SCALE,
            patrol: NEW_PATROL,
            color: [r, g, b, 1.0],
            look: Some(PetLook::of(kind)),
            ..Self::default()
        }
    }

    /// Changes the kind and keeps everything chosen. A pet still in its old kind's own colour
    /// takes the new kind's. The first Mote (no [`PetConfig::look`]) becomes a new pet.
    #[allow(
        clippy::float_cmp,
        reason = "Only an untouched palette should adopt the default colour."
    )]
    pub fn set_kind(&mut self, kind: PetKind) {
        let rgb = [self.color[0], self.color[1], self.color[2]];
        let was = self.look.as_ref().map(|l| l.kind.colour());
        let first = Self::default().color;
        if was == Some(rgb) || (was.is_none() && self.color == first) {
            self.color[..3].copy_from_slice(&kind.colour());
        }
        self.look.get_or_insert_with(PetLook::default).kind = kind;
    }

    /// The pet with every part settled, or `None` for the first Mote.
    #[must_use]
    pub fn build(&self) -> Option<PetBuild> {
        self.look.as_ref().map(|l| l.build(self.color))
    }

    /// What to call it: its own name, else its kind.
    #[must_use]
    pub fn called(&self) -> &str {
        match &self.look {
            Some(l) if !l.name.trim().is_empty() => l.name.trim(),
            Some(l) => l.kind.label(),
            None => PetKind::Mote.label(),
        }
    }

    /// Reads one of the look's own addresses. The first Mote has only `kind`, which is
    /// [`CLASSIC`].
    pub(super) fn look_param(&self, rest: &[&str]) -> Option<ParamValue> {
        match &self.look {
            Some(l) => l.param(rest),
            None if rest == ["kind"] => Some(ParamValue::Text(CLASSIC.into())),
            None => None,
        }
    }

    /// Writes one of the look's own addresses. `kind` comes first: the first Mote has no parts
    /// to change, so any other address is refused on it.
    pub(super) fn apply_look(&mut self, rest: &[&str], value: &ParamValue) -> Option<bool> {
        match (rest, value) {
            (["kind"], ParamValue::Text(t)) if t.trim().eq_ignore_ascii_case(CLASSIC) => {
                self.look = None;
                Some(true)
            }
            (["kind"], ParamValue::Text(t)) => {
                Some(PetKind::parse(t).map(|k| self.set_kind(k)).is_some())
            }
            (["kind"], _) => Some(false),
            (["surprise"], v) => {
                let seed = v.as_f64().filter(|v| v.is_finite());
                Some(seed.map(|s| self.surprise(s.to_bits())).is_some())
            }
            _ => match &mut self.look {
                Some(l) => l.apply(rest, value),
                None => PetLook::default().apply(rest, value).map(|_| false),
            },
        }
    }
}
