//! Making one song's stretch of a made show again, leaving the rest of the list as it is.
//!
//! The made cues are told from your own by their id (the [`PREFIX`]); where on the show's
//! timeline a cue goes is where the follow-ons of the cues before it bring it
//! ([`start_times`]). A fresh show is made to the whole score, and only its cues that go inside
//! the song's stretch replace the old ones there: every cue before and after it, made or yours,
//! keeps every byte, so the follow-on that leads into the song and the one that leads out of
//! it still land where they did.

use super::{build_keeping, is_made, opacity, Made, Score};
use crate::cues::{start_times, Cue};
use crate::params::ParamValue;
use crate::project::Project;
use std::collections::BTreeSet;

/// Two times on the timeline closer than this are the same moment.
const EPS: f64 = 1e-6;

/// True for a made cue that sets a whole scene (not a hit of light or its fall).
fn is_scene(cue: &Cue) -> bool {
    is_made(&cue.id) && !matches!(cue.name.as_str(), "Hit" | "Fall")
}

/// Makes the cues inside song `song` of `score` again (its stretch from its start to its end on
/// the show's timeline) and leaves every other cue as it is, made or yours. The new cues are cut
/// from a show made afresh with [`build_keeping`]'s arguments, so they are the cues a whole new
/// show would have there. Your own cues inside the stretch stay where they go.
///
/// Layers the new cues need that the show did not have yet are added; the scenes inside the
/// stretch turn every layer of the show off that they do not light, and the first made scene
/// after it turns off the layers that are new (the only change made outside the stretch, and
/// only when there are new layers). Fails, leaving the project as it was, when there is no made
/// show, the song is not in the score or its stretch is past the end of the made list.
pub fn rebuild_song(
    project: &mut Project,
    seconds: f64,
    score: &Score,
    song: usize,
    soft: &[String],
    keep_surfaces: bool,
) -> Result<Made, String> {
    let Some(stretch) = score.songs.get(song) else {
        return Err("That song is not in the music.".into());
    };
    if !project.cues.iter().any(|c| is_made(&c.id)) {
        return Err("Make the show first: there are no made cues to rebuild.".into());
    }
    let mut fresh = project.clone();
    let made = build_keeping(&mut fresh, seconds, Some(score), soft, keep_surfaces)?;
    let new_cues = &fresh.cues[..made.cues];
    let new_times = start_times(new_cues);

    let times = start_times(&project.cues);
    let Some(i0) = times.iter().position(|t| *t >= stretch.start - EPS) else {
        return Err("This song plays after the made show has ended.".into());
    };
    let i1 = (i0..times.len())
        .find(|&k| times[k] >= stretch.end - EPS)
        .unwrap_or(times.len());
    let t0 = times[i0];
    let t1 = times.get(i1).copied();
    let end = t1.unwrap_or(f64::INFINITY);

    let mut picked = pick(new_cues, &new_times, t0, end);
    // Your own cues inside the stretch stay at their time.
    for (cue, t) in project.cues[i0..i1].iter().zip(&times[i0..i1]) {
        if !is_made(&cue.id) {
            picked.push((*t, cue.clone(), true));
        }
    }
    picked.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.2.cmp(&a.2)));
    let scenes = picked
        .iter()
        .filter(|(_, c, mine)| !mine && is_scene(c))
        .count();
    let count = picked.iter().filter(|(_, _, mine)| !mine).count();
    chain(&mut picked, t1);

    // Layers: what the show had, and what the fresh one adds.
    let old_layers: BTreeSet<String> = made_layers(project);
    let new_layers: Vec<String> = made_layers(&fresh)
        .into_iter()
        .filter(|id| !old_layers.contains(id))
        .collect();
    let every: Vec<String> = old_layers.iter().chain(&new_layers).cloned().collect();

    let mut taken: BTreeSet<String> = project
        .cues
        .iter()
        .enumerate()
        .filter(|(k, c)| !(i0..i1).contains(k) || !is_made(&c.id))
        .map(|(_, c)| c.id.clone())
        .collect();
    let segment: Vec<Cue> = picked
        .into_iter()
        .map(|(_, mut cue, mine)| {
            if !mine {
                cue.id = unique(&cue.id, &mut taken);
                if is_scene(&cue) {
                    turn_off(&mut cue, &every);
                }
            }
            cue
        })
        .collect();

    let mut draft = project.clone();
    if let Some(next) = draft.cues[i1..times.len()].iter_mut().find(|c| is_scene(c)) {
        turn_off(next, &new_layers);
    }
    draft.cues.splice(i0..i1, segment);
    for s in fresh.surfaces.iter().filter(|s| new_layers.contains(&s.id)) {
        draft.surfaces.push(s.clone());
    }
    for s in fresh.sources.iter().filter(|s| is_made(&s.id)) {
        if draft.source(&s.id).is_none() {
            draft.sources.push(s.clone());
        }
    }
    *project = draft;
    Ok(Made {
        cues: count,
        scenes,
        layers: new_layers.len(),
        seconds: made.seconds,
    })
}

