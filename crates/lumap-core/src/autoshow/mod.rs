//! A whole show made from what is already mapped: every surface gets a stack of looks, every
//! scanned projector the effects that follow its real room, and a cue list that runs itself
//! brings them in and out. With music the list is a choreography: scenes change where the song
//! goes into another part ([`crate::song_parts`]) and a part that comes back brings its scene
//! back; in a song whose parts are not known they change on the first beat of a phrase. Quiet
//! passages get slow fades and calm looks, loud ones get fast cuts and a hit of light on every
//! bar, and looks with a pulse run at the song's tempo.
//!
//! Everything it makes carries the [`PREFIX`], so making the show again replaces the last one
//! and leaves the surfaces, content and cues you made yourself alone. Pure: the songs arrive
//! as a [`Score`] someone else listened for.

mod cast;
mod looks;
mod own;
mod parts;
mod party;
mod rebuild;

pub use cast::{cast_surfaces, surface_cards, SurfaceCard, SurfacePart};
pub(crate) use own::free_own_ids;
pub use own::{own_id, OWN_PREFIX};
pub use party::{build_party, PARTY_SECONDS};
pub use rebuild::rebuild_song;

use crate::cues::{Cue, CueRole};
use crate::params::ParamValue;
use crate::project::{BlendMode, Crop, Fit, Project, RoomEffect, Source, SourceKind, Surface};
use crate::song_parts::SongPart;
use crate::warp::{Quad, WarpKind};
use looks::{Ink, Scene, AURORA, CALM, FLASH, HIGH, HIT_ACCENT, HIT_MAIN, MID, OPENING};
use std::collections::BTreeMap;

/// What every surface, content and cue of a made show starts with.
pub const PREFIX: &str = "show-";
/// The shortest show that can be made, in seconds.
pub const MIN_SECONDS: f64 = 30.0;
/// The longest show that can be made, in seconds.
pub const MAX_SECONDS: f64 = 3600.0;
/// How long the last cue takes to fade to dark, in seconds.
pub const END_FADE: f64 = 6.0;
/// The most smaller surfaces per projector that get their own looks.
const MAX_ACCENTS: usize = 6;

/// One song as the show hears it, on the show's timeline.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Song {
    /// When it starts, in seconds.
    pub start: f64,
    /// When it ends, in seconds.
    pub end: f64,
    /// Its tempo in beats per minute (`0` when no clear beat was heard).
    pub bpm: f64,
    /// When each bar begins, in seconds, in order (or loudness windows when `bpm == 0`).
    pub bars: Vec<f64>,
    /// How loud and busy each bar is, `0..=1`; one per bar.
    pub energy: Vec<f64>,
    /// How many beats make its bar as heard or set (`3` or `4`); `0` when not known, and then
    /// told from the spacing of its bars.
    pub per_bar: u8,
    /// How loud its loud bars are, in decibels under full scale, when it was measured.
    pub loudness: Option<f64>,
    /// The parts of the song on the show's timeline; empty when they are not known.
    pub parts: Vec<SongPart>,
}

impl Song {
    /// True when the song has a clear, usable tempo.
    #[must_use]
    pub fn has_clear_beat(&self) -> bool {
        self.bpm.is_finite() && self.bpm > 0.0
    }

    /// Beats per bar (`3.0` for 3/4, `4.0` for 4/4): the known [`Song::per_bar`], else told
    /// from bar spacing and tempo. `4.0` for a song with no clear beat.
    #[must_use]
    pub fn beats_per_bar(&self) -> f64 {
        if !self.has_clear_beat() {
            return 4.0;
        }
        if matches!(self.per_bar, 3 | 4) {
            return f64::from(self.per_bar);
        }
        if self.bars.len() < 2 {
            return 4.0;
        }
        let mut gaps: Vec<f64> = self
            .bars
            .windows(2)
            .map(|w| w[1] - w[0])
            .filter(|g| g.is_finite() && *g > 0.05)
            .collect();
        if gaps.is_empty() {
            return 4.0;
        }
        gaps.sort_by(f64::total_cmp);
        let beats = gaps[gaps.len() / 2] * self.bpm / 60.0;
        if (beats - 3.0).abs() < 0.38 {
            3.0
        } else {
            4.0
        }
    }

