//! A look that every surface has for itself. Most looks are one picture that several surfaces
//! show; *Sing to the door* draws the figures of the surface it is on, a door's on a door and a
//! table's on a table, so each surface gets a source of its own.

use super::{pattern, Look};
use crate::project::{GeneratorKind, Project, Source};

/// Whether each surface that shows the look gets a source of its own.
pub(super) fn is_own(look: &Look) -> bool {
    look.kind == GeneratorKind::SingToTheDoor
}

/// Sees that `project` holds a source of the look for `surface` alone and returns its id: the
/// one it shows already, the look's own id while no other surface shows that, and otherwise
/// that id with a number, set as the first one is.
pub(super) fn put_source(look: &Look, project: &mut Project, surface: &str) -> String {
    let shown = project
        .surface(surface)
        .and_then(|s| project.source(&s.source))
        .filter(|s| pattern(&s.kind) == Some(look.kind));
    if let Some(shown) = shown {
        return shown.id.clone();
    }
    let first = look.source_id();
    let taken = |id: &str| {
        project
            .surfaces
            .iter()
            .any(|s| s.id != surface && s.source == id)
    };
    if !taken(&first) {
        return look.put_source(project);
    }
    let kind = look.in_place_of(project.source(&first).map(|s| &s.kind));
    let free = (2_u32..)
        .map(|n| format!("{first}-{n}"))
        .find(|id| !taken(id))
        .unwrap_or(first);
    match project.sources.iter_mut().find(|s| s.id == free) {
        Some(existing) => existing.kind = look.in_place_of(Some(&existing.kind)),
        None => project.sources.push(Source {
            id: free.clone(),
            kind,
        }),
    }
    free
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::looks::find;
    use crate::project::{demo_project, SourceKind};

    #[test]
    fn each_surface_sings_for_itself_and_putting_it_twice_changes_nothing() {
        let look = find("Sing to the door").unwrap();
        let mut p = demo_project();
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(
            p.surface("wall-left").unwrap().source,
            "look-sing-to-the-door"
        );
        if let SourceKind::Generator { speed, .. } =
            &mut p.source_mut("look-sing-to-the-door").unwrap().kind
        {
            *speed = 0.5;
        }
        assert!(look.apply(&mut p, "wall-right"));
        let second = p.surface("wall-right").unwrap().source.clone();
        assert_eq!(second, "look-sing-to-the-door-2");
        let kind = |id: &str| p.source(id).unwrap().kind.clone();
        assert_eq!(kind(&second), kind("look-sing-to-the-door"), "set alike");
        let once = p.clone();
        assert!(look.apply(&mut p, "wall-left"));
        assert!(look.apply(&mut p, "wall-right"));
        assert_eq!(p, once);
        // Another look is one picture on both, as it was.
        let fire = find("Campfire").unwrap();
        assert!(fire.apply(&mut p, "wall-left") && fire.apply(&mut p, "wall-right"));
        let shown = |id: &str| p.surface(id).unwrap().source.clone();
        assert_eq!(shown("wall-left"), shown("wall-right"));
    }

    #[test]
    fn a_show_says_yes_to_the_microphone_only_when_it_is_written_in_it() {
        let mut p = demo_project();
        assert!(!p.room_ear, "off as it comes");
        assert!(!toml::to_string(&p).unwrap().contains("room_ear"));
        p.room_ear = true;
        let text = toml::to_string(&p).unwrap();
        let back: crate::Project = toml::from_str(&text).unwrap();
        assert!(back.room_ear);
    }
}
