//! Naming a place in the room with no camera: the mapped surfaces as an agent sees them (id,
//! name, nicknames, number, where each sits on its projector and how big it is) and a resolver
//! that turns "surface 2", "the shelf" or "the wall in front" into one surface id. A phrase
//! that fits more than one surface is answered with the candidates, never guessed.

use crate::geom::Vec2;
use crate::project::Project;
use serde::{Deserialize, Serialize};

/// A named point on a mapped surface (`Surface::pins`), in surface and projector space.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomPin {
    /// What the pin is called ("light switch", "doorknob").
    pub name: String,
    /// Position in the surface's own `0..1` space.
    pub at: [f64; 2],
    /// Position in its projector's picture, `0..1` across and down.
    pub output_at: [f64; 2],
}

/// One mapped surface as the companion's AI sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSurface {
    /// Its id.
    pub id: String,
    /// Its id in words (`wall-left` reads "wall left").
    pub name: String,
    /// What the people in the room call it.
    #[serde(default)]
    pub nicknames: Vec<String>,
    /// The scanned room features on it, as they are named ("long ledge, upper left"): another way to name it.
    /// Empty with no scan.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub features: Vec<String>,
    /// Named points on the surface (`Surface::pins`, e.g. "light switch", "doorknob").
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<RoomPin>,
    /// Its number, from 1, in the order the show lists its surfaces ("surface 2").
    pub number: usize,
    /// The projector it is on.
    pub projector: String,
    /// Its middle in its projector's picture, 0 to 1 across and down.
    pub center: [f64; 2],
    /// The width and height of the box round it in its projector's picture, 0 to 1.
    pub size: [f64; 2],
    /// How much of its projector's picture it covers, 0 to 1.
    pub area: f64,
    /// Where it is from left to right across all the projectors, 0 to 1 (projectors are taken
    /// side by side in the show's order).
    pub across: f64,
}

/// A place (or a piece, or a thing to put up) that was not clear: why, and what it could be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unclear {
    /// What to tell the person, ending in a question when there is a choice.
    pub message: String,
    /// What it could have meant.
    pub candidates: Vec<String>,
}

impl Unclear {
    /// An answer with no choice to offer.
    #[must_use]
    pub fn plain(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            candidates: Vec::new(),
        }
    }
}

impl std::fmt::Display for Unclear {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Words that say nothing about which place is meant.
const FILLER: &[&str] = &[
    "the", "a", "an", "my", "our", "on", "onto", "to", "in", "at", "of", "please", "that", "this",
    "one", "over", "up", "into", "there", "side",
];

/// The lowercase ASCII words of `text`.
#[must_use]
pub fn words(text: &str) -> Vec<String> {
    text.to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The words of `text` that matter (no articles or prepositions).
#[must_use]
pub fn key_words(text: &str) -> Vec<String> {
    words(text)
        .into_iter()
        .filter(|w| !FILLER.contains(&w.as_str()))
        .collect()
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v.dedup();
    v
}

/// A surface's id in words.
#[must_use]
pub fn surface_name(id: &str) -> String {
    words(id).join(" ")
}

/// The surfaces of `project` as the companion's AI sees them.
#[must_use]
pub fn room_surfaces(project: &Project) -> Vec<RoomSurface> {
    let outputs = project.outputs.len().max(1) as f64;
    project
        .surfaces
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let corners = [
                Vec2::new(0.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.0, 1.0),
            ]
            .map(|uv| s.warp.uv_to_output(uv));
            let (mut lo, mut hi) = (Vec2::new(1.0, 1.0), Vec2::new(0.0, 0.0));
            for c in corners {
                lo = Vec2::new(lo.x.min(c.x), lo.y.min(c.y));
                hi = Vec2::new(hi.x.max(c.x), hi.y.max(c.y));
            }
            let area = (0..4)
                .map(|k| {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    a.x * b.y - b.x * a.y
                })
                .sum::<f64>()
                .abs()
                / 2.0;
            let center = s.warp.uv_to_output(Vec2::new(0.5, 0.5));
            let out = project
                .outputs
                .iter()
                .position(|o| o.id == s.output)
                .unwrap_or(0) as f64;
            let pins = s
                .pins
                .iter()
                .map(|p| {
                    let out_p = s.warp.uv_to_output(p.at);
                    RoomPin {
                        name: p.name.clone(),
                        at: [round(p.at.x), round(p.at.y)],
                        output_at: [round(out_p.x), round(out_p.y)],
                    }
                })
                .collect();
            RoomSurface {
                id: s.id.clone(),
                name: surface_name(&s.id),
                nicknames: s.nicknames.clone(),
                features: Vec::new(),
                pins,
                number: i + 1,
                projector: s.output.clone(),
                center: [round(center.x), round(center.y)],
                size: [round(hi.x - lo.x), round(hi.y - lo.y)],
                area: round(area.min(1.0)),
                across: round((out + center.x.clamp(0.0, 1.0)) / outputs),
            }
        })
        .collect()
}

