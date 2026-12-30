//! The ambient scene as the companion's AI sees and changes it (`GET` / `POST
//! /api/companion/ambient`, the MCP `companion_ambient*` tools, the command bus): the pieces in
//! plain words, the room's surfaces ([`super::places`]), what can be put up, and requests that
//! name things the way a person does ("remove the clock", "put a globe on surface 2"). A request
//! is resolved here, against the listing, into an [`AmbientOp`] holding exact ids, or answered
//! with the candidates when it is unclear; the editor then makes the change as one undo step.

use super::places::{key_words, resolve_place, room_surfaces, words, RoomSurface, Unclear};
use crate::illusion::{IllusionConfig, IllusionShape};
use crate::project::{day_part, ClockFace, DeviceStatus, NowPlaying, Piece, Project, SourceKind};
use crate::project::{WidgetConfig, WidgetKind};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What kind of thing can be put up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceKind {
    /// A clock, what is playing, the devices, a timer, the weather...
    Widget,
    /// A moving look (a generator): candlelight, a starfield...
    Look,
    /// A 3D illusion: the globe, a box in the wall, a floating sprite.
    Illusion,
    /// A sound heard from a piece already on the wall.
    Soundscape,
}

/// One thing that can be put up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PutChoice {
    /// Its name, as a request gives it ("clock", "globe", "Candlelight").
    pub name: String,
    /// Widget, look, illusion or soundscape.
    pub kind: ChoiceKind,
    /// What a menu calls it.
    pub label: String,
}

impl PutChoice {
    fn new(name: &str, kind: ChoiceKind, label: &str) -> Self {
        Self {
            name: name.to_string(),
            kind,
            label: label.to_string(),
        }
    }

    /// The words a person may use for it.
    fn words(&self) -> Vec<String> {
        let mut w = key_words(&self.name);
        w.extend(key_words(&self.label));
        w
    }
}

/// The illusion shape a choice name stands for.
fn illusion_named(name: &str) -> Option<IllusionShape> {
    match name {
        "globe" => Some(IllusionShape::Globe),
        "box hole" => Some(IllusionShape::BoxHole),
        "sprite" => Some(IllusionShape::Sprite3d),
        _ => None,
    }
}

/// Everything that can be put up: the widgets, every look, the 3D illusions and the
/// `soundscapes` given as `(name, label)` (they live with the sound code).
#[must_use]
pub fn put_choices(soundscapes: &[(&str, &str)]) -> Vec<PutChoice> {
    let mut out = vec![
        PutChoice::new("clock", ChoiceKind::Widget, "Digits clock"),
        PutChoice::new("hands clock", ChoiceKind::Widget, "Hands clock"),
        PutChoice::new("now playing", ChoiceKind::Widget, "Now playing bar"),
        PutChoice::new("devices", ChoiceKind::Widget, "Devices bar"),
    ];
    for k in WidgetKind::ALL {
        let slug = serde_json::to_value(k)
            .ok()
            .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
            .unwrap_or_default();
        out.push(PutChoice::new(&slug, ChoiceKind::Widget, k.label()));
    }
    for l in crate::looks::LOOKS {
        out.push(PutChoice::new(l.name, ChoiceKind::Look, l.name));
    }
    for (name, shape) in [
        ("globe", IllusionShape::Globe),
        ("box hole", IllusionShape::BoxHole),
        ("sprite", IllusionShape::Sprite3d),
    ] {
        out.push(PutChoice::new(name, ChoiceKind::Illusion, shape.label()));
    }
    for (name, label) in soundscapes {
        out.push(PutChoice::new(name, ChoiceKind::Soundscape, label));
    }
    out
}

/// What a resolved choice puts on the wall.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // Owns the source handed off to the editor.
pub enum PutContent {
    /// Something made for the piece, and how many times as wide as tall it is drawn.
    Kind(SourceKind, f64),
    /// A look, by name.
    Look(String),
    /// A sound for the piece, as its path (`soundscape:<name>`).
    Sound(String),
}

