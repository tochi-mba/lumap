//! Whether what the projectors show fits the scanned wall: the wall's line of the pre-flight
//! check and the Map inspector's advice. Only ever advice.

use super::{Check, Editor, Fix};
use std::sync::Arc;

/// How big each scanned projector's picture is drawn to be checked against its scan.
const WALL_CHECK_SIZE: (u32, u32) = (320, 180);
/// How long the wall's line of the check stands before it is drawn and checked again.
const WALL_CHECK_EVERY: std::time::Duration = std::time::Duration::from_secs(2);

/// The wall's line of the check as last worked out: when, for which projectors.
type WallCheck = (std::time::Instant, Vec<String>, Option<Check>);
static WALL_CHECK: std::sync::Mutex<Option<WallCheck>> = std::sync::Mutex::new(None);

/// What the Map inspector says of the wall (see [`Editor::wall_advice()`]).
#[derive(Debug, Default)]
pub struct WallAdvice {
    /// The projector it is of.
    of: String,
    asked: Option<std::time::Instant>,
    /// The last answer; a thread working on the next holds it too.
    said: Arc<std::sync::Mutex<Vec<&'static str>>>,
}

/// What a wall-lint finding means, in words for the person at the screen.
fn wall_words(code: &str) -> &'static str {
    match code {
        "feathered_border" => "light spills into a blend's soft edge",
        "occlusion_gap" => "light falls where the camera saw no wall, or across a step",
        "bright_cap" => "bright light on pale paint will glare",
        "unaligned_edge" => "hard edges miss the room's real edges",
        "too_thin_for_focus" => "thin lines fall where the projector is out of focus",
        _ => "something does not fit the scanned wall",
    }
}

impl Editor {
    /// The projectors the wall's line of the check looks at: on in show mode, with a scan
    /// loaded.
    fn wall_checked(&self) -> Vec<String> {
        self.project
            .outputs
            .iter()
            .filter(|o| o.enabled && o.scan.is_some() && self.scans.get(&o.id).is_some())
            .map(|o| o.id.clone())
            .collect()
    }

    /// The wall's line of the check, when a projector has a scan: what each scanned projector
    /// shows now, checked against what its scan knows of the wall (light spilling into a
    /// blend's soft edge, falling into a gap or across a step, glaring on pale paint, hard
    /// edges that miss the room's real ones, thin lines out of focus). Advice only. Worked out
    /// again at most every couple of seconds, as the sheet asks for it every frame.
    pub fn preflight_wall(&mut self) -> Option<Check> {
        let ids = self.wall_checked();
        if ids.is_empty() {
            return None;
        }
        let now = std::time::Instant::now();
        let mut kept = WALL_CHECK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((at, for_ids, check)) = kept.as_ref() {
            if *for_ids == ids && now.saturating_duration_since(*at) < WALL_CHECK_EVERY {
                return check.clone();
            }
        }
        let check = self.preflight_wall_now();
        *kept = Some((now, ids, check.clone()));
        check
    }

    /// What `id` shows now, ready to be checked against its scan: the work itself, for whoever
    /// calls it here or on a thread. `None` without a scan or a picture.
    fn wall_look(
        &mut self,
        id: &str,
    ) -> Option<impl FnOnce() -> Vec<&'static str> + Send + 'static> {
        let scan = self.scans.get(id)?;
        let blend = self.project.output(id)?.blend;
        let scene = crate::helpers::scene_for(self, id)?;
        Some(move || {
            let (w, h) = WALL_CHECK_SIZE;
            let image = lumap_render::software::render_at(&scene, w, h);
            let frame = lumap_vision::Rgba {
                width: image.width(),
                height: image.height(),
                data: image.into_raw(),
            };
            let input = lumap_vision::wall_lint::WallLintInput {
                frame: &frame,
                blend,
                map: Some(&scan.map),
                steps: Some(&scan.steps),
                edges: Some(&scan.edges),
                white: Some(&scan.white),
                sharp: (scan.sharp.width > 0).then_some(&scan.sharp),
            };
            let mut said: Vec<&'static str> = Vec::new();
            for f in lumap_vision::wall_lint::check_wall_frame(&input) {
                let words = wall_words(&f.code);
                if !said.contains(&words) {
                    said.push(words);
                }
            }
            said
        })
    }