    /// Local tempo around `bar_index` in beats per minute, following tempo drifts in `bars`.
    #[must_use]
    pub fn local_bpm(&self, bar_index: usize) -> f64 {
        let base = if self.has_clear_beat() {
            self.bpm
        } else {
            100.0
        };
        if !self.has_clear_beat() || self.bars.len() < 2 {
            return base;
        }
        let per_bar = self.beats_per_bar();
        let lo = bar_index.saturating_sub(1);
        let hi = (bar_index + 3).min(self.bars.len() - 1);
        let mut gaps: Vec<f64> = (lo..hi)
            .map(|k| self.bars[k + 1] - self.bars[k])
            .filter(|g| g.is_finite() && *g > 0.05)
            .collect();
        if gaps.is_empty() {
            return base;
        }
        gaps.sort_by(f64::total_cmp);
        let local = per_bar * 60.0 / gaps[gaps.len() / 2];
        if local.is_finite() {
            local.clamp(30.0, 300.0)
        } else {
            base
        }
    }
}

/// The music a show is made to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Score {
    /// The songs, in playing order.
    pub songs: Vec<Song>,
}

impl Score {
    /// The score of a show without music: a steady pulse that starts quietly, builds in waves
    /// to a peak and comes down again, so a silent show has the same shape as one with songs.
    #[must_use]
    pub fn silent(seconds: f64) -> Self {
        let bar = 2.5;
        let count = (seconds / bar).floor().max(1.0) as usize;
        let bars: Vec<f64> = (0..count).map(|i| i as f64 * bar).collect();
        let energy = bars
            .iter()
            .map(|t| {
                let x = t / seconds.max(bar);
                let arc = (std::f64::consts::PI * x).sin().max(0.0).powf(0.8);
                let waves = 0.72 + 0.28 * (std::f64::consts::TAU * 3.0 * x).sin();
                (0.1 + 0.9 * arc * waves).clamp(0.0, 1.0)
            })
            .collect();
        Self {
            songs: vec![Song {
                start: 0.0,
                end: seconds,
                bpm: 96.0,
                bars,
                energy,
                per_bar: 4,
                ..Song::default()
            }],
        }
    }

    /// When the last song ends.
    #[must_use]
    pub fn seconds(&self) -> f64 {
        self.songs.iter().map(|s| s.end).fold(0.0, f64::max)
    }
}

/// What [`build`] made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Made {
    /// Cues in the new list.
    pub cues: usize,
    /// Scenes among them (the rest are hits on the bar).
    pub scenes: usize,
    /// Surfaces added to carry the looks.
    pub layers: usize,
    /// How long the show runs, in seconds.
    pub seconds: f64,
}

/// True for the id of something a made show added.
#[must_use]
pub fn is_made(id: &str) -> bool {
    id.starts_with(PREFIX)
}

/// True for the parameter address of something a made show added: `/surface/show-.../...`
/// and `/source/show-.../...`. Lists meant for people (the phone remote's faders) leave them
/// out, as the made show's own cues drive them.
#[must_use]
pub fn is_made_address(address: &str) -> bool {
    let mut parts = address.trim_start_matches('/').split('/');
    matches!(parts.next(), Some("surface" | "source")) && parts.next().is_some_and(is_made)
}

/// Takes a made show out again: its surfaces, content and cues. Returns how many things went.
pub fn clear(project: &mut Project) -> usize {
    let before = project.surfaces.len() + project.sources.len() + project.cues.len();
    project.surfaces.retain(|s| !is_made(&s.id));
    project.sources.retain(|s| !is_made(&s.id));
    project.cues.retain(|c| !is_made(&c.id));
    before - (project.surfaces.len() + project.sources.len() + project.cues.len())
}

/// How loud a stretch of music is, which decides how the show moves through it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tier {
    Calm,
    Mid,
    High,
}