impl PutChoice {
    /// What putting this up puts on the wall (`None` for a widget name it does not know).
    #[must_use]
    pub fn content(&self) -> Option<PutContent> {
        let clock = |face, wide| SourceKind::Clock {
            face,
            seconds: true,
            hours24: true,
            color: [1.0; 4],
            glow: 0.0,
            wide,
        };
        Some(match self.kind {
            ChoiceKind::Look => PutContent::Look(self.name.clone()),
            ChoiceKind::Soundscape => PutContent::Sound(format!("soundscape:{}", self.name)),
            ChoiceKind::Illusion => PutContent::Kind(
                SourceKind::Illusion(IllusionConfig {
                    shape: illusion_named(&self.name)?,
                    ..IllusionConfig::default()
                }),
                1.0,
            ),
            ChoiceKind::Widget => match self.name.as_str() {
                "clock" => PutContent::Kind(clock(ClockFace::Digital, true), 2.4),
                "hands clock" => PutContent::Kind(clock(ClockFace::Analog, false), 1.0),
                "now playing" => {
                    PutContent::Kind(SourceKind::NowPlaying(NowPlaying::default()), 3.2)
                }
                "devices" => {
                    PutContent::Kind(SourceKind::DeviceStatus(DeviceStatus::default()), 3.5)
                }
                other => {
                    let kind = WidgetKind::ALL.into_iter().find(|k| {
                        serde_json::to_value(k)
                            .ok()
                            .and_then(|v| v.as_str().map(|s| s.replace('_', " ")))
                            .as_deref()
                            == Some(other)
                    })?;
                    PutContent::Kind(SourceKind::Widget(WidgetConfig::preset(kind)), 1.6)
                }
            },
        })
    }
}

/// One piece of the ambient scene, in plain words.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListedPiece {
    /// Its id.
    pub id: String,
    /// The surface it is on.
    pub surface: String,
    /// What it shows, in plain words ("clock", "globe", "Candlelight").
    pub shows: String,
    /// The part of its surface it keeps to, `[x, y, w, h]` (`None`: all of it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<[f64; 4]>,
    /// Switched on.
    pub visible: bool,
    /// Drawn at this hour of the day.
    pub drawn_now: bool,
    /// The sound it plays, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// What `kind` shows, in plain words.
#[must_use]
pub fn kind_in_words(kind: &SourceKind) -> String {
    match kind {
        // By what it draws, not by its colour or speed: a look somebody tinted is still it.
        SourceKind::Generator { pattern, .. } => pattern.label().into(),
        SourceKind::Clock { face, .. } => match face {
            ClockFace::Digital => "clock".into(),
            _ => "hands clock".into(),
        },
        SourceKind::Illusion(cfg) => match cfg.shape {
            IllusionShape::Globe => "globe".into(),
            IllusionShape::BoxHole => "box hole".into(),
            IllusionShape::Sprite3d => "sprite".into(),
        },
        SourceKind::NowPlaying(_) => "now playing".into(),
        SourceKind::DeviceStatus(_) => "devices".into(),
        SourceKind::Widget(w) => w.kind.label().to_ascii_lowercase(),
        SourceKind::Pet(_) => "pet".into(),
        SourceKind::Notifications { .. } => "notifications".into(),
        SourceKind::NoticeGlow { .. } => "notification glow".into(),
        other => match other.path() {
            Some(path) => std::path::Path::new(path)
                .file_stem()
                .map_or_else(|| other.label().to_string(), |s| s.to_string_lossy().into()),
            None => other.label().replace('-', " "),
        },
    }
}

/// What `piece` of `project` shows, in plain words.
#[must_use]
pub fn piece_in_words(project: &Project, piece: &Piece) -> String {
    project
        .source(&piece.source)
        .map_or_else(|| piece.source.clone(), |s| kind_in_words(&s.kind))
}