/// The fresh show's cues that go in `[t0, end)`, each with its time; when none goes at `t0`,
/// the scene that is up then is moved to `t0` so the follow-on leading in lands on a cue.
fn pick(new_cues: &[Cue], new_times: &[f64], t0: f64, end: f64) -> Vec<(f64, Cue, bool)> {
    let mut picked: Vec<(f64, Cue, bool)> = new_cues
        .iter()
        .zip(new_times)
        .filter(|(_, t)| **t >= t0 - EPS && **t < end - EPS)
        .map(|(c, t)| (*t, c.clone(), false))
        .collect();
    if picked.first().is_none_or(|(t, _, _)| *t > t0 + EPS) {
        let before = new_cues
            .iter()
            .zip(new_times)
            .rev()
            .find(|(c, t)| **t < t0 && is_scene(c))
            .or_else(|| new_cues.iter().zip(new_times).next());
        if let Some((c, _)) = before {
            picked.insert(0, (t0, c.clone(), false));
        }
    }
    picked
}

/// The ids of a project's made surfaces.
fn made_layers(project: &Project) -> BTreeSet<String> {
    project
        .surfaces
        .iter()
        .filter(|s| is_made(&s.id))
        .map(|s| s.id.clone())
        .collect()
}

/// Sets each cue's follow-on so the next goes at its time and the last hands on at `t1` (the
/// first cue after the stretch). A follow time already right to within [`EPS`] keeps its bits;
/// your own cue that waits for GO keeps waiting; a made cue's fade never outlasts its follow.
fn chain(picked: &mut [(f64, Cue, bool)], t1: Option<f64>) {
    let n = picked.len();
    for k in 0..n {
        let next = if k + 1 < n { Some(picked[k + 1].0) } else { t1 };
        let (at, cue, mine) = &mut picked[k];
        let Some(next) = next else {
            continue;
        };
        if *mine && cue.follow_seconds.is_none() {
            continue;
        }
        let wait = (next - *at).max(0.0);
        if cue.follow_seconds.is_none_or(|f| (f - wait).abs() > EPS) {
            cue.follow_seconds = Some(wait);
        }
        if !*mine && cue.fade_seconds > wait + EPS {
            cue.fade_seconds = wait;
        }
    }
}

/// Adds `opacity 0` for every layer in `layers` the cue does not set yet.
fn turn_off(cue: &mut Cue, layers: &[String]) {
    for id in layers {
        cue.values
            .entry(opacity(id))
            .or_insert(ParamValue::Number(0.0));
    }
}

/// `id`, or `id-2`, `id-3`... when it is taken; the one returned is taken from then on.
fn unique(id: &str, taken: &mut BTreeSet<String>) -> String {
    let mut out = id.to_string();
    let mut n = 2;
    while taken.contains(&out) {
        out = format!("{id}-{n}");
        n += 1;
    }
    taken.insert(out.clone());
    out
}