/// What happens at one moment of the show.
#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    /// A new scene fades in.
    Scene(Tier),
    /// Light hits every surface at once, then falls away over a beat.
    Hit,
    /// The show fades to dark and ends.
    Dark,
}

/// One moment on the show's timeline.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Moment {
    at: f64,
    what: What,
    fade: f64,
    bpm: f64,
    /// The song and the group of the part this scene opens: a part that comes back brings the
    /// scene it had back. `None` takes the next scene there is.
    part: Option<(usize, u16)>,
}

/// The quietest and loudest thirds of a song's bars, by rank: every song gets calm, middle and
/// loud stretches however evenly it was mastered. A bar is only calm when it is also clearly
/// quieter than the song's loudest.
fn tiers(song: &Song) -> Vec<Tier> {
    let groups: Vec<f64> = song
        .bars
        .chunks(4)
        .enumerate()
        .map(|(g, chunk)| {
            let e: Vec<f64> = (0..chunk.len())
                .map(|k| song.energy.get(g * 4 + k).copied().unwrap_or(0.5))
                .map(|v| {
                    if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.5
                    }
                })
                .collect();
            e.iter().sum::<f64>() / e.len().max(1) as f64
        })
        .collect();
    let mut sorted = groups.clone();
    sorted.sort_by(f64::total_cmp);
    let at = |q: f64| {
        let i = ((sorted.len().saturating_sub(1)) as f64 * q).round() as usize;
        sorted.get(i).copied().unwrap_or(0.5)
    };
    let (low, high, top) = (at(0.3), at(0.7), at(1.0));
    let mut out: Vec<Tier> = groups
        .iter()
        .map(|&e| {
            if top - at(0.0) < 0.05 {
                Tier::Mid
            } else if e >= high {
                Tier::High
            } else if e <= low && e < top * 0.8 {
                Tier::Calm
            } else {
                Tier::Mid
            }
        })
        .collect();
    // One odd group between two alike is the analysis wavering, not the song changing.
    for i in 1..out.len().saturating_sub(1) {
        if out[i - 1] == out[i + 1] && out[i] != out[i - 1] {
            out[i] = out[i - 1];
        }
    }
    out
}

/// Moments emitted for one song on the show's timeline.
fn song_moments(song: &Song, song_index: usize, evening: f64, out: &mut Vec<Moment>) {
    let has_beat = song.has_clear_beat();
    let fallback_bpm = if has_beat { song.bpm } else { 100.0 };
    // A song after the first comes in over one of its bars: three beats in a waltz.
    let opening_fade = if song_index == 0 {
        4.0
    } else {
        (60.0 / fallback_bpm) * song.beats_per_bar()
    };
    if parts::moments(song, song_index, evening, opening_fade, out) {
        return;
    }
    let tiers = tiers(song);
    if tiers.is_empty() {
        out.push(Moment {
            at: song.start.max(0.0),
            what: What::Scene(Tier::Mid),
            fade: opening_fade,
            bpm: fallback_bpm,
            part: None,
        });
        return;
    }
    let hit = |at: f64, local_beat: f64| Moment {
        at,
        what: What::Hit,
        fade: local_beat,
        bpm: 60.0 / local_beat,
        part: None,
    };
    let mut in_section = 0;
    for (g, &tier) in tiers.iter().enumerate() {
        if g > 0 && tiers[g - 1] != tier {
            in_section = 0;
        }
        let bar_idx = g * 4;
        let bpm = song.local_bpm(bar_idx);
        let beat = 60.0 / bpm;
        let start = if g == 0 {
            song.start.max(0.0)
        } else {
            song.bars[bar_idx]
        };
        let fade = phrase_fade(has_beat, g == 0, opening_fade, tier, beat);
        let scene = Moment {
            at: start,
            what: What::Scene(tier),
            fade,
            bpm,
            part: None,
        };
        if has_beat {
            match tier {
                Tier::Calm | Tier::Mid if in_section % 2 == 0 => out.push(scene),
                Tier::Calm => {}
                Tier::Mid => out.push(hit(start, beat)),
                Tier::High => {
                    out.push(scene);
                    out.extend(
                        song.bars
                            .iter()
                            .skip(bar_idx + 1)
                            .take(3)
                            .map(|&b| hit(b, beat)),
                    );
                }
            }
            if g > 0 && tier != Tier::High {
                push_mid_phrase_drop(song, bar_idx, out);
            }
        } else if g == 0 || in_section % 2 == 0 {
            out.push(scene);
        }
        in_section += 1;
    }
}