/// The ambient scene, the room and what can be put up: `GET /api/companion/ambient`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AmbientListing {
    /// `lumap.companion.v1`.
    pub protocol: String,
    /// Whether the companion's AI may change the scene now.
    pub may_change: bool,
    /// Why not, when it may not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not: Option<String>,
    /// Some of the scene is on the wall now.
    pub on_wall: bool,
    /// The room's mapped surfaces.
    pub surfaces: Vec<RoomSurface>,
    /// The scene's pieces, bottom of the stack first.
    pub pieces: Vec<ListedPiece>,
    /// What can be put up.
    pub can_put: Vec<PutChoice>,
}

impl AmbientListing {
    /// The listing for `project`: `drawn_now` are the ids of the pieces drawn at this hour;
    /// `why_not` says why the AI may not change it now (`None`: it may).
    #[must_use]
    pub fn build(
        project: &Project,
        drawn_now: &[&str],
        on_wall: bool,
        why_not: Option<String>,
        can_put: Vec<PutChoice>,
    ) -> Self {
        Self {
            protocol: super::PROTOCOL_VERSION.into(),
            may_change: why_not.is_none(),
            why_not,
            on_wall,
            surfaces: room_surfaces(project),
            pieces: project
                .ambient
                .pieces
                .iter()
                .map(|p| ListedPiece {
                    id: p.id.clone(),
                    surface: p.surface.clone(),
                    shows: piece_in_words(project, p),
                    zone: p.zone.map(|z| [z.x, z.y, z.w, z.h]),
                    visible: p.visible,
                    drawn_now: drawn_now.contains(&p.id.as_str()),
                    sound: p
                        .sound
                        .as_ref()
                        .map(|s| s.path.to_string_lossy().into_owned()),
                })
                .collect(),
            can_put,
        }
    }
}

/// What to put up: give one of the fields (`name` matches any kind).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub struct PieceWhat {
    /// A widget: "clock", "hands clock", "now playing", "devices", "weather local"...
    #[serde(skip_serializing_if = "Option::is_none")]
    pub widget: Option<String>,
    /// A look by name ("Candlelight", "Starfield").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// A 3D illusion: "globe", "box hole" or "sprite".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub illusion: Option<String>,
    /// A soundscape for the piece already there ("rain", "hearth").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub soundscape: Option<String>,
    /// Anything above, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A change to the ambient scene, naming things the way a person does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AmbientRequest {
    /// Put something up on a place ("the shelf", "surface 2", "the wall in front").
    Put {
        /// What to put up.
        what: PieceWhat,
        /// Where: a surface id, name, nickname, "surface N" or a position.
        place: String,
        /// Which part of it: "whole", "middle", "top", "bottom", "left", "right", "top left"...
        /// A widget finds a free sharp spot by itself when not given.
        #[serde(default)]
        zone: Option<String>,
    },
    /// Take pieces down: by id, by what they show ("the clock") or every piece on a place.
    Remove {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// Every piece on this place.
        #[serde(default)]
        place: Option<String>,
        /// Take every piece that matches instead of asking which.
        #[serde(default)]
        all: bool,
    },
    /// Show something else on a piece, keeping its place.
    Replace {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows now.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// What to show instead.
        what: PieceWhat,
    },
    /// Move a piece to another place.
    Move {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// Where to move it.
        to: String,
        /// Which part of the new place (as for `put`).
        #[serde(default)]
        zone: Option<String>,
    },
    /// Switch a piece on or off, or keep it to parts of the day.
    Set {
        /// Piece id.
        #[serde(default)]
        piece: Option<String>,
        /// What it shows.
        #[serde(default)]
        shows: Option<String>,
        /// The place it is on.
        #[serde(default)]
        place: Option<String>,
        /// Switched on or off.
        #[serde(default)]
        visible: Option<bool>,
        /// Day parts it shows in ("morning", "evening"...); empty is all day.
        #[serde(default)]
        day_parts: Option<Vec<String>>,
    },
    /// Put the ambient scene on the wall now.
    Show,
    /// Send the ambient scene away.
    Hide,
}