/// A named thing a projector's scan found in the room ("long ledge, upper left"), where it sits in that
/// projector's picture.
#[derive(Debug, Clone, PartialEq)]
pub struct ScannedPlace {
    /// What it is called ("long ledge, upper left", "the door").
    pub name: String,
    /// The projector whose scan found it.
    pub projector: String,
    /// Its middle in that projector's picture, 0 to 1 across and down.
    pub center: [f64; 2],
}

/// Gives each scanned feature to the surface it sits on: the smallest surface of its projector
/// whose box holds its middle. A feature on no surface names no place and is left out.
pub fn attach_features(surfaces: &mut [RoomSurface], features: &[ScannedPlace]) {
    for f in features {
        let name = key_words(&f.name).join(" ");
        if name.is_empty() {
            continue;
        }
        let holds = |s: &RoomSurface| {
            s.projector == f.projector
                && (f.center[0] - s.center[0]).abs() <= s.size[0] / 2.0 + 1e-9
                && (f.center[1] - s.center[1]).abs() <= s.size[1] / 2.0 + 1e-9
        };
        let best = surfaces
            .iter()
            .enumerate()
            .filter(|(_, s)| holds(s))
            .min_by(|a, b| a.1.area.total_cmp(&b.1.area))
            .map(|(i, _)| i);
        if let Some(i) = best {
            if !surfaces[i].features.contains(&name) {
                surfaces[i].features.push(name);
            }
        }
    }
}

fn round(v: f64) -> f64 {
    if v.is_finite() {
        (v * 1000.0).round() / 1000.0
    } else {
        0.0
    }
}

/// How a surface is offered as a candidate: `wall-left (surface 1, "the shelf", with
/// long ledge, upper left)`.
#[must_use]
pub fn describe(s: &RoomSurface) -> String {
    let mut out = format!("{} (surface {}", s.id, s.number);
    for n in &s.nicknames {
        out.push_str(", \"");
        out.push_str(n);
        out.push('"');
    }
    if !s.features.is_empty() {
        out.push_str(", with ");
        out.push_str(&s.features.join(", "));
    }
    if !s.pins.is_empty() {
        let names: Vec<&str> = s.pins.iter().map(|p| p.name.as_str()).collect();
        out.push_str(", pins: ");
        out.push_str(&names.join(", "));
    }
    out.push(')');
    out
}