    /// What does not fit the scanned wall in what projector `id` shows, in words, for the Map
    /// inspector: the last answer, worked out again on a thread every couple of seconds while
    /// it is asked for. Empty until the first one, and without a scan.
    pub fn wall_advice(&mut self, id: &str) -> Vec<&'static str> {
        if self.wall_advice.of != id {
            self.wall_advice = WallAdvice {
                of: id.to_string(),
                ..WallAdvice::default()
            };
        }
        let now = std::time::Instant::now();
        let due = self
            .wall_advice
            .asked
            .is_none_or(|at| now.saturating_duration_since(at) >= WALL_CHECK_EVERY);
        let kept = Arc::clone(&self.wall_advice.said);
        // Two are only held when a thread still works on the last one.
        if due && Arc::strong_count(&kept) == 2 {
            self.wall_advice.asked = Some(now);
            match self.wall_look(id) {
                Some(look) => {
                    let theirs = Arc::clone(&kept);
                    let started = std::thread::Builder::new()
                        .name("lumap-wall-advice".into())
                        .spawn(move || {
                            let said = look();
                            *theirs
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner) = said;
                        });
                    if let Err(e) = started {
                        log::warn!("the wall cannot be checked: {e}");
                    }
                }
                None => kept
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .clear(),
            }
        }
        let said = kept
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        said.clone()
    }

    /// [`Editor::preflight_wall`], worked out now.
    pub fn preflight_wall_now(&mut self) -> Option<Check> {
        let ids = self.wall_checked();
        if ids.is_empty() {
            return None;
        }
        let mut said: Vec<String> = Vec::new();
        for id in &ids {
            if let Some(look) = self.wall_look(id) {
                said.extend(look().into_iter().map(|words| format!("{id}: {words}")));
            }
        }
        Some(match said.as_slice() {
            [] => Check::ok("What the projectors show fits the scanned wall"),
            [one] => Check::fix(format!("On the wall, {one}"), Fix::Map),
            [first, rest @ ..] => Check::fix(
                format!("On the wall, {first} (and {} more)", rest.len()),
                Fix::Map,
            ),
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, SourceKind};

    #[test]
    fn the_wall_check_reads_what_the_projectors_show_against_their_scans() {
        use lumap_core::project::{Source, Surface};
        use lumap_core::warp::{Quad, WarpKind};
        let mut e = Editor::new(demo_project(), None);
        // No scan: no line.
        assert_eq!(e.preflight_wall_now(), None);
        assert_eq!(e.preflight_wall(), None);
        // The left projector lit white all over, scanned, with a soft left edge for a blend.
        assert!(e.edit(|p| {
            let Some(mut surface) = p.surfaces.first().cloned() else {
                return;
            };
            surface.output = "left".into();
            surface.warp = WarpKind::Quad(Quad::full_frame());
            surface.visible = true;
            surface.opacity = 1.0;
            surface.level = 1.0;
            surface.source_quad = None;
            surface.crop = lumap_core::project::Crop::default();
            surface.masks.clear();
            p.surfaces.clear();
            p.sources.push(Source {
                id: "white".into(),
                kind: SourceKind::Solid { color: [1.0; 4] },
            });
            p.surfaces.push(Surface {
                id: "all".into(),
                source: "white".into(),
                ..surface
            });
            for o in &mut p.outputs {
                o.scan = (o.id == "left").then(|| "left.scan".into());
                o.blend.left.width = 0.2;
            }
        }));
        e.scans.put(crate::scan::leaning_scan("left"));
        let check = e.preflight_wall_now().unwrap();
        assert!(!check.ok, "{check:?}");
        assert_eq!(check.fix, Some(Fix::Map));
        assert!(
            check
                .text
                .contains("left: light spills into a blend's soft edge"),
            "{check:?}"
        );
        // The sheet's copy says the same, and keeps it while nothing changes.
        assert_eq!(e.preflight_wall(), Some(check.clone()));
        assert_eq!(e.preflight_wall(), Some(check));
        // The inspector's lines say it too, from a thread, for that projector only.
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while e.wall_advice("left").is_empty() {
            assert!(std::time::Instant::now() < until, "never said");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(e
            .wall_advice("left")
            .contains(&"light spills into a blend's soft edge"));
        assert!(e.wall_advice("right").is_empty(), "it has no scan");
        for code in [
            "occlusion_gap",
            "bright_cap",
            "unaligned_edge",
            "too_thin_for_focus",
            "?",
        ] {
            assert!(!wall_words(code).is_empty());
        }
    }
}