/// A request with every name made exact.
#[derive(Debug, Clone, PartialEq)]
pub enum AmbientOp {
    /// Put `choice` on `surface`, in `zone` (`None`: a widget finds a spot, anything else
    /// takes the whole surface).
    Put {
        /// What.
        choice: PutChoice,
        /// Where.
        surface: String,
        /// Which part, `[x, y, w, h]`.
        zone: Option<[f64; 4]>,
    },
    /// Take these pieces down.
    Remove {
        /// Piece ids.
        pieces: Vec<String>,
    },
    /// Show `choice` on `piece`.
    Replace {
        /// Piece id.
        piece: String,
        /// What.
        choice: PutChoice,
    },
    /// Move `piece` to `surface`.
    Move {
        /// Piece id.
        piece: String,
        /// Where.
        surface: String,
        /// Which part.
        zone: Option<[f64; 4]>,
    },
    /// Switch a piece or set its day parts.
    Set {
        /// Piece id.
        piece: String,
        /// On or off.
        visible: Option<bool>,
        /// Day part names (checked).
        day_parts: Option<Vec<String>>,
    },
    /// Scene on the wall.
    Show,
    /// Scene away.
    Hide,
}

impl AmbientOp {
    /// What it does, in a line.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::Put {
                choice, surface, ..
            } => format!("put the {} on {surface}", choice.name),
            Self::Remove { pieces } => format!("take down {}", pieces.join(", ")),
            Self::Replace { piece, choice } => format!("show the {} on {piece}", choice.name),
            Self::Move { piece, surface, .. } => format!("move {piece} to {surface}"),
            Self::Set { piece, visible, .. } => match visible {
                Some(false) => format!("switch {piece} off"),
                Some(true) => format!("switch {piece} on"),
                None => format!("set the hours of {piece}"),
            },
            Self::Show => "show the ambient scene".into(),
            Self::Hide => "hide the ambient scene".into(),
        }
    }
}

/// A part of a surface named in words, `[x, y, w, h]`.
#[must_use]
pub fn zone_named(name: &str) -> Option<Option<[f64; 4]>> {
    let k = key_words(name);
    let has = |w: &str| k.iter().any(|x| x == w);
    if k.is_empty() || has("whole") || has("all") || has("full") {
        return Some(None);
    }
    let (left, right, top, bottom) = (has("left"), has("right"), has("top"), has("bottom"));
    let middle = has("middle") || has("center") || has("centre");
    if !(left || right || top || bottom || middle) {
        return None;
    }
    let (w, h) = match (left || right, top || bottom) {
        (true, true) | (false, false) => (0.4, 0.4),
        (true, false) => (0.4, 0.9),
        (false, true) => (0.9, 0.4),
    };
    // Centred along a side that is not named: 0.05 for a long zone, 0.3 for a short one.
    let centred = |size: f64| if size > 0.5 { 0.05 } else { 0.3 };
    let x = if left {
        0.05
    } else if right {
        0.55
    } else {
        centred(w)
    };
    let y = if top {
        0.05
    } else if bottom {
        0.55
    } else {
        centred(h)
    };
    Some(Some([x, y, w, h]))
}

fn one_word(
    field: Option<&String>,
    kind: Option<ChoiceKind>,
) -> Option<(&str, Option<ChoiceKind>)> {
    field.map(|s| (s.as_str(), kind))
}

impl AmbientListing {
    fn refuse_if_locked(&self) -> Result<(), Unclear> {
        if self.may_change {
            Ok(())
        } else {
            Err(Unclear::plain(self.why_not.clone().unwrap_or_else(|| {
                "The ambient scene cannot be changed now.".into()
            })))
        }
    }

    /// Why nothing called `name` can be put up. An occasion or a mood ("christmas") names no
    /// look, so the looks that suit it are offered instead.
    fn nothing_called(&self, name: &str, kind: Option<ChoiceKind>) -> Unclear {
        let candidates: Vec<String> = crate::looks::occasions::suited(name)
            .iter()
            .filter(|_| kind.is_none_or(|k| k == ChoiceKind::Look))
            .filter(|l| self.can_put.iter().any(|c| c.name == l.name))
            .map(|l| l.name.to_string())
            .collect();
        let message = if candidates.is_empty() {
            format!("Nothing called \"{name}\" can be put up.")
        } else {
            format!(
                "Nothing is called \"{name}\", but these looks suit it: {}. Which one?",
                candidates.join(", ")
            )
        };
        Unclear {
            message,
            candidates,
        }
    }