fn one_of(found: &[&RoomSurface], phrase: &str) -> Result<String, Unclear> {
    match found {
        [only] => Ok(only.id.clone()),
        _ => Err(Unclear {
            message: format!(
                "\"{phrase}\" could be {}. Which one?",
                found
                    .iter()
                    .map(|s| describe(s))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            candidates: found.iter().map(|s| s.id.clone()).collect(),
        }),
    }
}

fn everything(surfaces: &[RoomSurface], message: &str) -> Unclear {
    Unclear {
        message: format!(
            "{message} The surfaces are: {}.",
            surfaces.iter().map(describe).collect::<Vec<_>>().join(", ")
        ),
        candidates: surfaces.iter().map(|s| s.id.clone()).collect(),
    }
}

const ORDINALS: &[&str] = &[
    "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth",
];

/// The number in "surface 2", "number 2", "#2", "2" or "the second surface".
fn number_in(keys: &[String]) -> Option<usize> {
    let rest: Vec<&String> = keys
        .iter()
        .filter(|w| !matches!(w.as_str(), "surface" | "number" | "no" | "num"))
        .collect();
    let [only] = rest.as_slice() else {
        return None;
    };
    only.parse::<usize>()
        .ok()
        .or_else(|| ORDINALS.iter().position(|o| o == only).map(|i| i + 1))
        .filter(|n| *n > 0)
}

/// A direction a place can be named by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    Left,
    Right,
    Top,
    Bottom,
    Middle,
    /// The largest and most central: "in front", "the main wall".
    Front,
    Smallest,
}

fn direction(word: &str) -> Option<Direction> {
    Some(match word {
        "left" | "leftmost" => Direction::Left,
        "right" | "rightmost" => Direction::Right,
        "top" | "upper" | "above" | "high" | "higher" => Direction::Top,
        "bottom" | "lower" | "below" | "low" => Direction::Bottom,
        "middle" | "center" | "centre" | "central" => Direction::Middle,
        "front" | "ahead" | "main" | "big" | "bigger" | "biggest" | "large" | "larger"
        | "largest" | "straight" => Direction::Front,
        "small" | "smaller" | "smallest" | "little" | "tiny" => Direction::Smallest,
        _ => return None,
    })
}

/// How far `s` is from what `d` asks for: lower is better.
fn cost(s: &RoomSurface, d: Direction, biggest: f64) -> f64 {
    let centrality = 1.0 - ((s.across - 0.5).hypot(s.center[1] - 0.5) / 0.71).min(1.0);
    match d {
        Direction::Left => s.across,
        Direction::Right => 1.0 - s.across,
        Direction::Top => s.center[1],
        Direction::Bottom => 1.0 - s.center[1],
        Direction::Middle => 1.0 - centrality,
        Direction::Front => 1.0 - s.area * (0.5 + 0.5 * centrality) / biggest.max(1e-9),
        Direction::Smallest => s.area,
    }
}

fn by_direction(
    pool: &[&RoomSurface],
    dirs: &[Direction],
    phrase: &str,
) -> Result<String, Unclear> {
    let biggest = pool
        .iter()
        .map(|s| {
            let c = 1.0 - ((s.across - 0.5).hypot(s.center[1] - 0.5) / 0.71).min(1.0);
            s.area * (0.5 + 0.5 * c)
        })
        .fold(0.0_f64, f64::max);
    let mut ranked: Vec<(f64, &RoomSurface)> = pool
        .iter()
        .map(|s| (dirs.iter().map(|d| cost(s, *d, biggest)).sum(), *s))
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let margin = if dirs.contains(&Direction::Front) {
        0.15
    } else {
        0.05
    };
    let close: Vec<&RoomSurface> = ranked
        .iter()
        .take_while(|(c, _)| *c - ranked[0].0 < margin)
        .map(|(_, s)| *s)
        .collect();
    one_of(&close, phrase)
}

fn all_words(s: &RoomSurface) -> Vec<String> {
    let mut w = key_words(&s.name);
    for n in s
        .nicknames
        .iter()
        .chain(&s.features)
        .chain(s.pins.iter().map(|p| &p.name))
    {
        w.extend(key_words(n));
    }
    w
}

