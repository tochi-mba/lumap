//! Building a made show's layers and cue list from a [`Score`].

use super::looks::{Scene, CALM, HIGH, MID, OPENING};
use super::{
    canvases, cast, clear, moments, opacity, party, slug, Made, Moment, Score, Stage, SurfacePart,
    Tier, What, MAX_SECONDS, MIN_SECONDS, PREFIX,
};
use crate::cues::{Cue, CueRole};
use crate::params::ParamValue;
use crate::project::Project;
use std::collections::BTreeMap;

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
    let parts = cast::cast_surfaces(&cast::surface_cards(project));
    build_keeping(project, seconds, score, soft, &parts, false)
}

/// [`build_with`], using `parts` (such as scan-measured parts from `Editor::surface_parts`)
/// and with `keep_surfaces` leaving the levels of your own surfaces alone: the made looks go
/// on top of what they show instead of turning them off (and the last cue darkens only what
/// the show made).
pub fn build_keeping(
    project: &mut Project,
    seconds: f64,
    score: Option<&Score>,
    soft: &[String],
    parts: &BTreeMap<String, SurfacePart>,
    keep_surfaces: bool,
) -> Result<Made, String> {
    let limit = score.map_or(f64::INFINITY, Score::seconds);
    let seconds = if seconds.is_finite() {
        seconds.min(limit).clamp(MIN_SECONDS, MAX_SECONDS)
    } else {
        MIN_SECONDS
    };
    make(project, seconds, score, soft, parts, keep_surfaces)
}

/// [`build_keeping`], exactly `seconds` long: a party goes on past [`MAX_SECONDS`].
pub(super) fn make(
    project: &mut Project,
    seconds: f64,
    score: Option<&Score>,
    soft: &[String],
    parts: &BTreeMap<String, SurfacePart>,
    keep_surfaces: bool,
) -> Result<Made, String> {
    let mut draft = project.clone();
    clear(&mut draft);
    let canvases = canvases(&draft, soft, parts);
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
