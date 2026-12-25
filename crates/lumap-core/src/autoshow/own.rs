//! Your own things whose id starts with the made [`PREFIX`].
//!
//! A made thing is told by its id alone, so no id of yours may start with it: new ids
//! ([`Project::fresh_id`]) and renames never give it out. A show saved before that rule can
//! still hold one (a film dropped in as `show-intro.mp4` became `show-intro`), and Clear would
//! take it away with the made show. On opening, each such thing that is not what Make the show
//! makes is renamed out of the prefix to [`OWN_PREFIX`] and the id, with every reference to it.

use super::PREFIX;
use crate::project::{IdKind, Project, SourceKind};

/// What an id of yours that started with [`PREFIX`] starts with instead.
pub const OWN_PREFIX: &str = "my-";

/// `id` moved out of the made [`PREFIX`]: `my-` before it. Other ids are returned unchanged.
#[must_use]
pub fn own_id(id: &str) -> String {
    if super::is_made(id) {
        format!("{OWN_PREFIX}{id}")
    } else {
        id.to_string()
    }
}

/// Content Make the show adds: a pattern, a flat colour or a room effect under the prefix.
/// Films, pictures, cameras and every other kind come from a person.
fn made_source(project: &Project, id: &str) -> bool {
    super::is_made(id)
        && project.source(id).is_some_and(|s| {
            matches!(
                s.kind,
                SourceKind::Generator { .. } | SourceKind::Solid { .. } | SourceKind::Room { .. }
            )
        })
}

/// A made cue's id: the prefix, three or more digits and a dash (`show-007-hit`,
/// `show-1000-hit` in a show of more than 999 cues).
fn made_cue(id: &str) -> bool {
    id.strip_prefix(PREFIX).is_some_and(|rest| {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits >= 3 && rest.as_bytes().get(digits) == Some(&b'-')
    })
}

/// Renames every own thing under the made prefix out of it and says, a sentence each, what
/// was renamed. A made layer shows made content; a made cue is numbered; anything else under
/// the prefix is yours.
pub(crate) fn free_own_ids(project: &mut Project) -> Vec<String> {
    let surfaces: Vec<String> = project
        .surfaces
        .iter()
        .filter(|s| super::is_made(&s.id) && !made_source(project, &s.source))
        .map(|s| s.id.clone())
        .collect();
    let sources: Vec<String> = project
        .sources
        .iter()
        .filter(|s| super::is_made(&s.id) && !made_source(project, &s.id))
        .map(|s| s.id.clone())
        .collect();
    let cues: Vec<String> = project
        .cues
        .iter()
        .filter(|c| super::is_made(&c.id) && !made_cue(&c.id))
        .map(|c| c.id.clone())
        .collect();
    let mut said = Vec::new();
    let all = [
        (IdKind::Surface, "surface", surfaces),
        (IdKind::Source, "content", sources),
        (IdKind::Cue, "cue", cues),
    ];
    for (kind, noun, ids) in all {
        for old in ids {
            let new = free_name(project, kind, &old);
            if project.rewrite_id(kind, &old, &new).is_ok() {
                said.push(format!(
                    "Your {noun} {old} is now called {new}, so making the show leaves it alone."
                ));
            }
        }
    }
    said
}

/// `my-<old>`, or `my-<old>-2`, `-3`... when that is taken among things of `kind`.
fn free_name(project: &Project, kind: IdKind, old: &str) -> String {
    let base = own_id(old);
    let taken = |id: &str| match kind {
        IdKind::Cue => project.cues.iter().any(|c| c.id == id),
        _ => project.id_in_use(id),
    };
    let mut name = base.clone();
    let mut n = 2;
    while taken(&name) {
        name = format!("{base}-{n}");
        n += 1;
    }
    name
}