fn phrase_fade(has_beat: bool, is_first: bool, opening_fade: f64, tier: Tier, beat: f64) -> f64 {
    if is_first {
        return opening_fade;
    }
    if !has_beat {
        return match tier {
            Tier::Calm => 4.0,
            Tier::Mid => 2.5,
            Tier::High => 1.5,
        };
    }
    match tier {
        Tier::Calm => beat * 8.0,
        Tier::Mid => beat * 2.0,
        Tier::High => beat * 0.5,
    }
}

fn push_mid_phrase_drop(song: &Song, bar_idx: usize, out: &mut Vec<Moment>) {
    let group_end = (bar_idx + 4).min(song.bars.len());
    for k in (bar_idx + 1)..group_end {
        let prev_e = song.energy.get(k - 1).copied().unwrap_or(0.5);
        let curr_e = song.energy.get(k).copied().unwrap_or(0.5);
        if prev_e.is_finite() && curr_e.is_finite() && curr_e - prev_e >= 0.35 && curr_e >= 0.72 {
            let drop_bpm = song.local_bpm(k);
            let drop_beat = 60.0 / drop_bpm;
            out.push(Moment {
                at: song.bars[k],
                what: What::Scene(Tier::High),
                fade: drop_beat * 0.5,
                bpm: drop_bpm,
                part: None,
            });
            for &b in &song.bars[(k + 1)..group_end] {
                out.push(Moment {
                    at: b,
                    what: What::Hit,
                    fade: drop_beat,
                    bpm: drop_bpm,
                    part: None,
                });
            }
            break;
        }
    }
}

/// Every moment of the show, in order: scenes where a song goes into another part (when its
/// parts are known), else on the first bar of a phrase (or on loudness changes when a song has
/// no clear beat), hits on the bars of loud stretches and drops, and the fade to dark at the
/// end.
fn moments(score: &Score, seconds: f64) -> Vec<Moment> {
    let dark = (seconds - END_FADE).max(seconds / 2.0);
    let mut out: Vec<Moment> = Vec::new();
    let evening = parts::loudest(score);
    for (n, song) in score.songs.iter().enumerate() {
        song_moments(song, n, evening, &mut out);
    }
    out.retain(|m| m.at.is_finite() && m.at >= 0.0 && m.at < dark - 1.0);
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    let mut last = f64::NEG_INFINITY;
    out.retain(|m| {
        let keep = m.at - last >= 0.3;
        if keep {
            last = m.at;
        }
        keep
    });
    if out.first().is_none_or(|m| m.at > 0.0) {
        out.insert(
            0,
            Moment {
                at: 0.0,
                what: What::Scene(Tier::Calm),
                fade: 4.0,
                bpm: score
                    .songs
                    .first()
                    .filter(|s| s.has_clear_beat())
                    .map_or(100.0, |s| s.bpm),
                part: None,
            },
        );
    }
    out.push(Moment {
        at: dark,
        what: What::Dark,
        fade: seconds - dark,
        bpm: 100.0,
        part: None,
    });
    out
}

/// A surface of the show's own that the looks are stacked on.
#[derive(Debug, Clone)]
struct Canvas {
    surface: Surface,
    main: bool,
    /// What it plays: [`SurfacePart::KeepDark`] gets no looks and the Star waits for its moment.
    part: SurfacePart,
    /// As big as the main one or bigger: a hit is no brighter on it than on the main one.
    big: bool,
    /// Out of the projector's focus: thin looks are swapped for broad ones.
    soft: bool,
}

