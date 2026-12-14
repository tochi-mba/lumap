//! Fitting a starter recipe to the show it is added to: the recipes name things by what they
//! are for (`"hallway"`, `"status"`, `"mix"`, `"zone-1"`), and a show calls its surfaces, cues
//! and zones whatever it likes. Each target that does not exist is pointed at the closest one
//! that does, and what could not be fitted is said, so a recipe never silently aims at nothing.

use super::{Rule, RuleAction, RuleTrigger};
use crate::project::Project;

/// The names a show offers rule targets.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuleTargets {
    /// Surface ids.
    pub surfaces: Vec<String>,
    /// Cues as `(id, name)`.
    pub cues: Vec<(String, String)>,
    /// Camera zone ids.
    pub zones: Vec<String>,
    /// Ambient pieces as `(id, what it shows)`, e.g. `("atmo-status", "device-status")`.
    pub pieces: Vec<(String, String)>,
}

impl RuleTargets {
    /// The targets `project` has.
    #[must_use]
    pub fn of(project: &Project) -> Self {
        Self {
            surfaces: project.surfaces.iter().map(|s| s.id.clone()).collect(),
            cues: project
                .cues
                .iter()
                .map(|c| (c.id.clone(), c.name.clone()))
                .collect(),
            zones: project.camera.zones.iter().map(|z| z.id.clone()).collect(),
            pieces: project
                .ambient
                .pieces
                .iter()
                .map(|p| {
                    let kind = project
                        .source(&p.source)
                        .map_or("", |s| s.kind.label())
                        .to_string();
                    (p.id.clone(), kind)
                })
                .collect(),
        }
    }

    fn surface(&self, needle: &str) -> Option<String> {
        exact(&self.surfaces, needle).or_else(|| near(&self.surfaces, needle))
    }

    fn piece(&self, needle: &str) -> Option<String> {
        let ids: Vec<String> = self.pieces.iter().map(|(id, _)| id.clone()).collect();
        exact(&ids, needle).or_else(|| {
            self.pieces
                .iter()
                .find(|(id, kind)| like(id, needle) || like(kind, needle))
                .map(|(id, _)| id.clone())
        })
    }

    fn cue(&self, needle: &str) -> Option<String> {
        self.cues
            .iter()
            .find(|(id, name)| id.eq_ignore_ascii_case(needle) || name.eq_ignore_ascii_case(needle))
            .or_else(|| {
                self.cues
                    .iter()
                    .find(|(id, name)| like(id, needle) || like(name, needle))
            })
            .map(|(id, _)| id.clone())
    }
}

fn exact(list: &[String], needle: &str) -> Option<String> {
    list.iter()
        .find(|s| s.eq_ignore_ascii_case(needle))
        .cloned()
}

fn near(list: &[String], needle: &str) -> Option<String> {
    list.iter().find(|s| like(s, needle)).cloned()
}

/// Either name holds the other, ignoring case (`"hallway"` and `"hallway-left"`).
fn like(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_lowercase(), b.trim().to_ascii_lowercase());
    !a.is_empty() && !b.is_empty() && (a.contains(&b) || b.contains(&a))
}

impl Rule {
    /// Points every target this rule names at something `targets` has, returning a sentence
    /// for each target it moved or could not find.
    pub fn fit_to(&mut self, targets: &RuleTargets) -> Vec<String> {
        let mut notes = Vec::new();
        match &mut self.trigger {
            RuleTrigger::CueGo { cue } if !cue.trim().is_empty() => {
                fit_cue(cue, targets, &mut notes, "any cue");
            }
            RuleTrigger::CameraZone { zone }
                if !zone.trim().is_empty()
                    && zone.trim() != "*"
                    && exact(&targets.zones, zone).is_none() =>
            {
                let found = near(&targets.zones, zone).or_else(|| targets.zones.first().cloned());
                if let Some(first) = found {
                    notes.push(format!("Zone \"{zone}\" -> \"{first}\""));
                    *zone = first;
                } else {
                    notes.push(format!(
                        "No camera zone yet: draw one in Rig for \"{zone}\""
                    ));
                }
            }
            _ => {}
        }
        for action in &mut self.actions {
            fit_action(action, targets, &mut notes);
        }
        notes
    }
}

fn fit_cue(cue: &mut String, targets: &RuleTargets, notes: &mut Vec<String>, empty: &str) {
    if let Some(id) = targets.cue(cue) {
        if id != *cue {
            notes.push(format!("Cue \"{cue}\" -> \"{id}\""));
            *cue = id;
        }
    } else {
        notes.push(format!("No cue called \"{cue}\": it uses {empty}"));
        cue.clear();
    }
}