    /// The thing to put up that `what` names.
    pub fn choice(&self, what: &PieceWhat) -> Result<PutChoice, Unclear> {
        let given: Vec<(&str, Option<ChoiceKind>)> = [
            one_word(what.widget.as_ref(), Some(ChoiceKind::Widget)),
            one_word(what.look.as_ref(), Some(ChoiceKind::Look)),
            one_word(what.illusion.as_ref(), Some(ChoiceKind::Illusion)),
            one_word(what.soundscape.as_ref(), Some(ChoiceKind::Soundscape)),
            one_word(what.name.as_ref(), None),
        ]
        .into_iter()
        .flatten()
        .collect();
        let [(name, kind)] = given.as_slice() else {
            return Err(Unclear::plain(
                "Say what to put up: one of widget, look, illusion, soundscape or name.",
            ));
        };
        let pool: Vec<&PutChoice> = self
            .can_put
            .iter()
            .filter(|c| kind.is_none_or(|k| c.kind == k))
            .collect();
        let wanted = key_words(name).join(" ");
        let exact: Vec<&PutChoice> = pool
            .iter()
            .copied()
            .filter(|c| {
                key_words(&c.name).join(" ") == wanted || key_words(&c.label).join(" ") == wanted
            })
            .collect();
        let found: Vec<&PutChoice> = if exact.is_empty() {
            let keys = key_words(name);
            pool.into_iter()
                .filter(|c| {
                    let w = c.words();
                    !keys.is_empty() && keys.iter().all(|k| w.contains(k))
                })
                .collect()
        } else {
            exact
        };
        match found.as_slice() {
            [one] => Ok((*one).clone()),
            [] => Err(self.nothing_called(name, *kind)),
            many => Err(Unclear {
                message: format!(
                    "\"{name}\" could be {}. Which one?",
                    many.iter()
                        .map(|c| c.name.clone())
                        .collect::<Vec<_>>()
                        .join(" or ")
                ),
                candidates: many.iter().map(|c| c.name.clone()).collect(),
            }),
        }
    }