/// The surfaces of the show: the biggest visible ones of each projector. The main one is its
/// Stage; without one, the biggest that is not the Star; up to six more are accents. Those kept
/// dark come on top of these, to be turned off. Those named in `soft` are out of focus.
fn canvases(project: &Project, soft: &[String]) -> Vec<Canvas> {
    let area = |s: &Surface| {
        let pts = s.warp.points();
        let (mut lo, mut hi) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for p in &pts {
            lo = (lo.0.min(p.x), lo.1.min(p.y));
            hi = (hi.0.max(p.x), hi.1.max(p.y));
        }
        if pts.is_empty() {
            0.0
        } else {
            (hi.0 - lo.0) * (hi.1 - lo.1)
        }
    };
    let parts = cast_surfaces(&surface_cards(project));
    let part = |s: &Surface| parts.get(&s.id).copied().unwrap_or(SurfacePart::Spark);
    let mut out = Vec::new();
    for output in &project.outputs {
        let mut own: Vec<&Surface> = project
            .surfaces
            .iter()
            .filter(|s| s.output == output.id && s.visible && !is_made(&s.id))
            .collect();
        own.sort_by(|a, b| area(b).total_cmp(&area(a)));
        let mut lit = 0;
        own.retain(|s| {
            let dark = part(s) == SurfacePart::KeepDark;
            lit += usize::from(!dark);
            dark || lit <= 1 + MAX_ACCENTS
        });
        let first = |fits: fn(SurfacePart) -> bool| own.iter().position(|s| fits(part(s)));
        let main = first(|p| p == SurfacePart::Stage)
            .or_else(|| first(|p| !matches!(p, SurfacePart::KeepDark | SurfacePart::Star)))
            .or_else(|| first(|p| p == SurfacePart::Star));
        let main_area = main.map_or(0.0, |i| area(own[i]));
        for (i, s) in own.into_iter().enumerate() {
            out.push(Canvas {
                surface: s.clone(),
                main: main == Some(i),
                part: part(s),
                big: area(s) >= main_area,
                soft: soft.contains(&s.id),
            });
        }
    }
    out
}

fn room_slug(effect: RoomEffect) -> &'static str {
    match effect {
        RoomEffect::Trace => "trace",
        RoomEffect::Snow => "snow",
        RoomEffect::MarbleRun => "marbles",
        RoomEffect::Letters => "letters",
        RoomEffect::ShadowFill => "shadow-fill",
        RoomEffect::ShadowMonsters => "shadow-monsters",
        RoomEffect::Bounce => "bounce",
        // Light and relief
        RoomEffect::Topography => "contours",
        RoomEffect::RoomArcs => "arcs",
        RoomEffect::Kintsugi => "kintsugi",
        RoomEffect::ShadowPortals => "portals",
        // Physics and nature
        RoomEffect::Waterfall => "waterfall",
        RoomEffect::ShadowVines => "shadow-vines",
        RoomEffect::AcousticRipples => "acoustic-ripples",
        RoomEffect::Fireflies => "fireflies",
        // The room wonders
        RoomEffect::Tide => "tide",
        RoomEffect::Blueprint => "blueprint",
        RoomEffect::LaserSweep => "laser-sweep",
        RoomEffect::Frost => "frost",
        RoomEffect::WindowLight => "window-light",
        RoomEffect::Lanterns => "lanterns",
        RoomEffect::Peekaboo => "peekaboo",
        RoomEffect::Cobwebs => "cobwebs",
        RoomEffect::BlackHole => "black-hole",
        RoomEffect::Thunderstorm => "thunderstorm",
        RoomEffect::RoomApart => "apart",
        RoomEffect::SecondAgo => "second_ago",
        RoomEffect::KeepShadow => "keep_shadow",
        RoomEffect::Stillness => "stillness",
    }
}

/// The show being put together: the project, and the layers made so far.
struct Stage<'a> {
    project: &'a mut Project,
    canvases: Vec<Canvas>,
    layers: Vec<String>,
    z: i32,
    /// The first big part is still to come: the Star is dark until then.
    star_waits: bool,
}