/// The surface `phrase` names: its id, its name in words, a nickname, "surface N" (the number
/// listed), a scanned feature on it ("the door", "long ledge, upper left", see [`attach_features`]), or a
/// position on the projectors ("left", "top", "in front" is the largest, most central). An
/// unclear phrase is answered with the candidates.
pub fn resolve_place(surfaces: &[RoomSurface], phrase: &str) -> Result<String, Unclear> {
    let raw = phrase.trim();
    if surfaces.is_empty() {
        return Err(Unclear::plain(
            "The room has no mapped surfaces yet: map one first.",
        ));
    }
    if raw.is_empty() {
        return Err(everything(surfaces, "Say which surface."));
    }
    if let Some(s) = surfaces.iter().find(|s| s.id.eq_ignore_ascii_case(raw)) {
        return Ok(s.id.clone());
    }
    let keys = key_words(raw);
    let joined = keys.join(" ");
    let nick: Vec<&RoomSurface> = surfaces
        .iter()
        .filter(|s| s.nicknames.iter().any(|n| key_words(n).join(" ") == joined))
        .collect();
    if !nick.is_empty() {
        return one_of(&nick, raw);
    }
    if let Some(n) = number_in(&keys) {
        let listed = surfaces.iter().find(|s| s.number == n);
        // A surface whose id reads "surface N" is what the editor shows by that name.
        let labelled = surfaces.iter().find(|s| {
            let k = key_words(&s.name);
            k == ["surface".to_string(), n.to_string()] || (n == 1 && k == ["surface"])
        });
        return match (labelled, listed) {
            (Some(a), Some(b)) if a.id != b.id => one_of(&[a, b], raw),
            (Some(s), _) | (None, Some(s)) => Ok(s.id.clone()),
            (None, None) => Err(everything(
                surfaces,
                &format!("There is no surface {n}: the room has {}.", surfaces.len()),
            )),
        };
    }
    let wanted = sorted(keys.clone());
    let named: Vec<&RoomSurface> = surfaces
        .iter()
        .filter(|s| sorted(key_words(&s.name)) == wanted)
        .collect();
    if !named.is_empty() {
        return one_of(&named, raw);
    }
    let featured: Vec<&RoomSurface> = surfaces
        .iter()
        .filter(|s| s.features.iter().any(|f| key_words(f).join(" ") == joined))
        .collect();
    if !featured.is_empty() {
        return one_of(&featured, raw);
    }
    let pinned: Vec<&RoomSurface> = surfaces
        .iter()
        .filter(|s| {
            s.pins
                .iter()
                .any(|p| key_words(&p.name).join(" ") == joined)
        })
        .collect();
    if !pinned.is_empty() {
        return one_of(&pinned, raw);
    }
    let dirs: Vec<Direction> = keys.iter().filter_map(|w| direction(w)).collect();
    if !dirs.is_empty() {
        let rest: Vec<&String> = keys
            .iter()
            .filter(|w| direction(w).is_none() && w.as_str() != "surface")
            .collect();
        let narrowed: Vec<&RoomSurface> = surfaces
            .iter()
            .filter(|s| {
                let w = all_words(s);
                rest.iter().all(|r| w.contains(r))
            })
            .collect();
        let pool: Vec<&RoomSurface> = if narrowed.is_empty() {
            surfaces.iter().collect()
        } else {
            narrowed
        };
        return by_direction(&pool, &dirs, raw);
    }
    let partial: Vec<&RoomSurface> = surfaces
        .iter()
        .filter(|s| {
            let w = all_words(s);
            !keys.is_empty() && keys.iter().all(|k| w.contains(k))
        })
        .collect();
    if !partial.is_empty() {
        return one_of(&partial, raw);
    }
    Err(everything(
        surfaces,
        &format!("No surface is called \"{raw}\"."),
    ))
}

/// A named pin resolved from the room's mapped surfaces (`Surface::pins`).
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPin {
    /// Surface holding the pin.
    pub surface_id: String,
    /// Projector that surface draws on.
    pub projector: String,
    /// The pin's own name ("light switch").
    pub name: String,
    /// Position in normalised projector coordinates (`0..1`).
    pub output_at: [f32; 2],
}

