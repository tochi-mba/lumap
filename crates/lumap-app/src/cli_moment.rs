//! `lumap render --cue` and `--at`: puts a loaded show where it stands at a cue or a second,
//! with the runner the app plays its cues with.

use anyhow::bail;
use lumap_core::cues::{Cue, CueRunner};
use lumap_core::project::Project;

/// The most cues that go by themselves on the way to a second: a list that loops without ever
/// taking time would go on for good.
const MOST_FOLLOWS: usize = 100_000;

/// Parses the seconds of `--at`.
pub fn parse_seconds(s: &str) -> Result<f64, String> {
    s.trim()
        .parse::<f64>()
        .ok()
        .filter(|t| t.is_finite() && *t >= 0.0)
        .ok_or_else(|| format!("expected seconds from the first GO, such as 12.5, got {s:?}"))
}

/// Puts `project` where it stands once the cue `asked` names (its number in the list, its id or
/// its name) has faded in, with every cue before it gone first.
pub fn to_cue(project: &mut Project, asked: &str) -> anyhow::Result<()> {
    let index = find(&project.cues, asked)?;
    let mut list = CueRunner::default();
    while list.current != Some(index) && list.go_next(project, 0.0).is_some() {
        // However long its fade is, it is over.
        fade(project, &mut list, f64::INFINITY);
    }
    Ok(())
}

/// Puts `project` where it stands `seconds` after the first GO, with nobody pressing GO again.
/// Comes back with a sentence when the show waits for GO before then. A show without cues
/// stays as it is.
pub fn to_second(project: &mut Project, seconds: f64) -> anyhow::Result<Option<String>> {
    let mut list = CueRunner::default();
    if list.go_next(project, 0.0).is_none() {
        return Ok(None);
    }
    let mut follows = 0;
    while let Some(index) = list.follow_due(&project.cues, seconds) {
        follows += 1;
        if follows > MOST_FOLLOWS {
            bail!(
                "the show changes cue too many times before second {seconds}: give an earlier one"
            );
        }
        // It went when it was due, not at the second asked for.
        let at = list.follow_at(&project.cues).unwrap_or(seconds);
        fade(project, &mut list, at);
        let cue = project.cues[index].clone();
        list.go(project, &cue, index, at);
    }
    fade(project, &mut list, seconds);
    // Nothing is due any more: either the cue has time left, or it waits for GO.
    let waits = list
        .follow_in(&project.cues, seconds)
        .is_none_or(|left| left <= 0.0);
    let up = list
        .current
        .filter(|i| waits && i + 1 < project.cues.len())
        .map(|i| format!("the show waits for GO at cue {}", told(i, &project.cues[i])));
    Ok(up)
}

/// Moves what the running fade moves to where it is at `now`. What this show does not have is
/// passed over, as when the app plays the cue.
fn fade(project: &mut Project, list: &mut CueRunner, now: f64) {
    for patch in list.tick(now) {
        let _ = project.apply_patch(&patch);
    }
}

/// The cue `asked` names: by its place in the list, then by its id, then by its name.
fn find(cues: &[Cue], asked: &str) -> anyhow::Result<usize> {
    let asked = asked.trim();
    let by_number = asked
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1))
        .filter(|i| *i < cues.len());
    let found = by_number
        .or_else(|| cues.iter().position(|c| c.id == asked))
        .or_else(|| cues.iter().position(|c| c.name.eq_ignore_ascii_case(asked)));
    match found {
        Some(index) => Ok(index),
        None if cues.is_empty() => bail!("there is no cue {asked:?}: the show has no cues"),
        None => {
            let there: Vec<String> = cues.iter().enumerate().map(|(i, c)| told(i, c)).collect();
            bail!(
                "there is no cue {asked:?}; the show has {}",
                there.join(", ")
            )
        }
    }
}

/// A cue as its list shows it: "2 (Dim)".
fn told(index: usize, cue: &Cue) -> String {
    let name = if cue.name.is_empty() {
        &cue.id
    } else {
        &cue.name
    };
    format!("{} ({name})", index + 1)
}