impl Stage<'_> {
    fn add_source(&mut self, source: Source) {
        if !self.project.sources.iter().any(|s| s.id == source.id) {
            self.project.sources.push(source);
        }
    }

    fn add_layer(&mut self, surface: Surface) -> String {
        let id = surface.id.clone();
        if !self.layers.contains(&id) {
            self.layers.push(id.clone());
            self.project.surfaces.push(surface);
            self.z += 1;
        }
        id
    }

    /// The layer that shows `ink` on a canvas, made the first time it is asked for.
    fn layer(&mut self, canvas: usize, ink: &Ink, bpm: f64) -> String {
        // Thin lines blur away on a soft surface: a broad look goes there instead.
        let ink = if self.canvases[canvas].soft && ink.thin() {
            &AURORA
        } else {
            ink
        };
        let source = ink.source(bpm);
        let base = &self.canvases[canvas].surface;
        let id = format!(
            "{PREFIX}{}-{}",
            base.id,
            source.id.trim_start_matches(PREFIX)
        );
        let surface = Surface {
            id,
            source: source.id.clone(),
            z: self.z,
            visible: true,
            opacity: 0.0,
            blend_mode: ink.blend,
            crop: Crop::default(),
            fit: Fit::default(),
            locked: true,
            ..base.clone()
        };
        self.add_source(source);
        self.add_layer(surface)
    }

    /// The layer that runs a room effect over a whole scanned projector.
    fn room(&mut self, output: &str, effect: RoomEffect) -> String {
        let slug = room_slug(effect);
        let source = Source {
            id: format!("{PREFIX}{output}-{slug}"),
            kind: SourceKind::Room {
                projector: output.to_string(),
                effect,
                color: effect.default_color(),
                speed: 1.0,
                text: String::new(),
                tuning: crate::project::RoomTuning::default(),
            },
        };
        let surface = Surface {
            id: format!("{PREFIX}{output}-room-{slug}"),
            output: output.to_string(),
            source: source.id.clone(),
            z: self.z,
            visible: true,
            opacity: 0.0,
            level: 1.0,
            source_quad: None,
            pins: Vec::new(),
            blend_mode: BlendMode::Add,
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(Quad::full_frame()),
            masks: Vec::new(),
            locked: true,
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        };
        self.add_source(source);
        self.add_layer(surface)
    }

    /// Whether canvas `c` gets light now. A Star that is all its projector has never waits.
    fn is_lit(&self, c: usize) -> bool {
        let canvas = &self.canvases[c];
        match canvas.part {
            SurfacePart::KeepDark => false,
            SurfacePart::Star => canvas.main || !self.star_waits,
            _ => true,
        }
    }

    /// Which layers a scene lights, and how much.
    fn light(&mut self, scene: &Scene, bpm: f64) -> BTreeMap<String, f64> {
        let mut lit = BTreeMap::new();
        let put = |lit: &mut BTreeMap<String, f64>, id: String, level: f64| {
            let slot = lit.entry(id).or_insert(0.0);
            *slot = slot.max(level);
        };
        for c in 0..self.canvases.len() {
            if !self.is_lit(c) {
                continue;
            }
            // By size, not by part: the biggest thing of a projector shows a scene's main looks.
            let (main, output) = (
                self.canvases[c].big,
                self.canvases[c].surface.output.clone(),
            );
            if main {
                for (ink, level) in scene.main {
                    let id = self.layer(c, ink, bpm);
                    put(&mut lit, id, *level);
                }
                // A projector with one surface shows the accents on it, turned down.
                let alone = !self.canvases.iter().any(|o| {
                    !o.main && o.part != SurfacePart::KeepDark && o.surface.output == output
                });
                if alone {
                    for (ink, level) in scene.accent {
                        let id = self.layer(c, ink, bpm);
                        put(&mut lit, id, level * 0.6);
                    }
                }
            } else {
                for (ink, level) in scene.accent {
                    let id = self.layer(c, ink, bpm);
                    put(&mut lit, id, *level);
                }
            }
        }
        let scanned: Vec<String> = self
            .project
            .outputs
            .iter()
            .filter(|o| o.scan.is_some())
            .filter(|o| self.canvases.iter().any(|c| c.surface.output == o.id))
            .map(|o| o.id.clone())
            .collect();
        for output in scanned {
            for (effect, level) in scene.room {
                let id = self.room(&output, *effect);
                put(&mut lit, id, *level);
            }
        }
        lit
    }

    /// The flash layers a hit lights.
    fn hit(&mut self) -> BTreeMap<String, f64> {
        let lit: Vec<usize> = (0..self.canvases.len())
            .filter(|c| self.is_lit(*c))
            .collect();
        lit.into_iter()
            .map(|c| {
                let level = if self.canvases[c].big {
                    HIT_MAIN
                } else {
                    HIT_ACCENT
                };
                (self.layer(c, &FLASH, 0.0), level)
            })
            .collect()
    }
}