const PIN_ACTION_WORDS: &[&str] = &[
    "keep", "away", "from", "stay", "clear", "avoid", "around", "near", "off", "point", "look",
    "show", "me", "don", "t", "dont", "not", "go",
];

/// Resolves a named surface pin from `phrase` (e.g. `"light switch"` or
/// `"keep away from the light switch"`).
pub fn resolve_pin(surfaces: &[RoomSurface], phrase: &str) -> Result<ResolvedPin, Unclear> {
    let raw = phrase.trim();
    let all_pins: Vec<ResolvedPin> = surfaces
        .iter()
        .flat_map(|s| {
            s.pins.iter().map(move |p| ResolvedPin {
                surface_id: s.id.clone(),
                projector: s.projector.clone(),
                name: p.name.clone(),
                output_at: [p.output_at[0] as f32, p.output_at[1] as f32],
            })
        })
        .collect();
    if all_pins.is_empty() {
        return Err(Unclear::plain(
            "No named pins are marked on any surface yet.",
        ));
    }
    let clean: Vec<String> = key_words(raw)
        .into_iter()
        .filter(|w| !PIN_ACTION_WORDS.contains(&w.as_str()))
        .collect();
    let joined = clean.join(" ");
    let mut matches: Vec<&ResolvedPin> = all_pins
        .iter()
        .filter(|p| !joined.is_empty() && key_words(&p.name).join(" ") == joined)
        .collect();
    if matches.is_empty() && !clean.is_empty() {
        matches = all_pins
            .iter()
            .filter(|p| {
                let pw = key_words(&p.name);
                clean.iter().all(|w| pw.contains(w))
            })
            .collect();
    }
    match matches.as_slice() {
        [only] => Ok((*only).clone()),
        [] => {
            let names: Vec<String> = all_pins
                .iter()
                .map(|p| format!("{} (on {})", p.name, p.surface_id))
                .collect();
            Err(Unclear {
                message: format!(
                    "No pin is called \"{raw}\". Known pins: {}.",
                    names.join(", ")
                ),
                candidates: all_pins.iter().map(|p| p.name.clone()).collect(),
            })
        }
        many => Err(Unclear {
            message: format!(
                "\"{raw}\" could be {}. Which one?",
                many.iter()
                    .map(|p| format!("{} (on {})", p.name, p.surface_id))
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            candidates: many
                .iter()
                .map(|p| format!("{}:{}", p.surface_id, p.name))
                .collect(),
        }),
    }
}

impl super::CompanionConfig {
    /// Adds a visible, undoable keep-away dead zone centered around a resolved surface pin.
    pub fn add_pin_dead_zone(&mut self, pin: &ResolvedPin, half_radius: f32) -> super::DeadZone {
        let r = if half_radius.is_finite() {
            half_radius.clamp(0.025, 0.25)
        } else {
            0.06
        };
        let x = (pin.output_at[0] - r).clamp(0.0, (1.0 - r * 2.0).max(0.0));
        let y = (pin.output_at[1] - r).clamp(0.0, (1.0 - r * 2.0).max(0.0));
        let w = (r * 2.0).min(1.0 - x);
        let h = (r * 2.0).min(1.0 - y);
        let label = format!("Keep away from {}", pin.name);
        let id = self.fresh_dead_zone_id(&pin.name);
        let zone = super::DeadZone {
            id,
            label,
            rect: [x, y, w, h],
            reason: super::DeadZoneReason::UserBlocked,
            outline: Vec::new(),
        };
        self.dead_zones.push(zone.clone());
        zone
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    fn surf(id: &str, number: usize, across: f64, y: f64, area: f64, nick: &[&str]) -> RoomSurface {
        RoomSurface {
            id: id.into(),
            name: surface_name(id),
            nicknames: nick.iter().map(|n| (*n).to_string()).collect(),
            features: Vec::new(),
            pins: Vec::new(),
            number,
            projector: "p".into(),
            center: [across, y],
            size: [area.sqrt(), area.sqrt()],
            area,
            across,
        }
    }

    fn room() -> Vec<RoomSurface> {
        vec![
            surf("wall-left", 1, 0.2, 0.5, 0.3, &[]),
            surf("wall-main", 2, 0.5, 0.5, 0.6, &["the big wall"]),
            surf("shelf", 3, 0.8, 0.2, 0.05, &["top shelf", "Over the sofa"]),
            surf("surface-2", 4, 0.8, 0.8, 0.05, &[]),
        ]
    }

    #[test]
    fn ids_names_nicknames_and_numbers_resolve() {
        let r = room();
        assert_eq!(resolve_place(&r, "WALL-LEFT").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "the left wall").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "over the sofa").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "on the big wall").unwrap(), "wall-main");
        assert_eq!(resolve_place(&r, "surface 3").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "the third surface").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "#1").unwrap(), "wall-left");
        // A partial nickname still names it.
        assert_eq!(resolve_place(&r, "the sofa").unwrap(), "shelf");
    }

    #[test]
    fn a_number_that_is_also_a_label_asks_back() {
        let r = room();
        let e = resolve_place(&r, "surface 2").unwrap_err();
        assert_eq!(e.candidates, vec!["surface-2", "wall-main"]);
        assert!(e.message.ends_with("Which one?"), "{e}");
        let none = resolve_place(&r, "surface 9").unwrap_err();
        assert_eq!(none.candidates.len(), 4);
        assert!(none.message.contains("no surface 9"), "{none}");
    }

    #[test]
    fn positions_need_no_camera() {
        let r = room();
        assert_eq!(resolve_place(&r, "the wall in front").unwrap(), "wall-main");
        assert_eq!(resolve_place(&r, "left").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "the top one").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "bottom").unwrap(), "surface-2");
        assert_eq!(resolve_place(&r, "middle").unwrap(), "wall-main");
        // Two equally small surfaces: ask.
        let e = resolve_place(&r, "the smallest").unwrap_err();
        assert_eq!(e.candidates.len(), 2);
        // Right is a tie between the shelf and surface-2.
        assert!(resolve_place(&r, "right").is_err());
        assert_eq!(resolve_place(&r, "top right").unwrap(), "shelf");
    }

    #[test]
    fn unknown_and_empty_places_list_everything() {
        let r = room();
        let e = resolve_place(&r, "the ceiling").unwrap_err();
        assert_eq!(e.candidates.len(), 4);
        assert!(e.message.contains("\"top shelf\""), "{e}");
        assert!(resolve_place(&r, "  ")
            .unwrap_err()
            .message
            .starts_with("Say"));
        assert!(resolve_place(&[], "left")
            .unwrap_err()
            .candidates
            .is_empty());
        let shared = vec![
            surf("a", 1, 0.2, 0.5, 0.3, &["shelf"]),
            surf("b", 2, 0.8, 0.5, 0.3, &["shelf"]),
        ];
        assert_eq!(
            resolve_place(&shared, "the shelf").unwrap_err().candidates,
            ["a", "b"]
        );
        assert_eq!(Unclear::plain("x").to_string(), "x");
    }

    fn scanned(name: &str, projector: &str, x: f64, y: f64) -> ScannedPlace {
        ScannedPlace {
            name: name.into(),
            projector: projector.into(),
            center: [x, y],
        }
    }

    /// The room with a scan: the door on the left wall, a ledge on the shelf, a bowl on two
    /// surfaces, and features that sit on no surface.
    fn scanned_room() -> Vec<RoomSurface> {
        let mut r = room();
        attach_features(
            &mut r,
            &[
                // Inside both the left and the main wall's boxes: the smaller one has it.
                scanned("the door", "p", 0.2, 0.6),
                scanned("ledge 1", "p", 0.8, 0.2),
                scanned("Ledge 1", "p", 0.8, 0.21),
                scanned("bowl", "p", 0.82, 0.8),
                scanned("bowl", "p", 0.5, 0.45),
                // Another projector with no surfaces, a feature off every surface, no name.
                scanned("ledge 1", "q", 0.5, 0.5),
                scanned("window", "p", 0.02, 0.02),
                scanned("the", "p", 0.5, 0.5),
            ],
        );
        r
    }

    #[test]
    fn scanned_features_name_the_surface_they_sit_on() {
        let r = scanned_room();
        assert_eq!(r[0].features, ["door"]);
        assert_eq!(r[1].features, ["bowl"]);
        assert_eq!(r[2].features, ["ledge 1"], "one name once");
        assert_eq!(r[3].features, ["bowl"]);
        assert_eq!(resolve_place(&r, "the door").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "on the door").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "ledge 1").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "the ledge").unwrap(), "shelf");
        assert_eq!(resolve_place(&r, "the left ledge").unwrap(), "shelf");
        // A feature on two surfaces asks back.
        let bowl = resolve_place(&r, "the bowl").unwrap_err();
        assert_eq!(bowl.candidates, ["wall-main", "surface-2"]);
        assert!(bowl.message.contains("with bowl"), "{bowl}");
        // A feature on no surface names nothing.
        assert!(resolve_place(&r, "the window").is_err());
        assert_eq!(
            describe(&r[2]),
            "shelf (surface 3, \"top shelf\", \"Over the sofa\", with ledge 1)"
        );
        // Names and nicknames still come first, and positions still work.
        assert_eq!(resolve_place(&r, "the left wall").unwrap(), "wall-left");
        assert_eq!(resolve_place(&r, "middle").unwrap(), "wall-main");
        // With no scan nothing is listed and nothing changes.
        assert!(room().iter().all(|s| s.features.is_empty()));
        let json = serde_json::to_value(&room()[0]).unwrap();
        assert!(json.get("features").is_none(), "{json}");
    }

    #[test]
    fn the_demo_room_is_listed_with_places_and_sizes() {
        let mut p = demo_project();
        p.surfaces[2].nicknames = vec!["the shelf".into()];
        let r = room_surfaces(&p);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].name, "wall left");
        assert_eq!(r[1].number, 2);
        // wall-right fills the right projector; the logo is a small part of it.
        assert!((r[1].area - 1.0).abs() < 1e-6, "{:?}", r[1]);
        assert!(r[2].area < 0.2 && r[2].area > 0.0);
        assert!(r[0].across < 0.5 && r[1].across > 0.5);
        assert_eq!(resolve_place(&r, "surface 2").unwrap(), "wall-right");
        assert_eq!(resolve_place(&r, "on the shelf").unwrap(), "logo");
        assert_eq!(
            resolve_place(&r, "the wall in front").unwrap(),
            "wall-right"
        );
        assert_eq!(describe(&r[2]), "logo (surface 3, \"the shelf\")");
    }

    #[test]
    fn room_surfaces_lists_pins_and_resolves_keep_away_pin() {
        let mut p = demo_project();
        p.surfaces[0].pins.push(crate::project::Pin {
            name: "light switch".into(),
            at: Vec2::new(0.25, 0.5),
        });
        let r = room_surfaces(&p);
        assert_eq!(r[0].pins.len(), 1);
        assert_eq!(r[0].pins[0].name, "light switch");
        assert_eq!(resolve_place(&r, "the light switch").unwrap(), "wall-left");

        let resolved = resolve_pin(&r, "keep away from the light switch").unwrap();
        assert_eq!(resolved.surface_id, "wall-left");
        assert_eq!(resolved.name, "light switch");

        let mut cfg = super::super::CompanionConfig::default();
        let dz = cfg.add_pin_dead_zone(&resolved, 0.06);
        assert!(dz.contains(resolved.output_at[0], resolved.output_at[1]));
        assert_eq!(cfg.dead_zones.len(), 1);
    }
}