    fn pieces_matching(
        &self,
        piece: Option<&String>,
        shows: Option<&String>,
        place: Option<&String>,
    ) -> Result<Vec<&ListedPiece>, Unclear> {
        if let Some(id) = piece {
            return self
                .pieces
                .iter()
                .find(|p| p.id.eq_ignore_ascii_case(id.trim()))
                .map(|p| vec![p])
                .ok_or_else(|| Unclear {
                    message: format!("The ambient scene has no piece {id:?}."),
                    candidates: self.pieces.iter().map(|p| p.id.clone()).collect(),
                });
        }
        let on = match place {
            Some(phrase) => Some(resolve_place(&self.surfaces, phrase)?),
            None => None,
        };
        let keys = shows.map(|s| key_words(s));
        if on.is_none() && keys.as_ref().is_none_or(Vec::is_empty) {
            return Err(Unclear::plain(
                "Say which piece: its id, what it shows, or the place it is on.",
            ));
        }
        let found: Vec<&ListedPiece> = self
            .pieces
            .iter()
            .filter(|p| on.as_ref().is_none_or(|s| &p.surface == s))
            .filter(|p| {
                keys.as_ref().is_none_or(|k| {
                    let mut w = words(&p.shows);
                    w.extend(words(&p.id));
                    k.iter().all(|x| w.contains(x))
                })
            })
            .collect();
        if found.is_empty() {
            let what = shows.map_or_else(String::new, |s| format!("showing \"{s}\" "));
            let where_ = on.map_or_else(String::new, |s| format!("on {s} "));
            return Err(Unclear {
                message: format!(
                    "No piece {what}{where_}is in the ambient scene. It has: {}.",
                    if self.pieces.is_empty() {
                        "nothing".to_string()
                    } else {
                        self.pieces
                            .iter()
                            .map(|p| format!("{} ({} on {})", p.id, p.shows, p.surface))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                )
                .replace("  ", " "),
                candidates: self.pieces.iter().map(|p| p.id.clone()).collect(),
            });
        }
        Ok(found)
    }

    fn one_piece(
        &self,
        piece: Option<&String>,
        shows: Option<&String>,
        place: Option<&String>,
    ) -> Result<String, Unclear> {
        let found = self.pieces_matching(piece, shows, place)?;
        match found.as_slice() {
            [one] => Ok(one.id.clone()),
            many => Err(ask_which(many)),
        }
    }

    /// Makes every name in `req` exact, or says what was unclear (with the candidates).
    pub fn resolve(&self, req: &AmbientRequest) -> Result<AmbientOp, Unclear> {
        self.refuse_if_locked()?;
        let zone = |z: &Option<String>| match z {
            None => Ok(None),
            Some(name) => zone_named(name).ok_or_else(|| Unclear {
                message: format!("\"{name}\" is not a part of a surface I know."),
                candidates: [
                    "whole", "middle", "top", "bottom", "left", "right", "top left",
                ]
                .map(String::from)
                .to_vec(),
            }),
        };
        Ok(match req {
            AmbientRequest::Put {
                what,
                place,
                zone: z,
            } => AmbientOp::Put {
                choice: self.choice(what)?,
                surface: resolve_place(&self.surfaces, place)?,
                zone: zone(z)?,
            },
            AmbientRequest::Remove {
                piece,
                shows,
                place,
                all,
            } => {
                let found = self.pieces_matching(piece.as_ref(), shows.as_ref(), place.as_ref())?;
                // Every piece on a place named alone goes; so does every match when asked.
                if found.len() > 1 && !*all && (shows.is_some() || place.is_none()) {
                    return Err(ask_which(&found));
                }
                AmbientOp::Remove {
                    pieces: found.iter().map(|p| p.id.clone()).collect(),
                }
            }
            AmbientRequest::Replace {
                piece,
                shows,
                place,
                what,
            } => AmbientOp::Replace {
                piece: self.one_piece(piece.as_ref(), shows.as_ref(), place.as_ref())?,
                choice: self.choice(what)?,
            },
            AmbientRequest::Move {
                piece,
                shows,
                place,
                to,
                zone: z,
            } => AmbientOp::Move {
                piece: self.one_piece(piece.as_ref(), shows.as_ref(), place.as_ref())?,
                surface: resolve_place(&self.surfaces, to)?,
                zone: zone(z)?,
            },
            AmbientRequest::Set {
                piece,
                shows,
                place,
                visible,
                day_parts,
            } => {
                if let Some(bad) = day_parts
                    .iter()
                    .flatten()
                    .find(|d| day_part(&d.to_ascii_lowercase()).is_none())
                {
                    return Err(Unclear {
                        message: format!("No part of the day is called {bad:?}."),
                        candidates: crate::project::DAY_PARTS
                            .iter()
                            .map(|p| p.name.to_string())
                            .collect(),
                    });
                }
                if visible.is_none() && day_parts.is_none() {
                    return Err(Unclear::plain("Say visible or day_parts."));
                }
                AmbientOp::Set {
                    piece: self.one_piece(piece.as_ref(), shows.as_ref(), place.as_ref())?,
                    visible: *visible,
                    day_parts: day_parts
                        .as_ref()
                        .map(|d| d.iter().map(|s| s.to_ascii_lowercase()).collect()),
                }
            }
            AmbientRequest::Show => AmbientOp::Show,
            AmbientRequest::Hide => AmbientOp::Hide,
        })
    }
}

fn ask_which(many: &[&ListedPiece]) -> Unclear {
    Unclear {
        message: format!(
            "That could be {}. Which one (or say all)?",
            many.iter()
                .map(|p| format!("{} ({} on {})", p.id, p.shows, p.surface))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        candidates: many.iter().map(|p| p.id.clone()).collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "ambient_tests.rs"]
mod tests;