fn opacity(id: &str) -> String {
    format!("/surface/{id}/opacity")
}

fn slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

/// Makes the show: `seconds` long, to `score` when there is music (a show without music gets
/// [`Score::silent`]). Whatever an earlier call made is replaced. Fails, leaving the project as
/// it was, when there is no visible surface to put a show on.
pub fn build(project: &mut Project, seconds: f64, score: Option<&Score>) -> Result<Made, String> {
    build_with(project, seconds, score, &[])
}

/// [`build`], keeping thin looks (lines, points, chases) off the surfaces named in `soft`:
/// those the projector's scan says are out of its focus, where thin lines blur away.
pub fn build_with(
    project: &mut Project,
    seconds: f64,
    score: Option<&Score>,
    soft: &[String],
) -> Result<Made, String> {
    build_keeping(project, seconds, score, soft, false)
}

/// [`build_with`], and with `keep_surfaces` the scenes leave the levels of your own surfaces
/// alone: the made looks go on top of what they show instead of turning them off (and the
/// last cue darkens only what the show made).
pub fn build_keeping(
    project: &mut Project,
    seconds: f64,
    score: Option<&Score>,
    soft: &[String],
    keep_surfaces: bool,
) -> Result<Made, String> {
    let limit = score.map_or(f64::INFINITY, Score::seconds);
    let seconds = if seconds.is_finite() {
        seconds.min(limit).clamp(MIN_SECONDS, MAX_SECONDS)
    } else {
        MIN_SECONDS
    };
    make(project, seconds, score, soft, keep_surfaces)
}

/// [`build_keeping`], exactly `seconds` long: a party goes on past [`MAX_SECONDS`].
fn make(
    project: &mut Project,
    seconds: f64,
    score: Option<&Score>,
    soft: &[String],
    keep_surfaces: bool,
) -> Result<Made, String> {
    let mut draft = project.clone();
    clear(&mut draft);
    let canvases = canvases(&draft, soft);
    if canvases.iter().all(|c| c.part == SurfacePart::KeepDark) {
        return Err(cast::nothing_to_light(&draft));
    }
    let silent;
    let score = match score {
        Some(s) if !s.songs.is_empty() => s,
        _ => {
            silent = Score::silent(seconds);
            &silent
        }
    };
    let mut moments = moments(score, seconds);
    party::ease_late(&mut moments);
    let z = draft.surfaces.iter().map(|s| s.z).max().unwrap_or(0) + 1;
    let mut stage = Stage {
        project: &mut draft,
        canvases,
        layers: Vec::new(),
        z,
        star_waits: false,
    };
    // First what every cue lights, which also makes the layers; then the cues, once every
    // layer is known, so each scene can turn the others off.
    let lit = lighting(&mut stage, &moments);
    let layers = stage.layers.clone();
    let own: Vec<String> = if keep_surfaces {
        Vec::new()
    } else {
        stage
            .canvases
            .iter()
            .map(|c| c.surface.id.clone())
            .collect()
    };
    let (cues, scenes) = cue_list(&moments, &lit, &own, &layers);
    let made = Made {
        cues: cues.len(),
        scenes,
        layers: layers.len(),
        seconds,
    };
    draft.cues.splice(0..0, cues);
    *project = draft;
    Ok(made)
}

/// What a cue lights: its name and the level of every layer it turns on.
type Lit = (String, BTreeMap<String, f64>);