fn fit_action(action: &mut RuleAction, targets: &RuleTargets, notes: &mut Vec<String>) {
    match action {
        RuleAction::CueGo { cue } if !cue.trim().is_empty() => {
            fit_cue(cue, targets, notes, "the next cue");
        }
        RuleAction::FlashSurface { surface, .. } => {
            if exact(&targets.surfaces, surface).is_some() {
                return;
            }
            match targets
                .surface(surface)
                .or_else(|| targets.surfaces.first().cloned())
            {
                Some(id) => {
                    notes.push(format!("Flash \"{surface}\" -> surface \"{id}\""));
                    *surface = id;
                }
                None => notes.push(format!("No surface to flash for \"{surface}\": map one")),
            }
        }
        RuleAction::ShowSurface { surface, .. } => {
            let ids: Vec<String> = targets.pieces.iter().map(|(id, _)| id.clone()).collect();
            if exact(&targets.surfaces, surface).is_some() || exact(&ids, surface).is_some() {
                return;
            }
            let found = targets
                .piece(surface)
                .or_else(|| targets.surface(surface))
                .or_else(|| ids.first().cloned())
                .or_else(|| targets.surfaces.first().cloned());
            match found {
                Some(id) => {
                    notes.push(format!("Show \"{surface}\" -> \"{id}\""));
                    *surface = id;
                }
                None => notes.push(format!("Nothing to show for \"{surface}\": map a surface")),
            }
        }
        RuleAction::AmbientPieceVisible { piece, .. } => {
            let ids: Vec<String> = targets.pieces.iter().map(|(id, _)| id.clone()).collect();
            if exact(&ids, piece).is_some() {
                return;
            }
            match targets.piece(piece).or_else(|| ids.first().cloned()) {
                Some(id) => {
                    notes.push(format!("Piece \"{piece}\" -> \"{id}\""));
                    *piece = id;
                }
                None => notes.push(format!("No ambient piece called \"{piece}\" yet")),
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn targets() -> RuleTargets {
        RuleTargets {
            surfaces: vec!["wall".into(), "hallway-left".into()],
            cues: vec![
                ("c1".into(), "Opening".into()),
                ("c2".into(), "Big Mix".into()),
            ],
            zones: vec!["door".into()],
            pieces: vec![
                ("atmo-clock".into(), "clock".into()),
                ("atmo-status".into(), "device-status".into()),
            ],
        }
    }

    #[test]
    fn starter_targets_move_to_the_closest_thing_the_show_has() {
        let t = targets();
        let mut hall = Rule::preset("messages_hallway").unwrap();
        let notes = hall.fit_to(&t);
        assert_eq!(
            hall.actions[0],
            RuleAction::FlashSurface {
                surface: "hallway-left".into(),
                rgb: super::super::DEFAULT_FLASH_RGB,
                duration_ms: super::super::DEFAULT_FLASH_MS,
            }
        );
        assert_eq!(
            notes,
            vec!["Flash \"hallway\" -> surface \"hallway-left\"".to_string()]
        );

        let mut status = Rule::preset("battery_low_status").unwrap();
        status.fit_to(&t);
        assert_eq!(
            status.actions[0],
            RuleAction::ShowSurface {
                surface: "atmo-status".into(),
                visible: true,
            }
        );

        let mut mix = Rule::preset("friday_night_mix").unwrap();
        mix.fit_to(&t);
        assert_eq!(mix.actions[0], RuleAction::CueGo { cue: "c2".into() });

        let mut zone = Rule::preset("zone_cue").unwrap();
        let notes = zone.fit_to(&t);
        assert_eq!(
            zone.trigger,
            RuleTrigger::CameraZone {
                zone: "door".into()
            }
        );
        assert_eq!(notes[0], "Zone \"zone-1\" -> \"door\"");
    }

    #[test]
    fn a_show_with_nothing_to_aim_at_says_so() {
        let empty = RuleTargets::default();
        let mut hall = Rule::preset("messages_hallway").unwrap();
        assert_eq!(
            hall.fit_to(&empty),
            vec!["No surface to flash for \"hallway\": map one".to_string()]
        );
        let mut mix = Rule::preset("friday_night_mix").unwrap();
        let notes = mix.fit_to(&empty);
        assert_eq!(mix.actions[0], RuleAction::CueGo { cue: String::new() });
        assert!(notes[0].contains("the next cue"), "{notes:?}");
        let mut zone = Rule::preset("zone_cue").unwrap();
        assert!(zone.fit_to(&empty)[0].starts_with("No camera zone yet"));
        let mut status = Rule::preset("battery_low_status").unwrap();
        assert!(status.fit_to(&empty)[0].starts_with("Nothing to show"));
        let mut piece = Rule::preset("battery_low_status").unwrap();
        piece.actions = vec![RuleAction::AmbientPieceVisible {
            piece: "clock".into(),
            visible: true,
        }];
        assert_eq!(
            piece.fit_to(&empty),
            vec!["No ambient piece called \"clock\" yet".to_string()]
        );
        piece.fit_to(&targets());
        assert_eq!(
            piece.actions[0],
            RuleAction::AmbientPieceVisible {
                piece: "atmo-clock".into(),
                visible: true,
            }
        );
    }

    #[test]
    fn targets_that_exist_stay_put_and_cue_triggers_fall_back_to_any_cue() {
        let t = targets();
        let mut r = Rule::preset("messages_hallway").unwrap();
        r.actions = vec![
            RuleAction::FlashSurface {
                surface: "wall".into(),
                rgb: [1, 2, 3],
                duration_ms: 500,
            },
            RuleAction::ShowSurface {
                surface: "atmo-clock".into(),
                visible: false,
            },
            RuleAction::CueGo {
                cue: "opening".into(),
            },
        ];
        r.trigger = RuleTrigger::CueGo {
            cue: "finale".into(),
        };
        let notes = r.fit_to(&t);
        assert_eq!(r.trigger, RuleTrigger::CueGo { cue: String::new() });
        assert_eq!(r.actions[2], RuleAction::CueGo { cue: "c1".into() });
        assert_eq!(
            notes,
            vec![
                "No cue called \"finale\": it uses any cue".to_string(),
                "Cue \"opening\" -> \"c1\"".to_string(),
            ]
        );
    }

    #[test]
    fn targets_of_a_project_list_its_names() {
        let p = crate::project::demo_project();
        let t = RuleTargets::of(&p);
        assert_eq!(t.surfaces.len(), p.surfaces.len());
        assert_eq!(t.cues.len(), p.cues.len());
    }
}