/// What each moment lights, in order. Lighting a scene makes the layers it needs.
fn lighting(stage: &mut Stage<'_>, moments: &[Moment]) -> Vec<Lit> {
    let big = |m: &Moment| m.what == What::Scene(Tier::High);
    stage.star_waits = moments.iter().any(big);
    let (mut calm, mut mid, mut high) = (0, 0, 0);
    let mut last = "";
    let mut shown: BTreeMap<(usize, u16, Tier), &'static Scene> = BTreeMap::new();
    let mut lit: Vec<Lit> = Vec::new();
    for (i, m) in moments.iter().enumerate() {
        stage.star_waits &= !big(m);
        match m.what {
            What::Scene(tier) => {
                let key = m.part.map(|(song, group)| (song, group, tier));
                if let Some(scene) = key.and_then(|k| shown.get(&k)) {
                    last = scene.name;
                    lit.push((scene.name.to_string(), stage.light(scene, m.bpm)));
                    continue;
                }
                let (pool, n): (&'static [Scene], &mut usize) = match tier {
                    Tier::Calm => (&CALM, &mut calm),
                    Tier::Mid => (&MID, &mut mid),
                    Tier::High => (&HIGH, &mut high),
                };
                let mut scene = if i == 0 {
                    &OPENING
                } else {
                    &pool[*n % pool.len()]
                };
                if i > 0 {
                    *n += 1;
                    if scene.name == last {
                        scene = &pool[*n % pool.len()];
                        *n += 1;
                    }
                    if let Some(key) = key {
                        shown.insert(key, scene);
                    }
                }
                last = scene.name;
                lit.push((scene.name.to_string(), stage.light(scene, m.bpm)));
            }
            What::Hit => lit.push(("Hit".to_string(), stage.hit())),
            What::Dark => lit.push(("Dark".to_string(), BTreeMap::new())),
        }
    }
    lit
}

/// The cues for the moments and what each lights, and how many of them are scenes. A scene
/// sets every surface of the show (`own`) and every layer, so it turns the others off.
fn cue_list(
    moments: &[Moment],
    lit: &[Lit],
    own: &[String],
    layers: &[String],
) -> (Vec<Cue>, usize) {
    let flashes: Vec<String> = layers
        .iter()
        .filter(|id| id.ends_with("-flash"))
        .cloned()
        .collect();
    let mut cues = Vec::new();
    let mut scenes = 0;
    let number =
        |cues: &Vec<Cue>, name: &str| format!("{PREFIX}{:03}-{}", cues.len() + 1, slug(name));
    for (i, (m, (name, lit))) in moments.iter().zip(lit).enumerate() {
        let until_next = moments.get(i + 1).map(|next| next.at - m.at);
        let mut values = BTreeMap::new();
        if m.what == What::Hit {
            // A hit is two cues: the light lands at once, then falls away over a beat.
            for (id, level) in lit {
                values.insert(opacity(id), ParamValue::Number(*level));
            }
            cues.push(Cue {
                role: Some(CueRole::Hit),
                wait_for_go: false,
                id: number(&cues, "hit"),
                name: "Hit".into(),
                fade_seconds: 0.0,
                follow_seconds: Some(0.0),
                values,
            });
            cues.push(Cue {
                role: Some(CueRole::Hit),
                wait_for_go: false,
                id: number(&cues, "fall"),
                name: "Fall".into(),
                fade_seconds: m.fade.min(until_next.unwrap_or(m.fade)),
                follow_seconds: until_next,
                values: flashes
                    .iter()
                    .map(|id| (opacity(id), ParamValue::Number(0.0)))
                    .collect(),
            });
            continue;
        }
        scenes += 1;
        for id in own.iter().chain(layers) {
            let level = lit.get(id).copied().unwrap_or(0.0);
            values.insert(opacity(id), ParamValue::Number(level));
        }
        cues.push(Cue {
            role: None,
            wait_for_go: false,
            id: number(&cues, name),
            name: name.clone(),
            fade_seconds: m.fade.min(until_next.unwrap_or(m.fade)).max(0.0),
            follow_seconds: until_next,
            values,
        });
    }
    (cues, scenes)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod rebuild_tests;
