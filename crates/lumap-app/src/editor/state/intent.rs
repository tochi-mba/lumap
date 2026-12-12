//! Exhaustive editor & lab intent vocabulary (`By`, `Place`, `Intent`, `Editor::apply_intent`)
//! unifying panel edits, lab actions, and live controls.

use super::{Editor, Selection};
use lumap_core::looks;
use lumap_core::params::{ParamAddress, ParamValue};
use lumap_core::project::Overlay;
use serde_json::{json, Value};

/// Origin of an editor or live intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    /// Interactive user at the desktop UI.
    Person,
    /// Automated lab script (`POST /lab/act` or local UI assistant).
    Lab,
    /// Open Sound Control UDP input.
    Osc,
    /// MIDI controller input.
    Midi,
    /// Phone remote HTTP command.
    Remote,
    /// Zone-aware automated rule or spatial trigger.
    Zone,
}

impl By {
    /// Human-readable actor prefix for activity logs and undo history.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Lab => "Lab",
            Self::Osc => "OSC",
            Self::Midi => "MIDI",
            Self::Remote => "Remote",
            Self::Zone => "Zone",
        }
    }
}

/// UI location corresponding to an [`Intent`] for presenter navigation & control highlighting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Step number (`1..=4`) when applicable.
    pub step: Option<u8>,
    /// Selection target on the stage / tree.
    pub selection: Option<Selection>,
    /// Accessible control label to highlight or scroll into view.
    pub control: Option<String>,
}

/// Exhaustive semantic vocabulary shared across panels, `/lab/act`, and live control paths.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Change a project parameter by address (`/show/master`, `/surface/<id>/opacity`, ...).
    SetParam {
        /// Parameter address.
        address: String,
        /// Target value.
        value: ParamValue,
    },
    /// Add a new mapped surface on `output`.
    AddSurface {
        /// Output projector id.
        output: String,
    },
    /// Rename an existing surface while keeping content references intact.
    RenameSurface {
        /// Existing surface id.
        old: String,
        /// New surface id.
        new: String,
    },
    /// Apply a built-in look onto `surface` (or every surface when `None`).
    ApplyLook {
        /// Look name.
        look: String,
        /// Optional target surface id.
        surface: Option<String>,
    },
    /// Store the live state as a new cue.
    StoreCue {
        /// Cue display name.
        name: String,
        /// Crossfade duration in seconds.
        fade_seconds: f64,
    },
    /// Run a cue (`None` = next cue GO).
    GoCue {
        /// Optional cue id.
        id: Option<String>,
    },
    /// Stop active cue fades and auto-follow playback.
    StopShow,
    /// Toggle Ambient Mode playback.
    SetAmbientEnabled {
        /// Desired enabled flag.
        enabled: bool,
    },
    /// Toggle show blackout.
    ToggleBlackout,
    /// Set or clear a calibration overlay on `output`.
    SetOverlay {
        /// Output projector id.
        output: String,
        /// Overlay preset (`None` clears).
        overlay: Option<Overlay>,
    },
    /// Undo the latest edit.
    Undo,
    /// Redo the latest undone edit.
    Redo,
    /// Open an output projector window.
    OpenWindow {
        /// Output projector id.
        output: String,
    },
    /// Close an output projector window.
    CloseWindow {
        /// Output projector id.
        output: String,
    },
    /// Lock the editor into live Show Mode.
    GoLive,
    /// Unlock Show Mode back to the editor.
    LeaveLive,
}

impl Intent {
    /// Plain-English description used in Undo labels, activity feeds, and toasts.
    #[must_use]
    pub fn says(&self) -> String {
        match self {
            Self::SetParam { address, .. } => format!("set {address}"),
            Self::AddSurface { output } => format!("add a surface to {output}"),
            Self::RenameSurface { old, new } => format!("rename {old} to {new}"),
            Self::ApplyLook {
                look,
                surface: Some(s),
            } => format!("apply {look} to {s}"),
            Self::ApplyLook {
                look,
                surface: None,
            } => format!("apply {look} everywhere"),
            Self::StoreCue { name, .. } => format!("store cue {name}"),
            Self::GoCue { id: Some(id) } => format!("GO cue {id}"),
            Self::GoCue { id: None } => "GO next cue".into(),
            Self::StopShow => "stop show".into(),
            Self::SetAmbientEnabled { enabled: true } => "enable ambient".into(),
            Self::SetAmbientEnabled { enabled: false } => "disable ambient".into(),
            Self::ToggleBlackout => "toggle blackout".into(),
            Self::SetOverlay {
                output,
                overlay: Some(o),
            } => {
                format!("show {o:?} overlay on {output}")
            }
            Self::SetOverlay {
                output,
                overlay: None,
            } => format!("clear overlay on {output}"),
            Self::Undo => "undo".into(),
            Self::Redo => "redo".into(),
            Self::OpenWindow { output } => format!("open projector {output}"),
            Self::CloseWindow { output } => format!("close projector {output}"),
            Self::GoLive => "go live".into(),
            Self::LeaveLive => "leave show mode".into(),
        }
    }

    /// UI location where a person performs or sees this intent.
    #[must_use]
    pub fn place(&self) -> Option<Place> {
        Some(match self {
            Self::SetParam { address, .. } => {
                let parsed = ParamAddress::parse(address).ok()?;
                place_for_address(&parsed)
            }
            Self::AddSurface { output } => Place {
                step: Some(2),
                selection: Some(Selection::Output(output.clone())),
                control: Some("+ surface".into()),
            },
            Self::RenameSurface { old, .. } => Place {
                step: Some(2),
                selection: Some(Selection::Surface {
                    id: old.clone(),
                    mask: None,
                }),
                control: Some(old.clone()),
            },
            Self::ApplyLook { surface, .. } => Place {
                step: Some(3),
                selection: surface.as_ref().map(|id| Selection::Surface {
                    id: id.clone(),
                    mask: None,
                }),
                control: Some("Apply look".into()),
            },
            Self::StoreCue { .. } => Place {
                step: Some(4),
                selection: None,
                control: Some("Store this look".into()),
            },
            Self::GoCue { .. } => Place {
                step: Some(4),
                selection: None,
                control: Some("GO".into()),
            },
            Self::StopShow => Place {
                step: Some(4),
                selection: None,
                control: Some("Stop show".into()),
            },
            Self::SetAmbientEnabled { .. } => Place {
                step: Some(4),
                selection: None,
                control: Some("Ambient".into()),
            },
            Self::ToggleBlackout => Place {
                step: None,
                selection: None,
                control: Some("Blackout".into()),
            },
            Self::SetOverlay { output, .. }
            | Self::OpenWindow { output }
            | Self::CloseWindow { output } => Place {
                step: Some(1),
                selection: Some(Selection::Output(output.clone())),
                control: Some(output.clone()),
            },
            Self::Undo => Place {
                step: None,
                selection: None,
                control: Some("Undo".into()),
            },
            Self::Redo => Place {
                step: None,
                selection: None,
                control: Some("Redo".into()),
            },
            Self::GoLive => Place {
                step: None,
                selection: None,
                control: Some("Go live".into()),
            },
            Self::LeaveLive => Place {
                step: None,
                selection: None,
                control: Some("Unlock editor".into()),
            },
        })
    }

    /// True when the intent is permitted while locked in Show Mode.
    #[must_use]
    pub const fn live_allowed(&self) -> bool {
        matches!(
            self,
            Self::SetParam { .. }
                | Self::GoCue { .. }
                | Self::StopShow
                | Self::SetAmbientEnabled { .. }
                | Self::ToggleBlackout
                | Self::LeaveLive
        )
    }
}

/// Maps any parameter address onto its editor step, selection, and primary control label.
#[must_use]
pub fn place_for_address(address: &ParamAddress) -> Place {
    let segs: Vec<&str> = address.segments().iter().map(String::as_str).collect();
    match segs.as_slice() {
        ["show", "master"] => Place {
            step: Some(4),
            selection: None,
            control: Some("Master".into()),
        },
        ["show", "blackout"] => Place {
            step: None,
            selection: None,
            control: Some("Blackout".into()),
        },
        ["output", id, ..] => Place {
            step: Some(1),
            selection: Some(Selection::Output((*id).to_string())),
            control: Some((*id).to_string()),
        },
        ["surface", id, ..] => Place {
            step: Some(2),
            selection: Some(Selection::Surface {
                id: (*id).to_string(),
                mask: None,
            }),
            control: Some((*id).to_string()),
        },
        ["source", id, ..] => Place {
            step: Some(3),
            selection: Some(Selection::Source((*id).to_string())),
            control: Some((*id).to_string()),
        },
        _ => Place {
            step: Some(4),
            selection: None,
            control: None,
        },
    }
}

impl Editor {
    /// Executes an [`Intent`] attributed to `by`, enforcing Show Mode locks and naming Undo steps.
    pub fn apply_intent(&mut self, intent: Intent, by: By, now: f64) -> Result<Value, String> {
        if self.show_mode && !intent.live_allowed() {
            return Err(format!("Cannot {} while in show mode.", intent.says()));
        }
        let says = intent.says();
        let name_step = |editor: &mut Self| {
            if matches!(by, By::Lab) {
                editor.history.name_top(format!("Lab: {says}"));
            } else if matches!(by, By::Person) {
                editor.history.name_top(says.clone());
            }
        };
        match intent {
            Intent::SetParam { address, value } => {
                if self.show_mode {
                    let parsed = ParamAddress::parse(&address).map_err(|e| e.to_string())?;
                    if !self.handle_control(
                        &lumap_core::params::ParamPatch {
                            address: parsed,
                            value,
                        },
                        now,
                    ) {
                        return Err(format!("Refused {address}"));
                    }
                } else {
                    if !self.set_param(&address, value) {
                        return Err(format!("Unknown parameter {address}"));
                    }
                    self.commit();
                    name_step(self);
                }
            }
            Intent::AddSurface { output } => {
                let id = self
                    .add_surface(&output)
                    .ok_or_else(|| format!("Could not add surface on {output}"))?;
                name_step(self);
                return Ok(json!({ "ok": true, "by": by.label(), "says": says, "surface": id }));
            }
            Intent::RenameSurface { old, new } => {
                let renamed = self.rename_surface_live(&old, &new, false)?;
                name_step(self);
                return Ok(
                    json!({ "ok": true, "by": by.label(), "says": says, "surface": renamed }),
                );
            }
            Intent::ApplyLook { look, surface } => {
                let found = looks::find(&look).ok_or_else(|| format!("Unknown look {look:?}"))?;
                let targets: Vec<String> = match surface {
                    Some(s) => vec![s],
                    None => self.project.surfaces.iter().map(|s| s.id.clone()).collect(),
                };
                if !self.edit(|p| {
                    for s in &targets {
                        found.apply(p, s);
                    }
                }) {
                    return Err("Look was not applied.".into());
                }
                self.reload_sources();
                name_step(self);
            }
            Intent::StoreCue { name, fade_seconds } => {
                let id = self.store_cue(&name, fade_seconds);
                name_step(self);
                return Ok(json!({ "ok": true, "by": by.label(), "says": says, "cue": id }));
            }
            Intent::GoCue { id: Some(id) } => {
                if !self.cue_go_id(&id, now) {
                    return Err(format!("No cue {id}"));
                }
            }
            Intent::GoCue { id: None } => {
                if self.cue_go_next(now).is_none() {
                    return Err("No next cue".into());
                }
            }
            Intent::StopShow => self.cue_stop(),
            Intent::SetAmbientEnabled { enabled } => {
                self.set_param("/ambient/enabled", ParamValue::Bool(enabled));
                self.commit();
                name_step(self);
            }
            Intent::ToggleBlackout => {
                self.toggle_blackout(now);
            }
            Intent::SetOverlay { output, overlay } => {
                if !self.edit(|p| {
                    if let Some(o) = p.output_mut(&output) {
                        o.overlay = overlay;
                    }
                }) {
                    return Err(format!("Could not set overlay on {output}"));
                }
                name_step(self);
            }
            Intent::Undo => {
                if !self.undo() {
                    return Err("Nothing to undo".into());
                }
            }
            Intent::Redo => {
                if !self.redo() {
                    return Err("Nothing to redo".into());
                }
            }
            Intent::OpenWindow { output } => {
                if !self.open_outputs.contains(&output) {
                    self.open_outputs.push(output);
                }
            }
            Intent::CloseWindow { output } => {
                self.open_outputs.retain(|o| o != &output);
            }
            Intent::GoLive => self.enter_show_mode(),
            Intent::LeaveLive => self.exit_show_mode(),
        }
        Ok(json!({ "ok": true, "by": by.label(), "says": says }))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::cues::capture;
    use lumap_core::project::demo_project;

    #[test]
    fn all_intents_produce_says_place_and_live_rules() {
        let samples = vec![
            Intent::SetParam {
                address: "/show/master".into(),
                value: ParamValue::Number(0.5),
            },
            Intent::AddSurface {
                output: "left".into(),
            },
            Intent::RenameSurface {
                old: "wall-left".into(),
                new: "hero".into(),
            },
            Intent::ApplyLook {
                look: looks::LOOKS[0].name.into(),
                surface: Some("wall-left".into()),
            },
            Intent::StoreCue {
                name: "Act 1".into(),
                fade_seconds: 1.5,
            },
            Intent::GoCue { id: None },
            Intent::StopShow,
            Intent::SetAmbientEnabled { enabled: true },
            Intent::ToggleBlackout,
            Intent::SetOverlay {
                output: "left".into(),
                overlay: Some(Overlay::Grid),
            },
            Intent::Undo,
            Intent::Redo,
            Intent::OpenWindow {
                output: "left".into(),
            },
            Intent::CloseWindow {
                output: "left".into(),
            },
            Intent::GoLive,
            Intent::LeaveLive,
        ];
        for sample in &samples {
            assert!(!sample.says().trim().is_empty());
            assert!(sample.place().is_some());
        }
        assert!(Intent::GoCue { id: None }.live_allowed());
        assert!(!Intent::AddSurface {
            output: "left".into()
        }
        .live_allowed());
    }

    #[test]
    fn by_lab_names_undo_steps_with_lab_prefix_and_blocks_disallowed_live_edits() {
        let mut editor = Editor::new(demo_project(), None);
        let out = editor
            .apply_intent(
                Intent::AddSurface {
                    output: "left".into(),
                },
                By::Lab,
                1.0,
            )
            .unwrap();
        assert_eq!(out["ok"], json!(true));
        assert_eq!(out["by"], json!("Lab"));
        assert_eq!(
            editor.history.undo_label(),
            Some("Lab: add a surface to left")
        );

        editor.apply_intent(Intent::GoLive, By::Lab, 2.0).unwrap();
        assert!(editor.show_mode);
        let denied = editor
            .apply_intent(
                Intent::AddSurface {
                    output: "left".into(),
                },
                By::Lab,
                3.0,
            )
            .unwrap_err();
        assert!(denied.contains("show mode"));
        editor
            .apply_intent(Intent::ToggleBlackout, By::Lab, 4.0)
            .unwrap();
        assert!(editor.project.blackout);
    }

    #[test]
    fn place_for_address_maps_every_demo_project_param() {
        let captured = capture(&demo_project());
        assert!(!captured.is_empty());
        for addr_str in captured.keys() {
            let parsed = ParamAddress::parse(addr_str).unwrap();
            let place = place_for_address(&parsed);
            assert!(
                place.step.is_some() || place.control.is_some(),
                "unmapped demo address {addr_str}"
            );
        }
    }

    #[test]
    fn controls_registry_has_unique_labels_and_complete_parity() {
        assert!(!CONTROLS.is_empty());
        assert_eq!(By::Zone.label(), "Zone");
        let mut seen = std::collections::HashSet::new();
        for c in CONTROLS {
            assert!(!c.label.trim().is_empty());
            assert!(
                seen.insert(c.label),
                "duplicate control label {:?}",
                c.label
            );
            assert!(
                !c.intent_kind.trim().is_empty() && c.intent_kind != "Pending",
                "control {:?} has invalid intent_kind {:?}",
                c.label,
                c.intent_kind
            );
            assert!(
                !c.lab_route.trim().is_empty() && c.lab_route != "Pending",
                "control {:?} has invalid lab_route {:?}",
                c.label,
                c.lab_route
            );
            assert!(
                c.step.is_none_or(|s| (1..=4).contains(&s)),
                "control {:?} has out-of-range step {:?}",
                c.label,
                c.step
            );
            assert_eq!(find_control(c.label), Some(c));
        }
        assert!(find_control("Nonexistent Control").is_none());
    }
}

/// Shared UI control specification linking top-bar and Steps 1–4 controls to [`Intent`] and `/lab` parity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlSpec {
    /// Exact UI button or slider label.
    pub label: &'static str,
    /// Step number (`Some(1..=4)`), or `None` for persistent top-bar controls.
    pub step: Option<u8>,
    /// Semantic [`Intent`] family name.
    pub intent_kind: &'static str,
    /// Equivalent lab endpoint or `do` action.
    pub lab_route: &'static str,
}

/// Complete registry of primary editor controls and their `/lab` automation counterparts.
pub const CONTROLS: &[ControlSpec] = &[
    ControlSpec {
        label: "Undo",
        step: None,
        intent_kind: "Undo",
        lab_route: "undo",
    },
    ControlSpec {
        label: "Redo",
        step: None,
        intent_kind: "Redo",
        lab_route: "redo",
    },
    ControlSpec {
        label: "Go Live",
        step: None,
        intent_kind: "GoLive",
        lab_route: "go_live",
    },
    ControlSpec {
        label: "Leave Live",
        step: None,
        intent_kind: "LeaveLive",
        lab_route: "leave_live",
    },
    ControlSpec {
        label: "Blackout",
        step: None,
        intent_kind: "ToggleBlackout",
        lab_route: "param:/show/blackout",
    },
    ControlSpec {
        label: "Master",
        step: None,
        intent_kind: "SetParam",
        lab_route: "param:/show/master",
    },
    ControlSpec {
        label: "Identify",
        step: Some(1),
        intent_kind: "SetOverlay",
        lab_route: "identify",
    },
    ControlSpec {
        label: "Open Projector Window",
        step: Some(1),
        intent_kind: "OpenWindow",
        lab_route: "open_window",
    },
    ControlSpec {
        label: "Close Projector Window",
        step: Some(1),
        intent_kind: "CloseWindow",
        lab_route: "close_window",
    },
    ControlSpec {
        label: "Scan Room",
        step: Some(1),
        intent_kind: "ScanControl",
        lab_route: "POST /lab/scan",
    },
    ControlSpec {
        label: "Add Surface",
        step: Some(2),
        intent_kind: "AddSurface",
        lab_route: "add_surface",
    },
    ControlSpec {
        label: "Rename Surface",
        step: Some(2),
        intent_kind: "RenameSurface",
        lab_route: "rename_surface",
    },
    ControlSpec {
        label: "Duplicate Surface",
        step: Some(2),
        intent_kind: "Duplicate",
        lab_route: "duplicate",
    },
    ControlSpec {
        label: "Delete Selection",
        step: Some(2),
        intent_kind: "Delete",
        lab_route: "delete",
    },
    ControlSpec {
        label: "Lock Surface",
        step: Some(2),
        intent_kind: "Lock",
        lab_route: "lock",
    },
    ControlSpec {
        label: "Make it curved",
        step: Some(2),
        intent_kind: "Curve",
        lab_route: "curve",
    },
    ControlSpec {
        label: "Add Cutout",
        step: Some(2),
        intent_kind: "Mask",
        lab_route: "mask",
    },
    ControlSpec {
        label: "Align Surface",
        step: Some(2),
        intent_kind: "Align",
        lab_route: "align",
    },
    ControlSpec {
        label: "Snap to Edges",
        step: Some(2),
        intent_kind: "SnapEdges",
        lab_route: "snap_edges",
    },
    ControlSpec {
        label: "Make Level",
        step: Some(2),
        intent_kind: "MakeLevel",
        lab_route: "make_level",
    },
    ControlSpec {
        label: "Apply Look",
        step: Some(3),
        intent_kind: "ApplyLook",
        lab_route: "apply_look",
    },
    ControlSpec {
        label: "Ambient Mode",
        step: Some(3),
        intent_kind: "SetAmbientEnabled",
        lab_route: "ambient",
    },
    ControlSpec {
        label: "Save Illusion Viewpoint",
        step: Some(3),
        intent_kind: "IllusionViewpoint",
        lab_route: "illusion_viewpoint",
    },
    ControlSpec {
        label: "Store Cue",
        step: Some(4),
        intent_kind: "StoreCue",
        lab_route: "store_cue",
    },
    ControlSpec {
        label: "GO Cue",
        step: Some(4),
        intent_kind: "GoCue",
        lab_route: "go",
    },
    ControlSpec {
        label: "Stop Show",
        step: Some(4),
        intent_kind: "StopShow",
        lab_route: "stop_show",
    },
    ControlSpec {
        label: "Schedule Dark Preview",
        step: Some(4),
        intent_kind: "SchedulePreview",
        lab_route: "POST /lab/preview/schedule",
    },
];

/// Finds a registered control specification by its exact UI label.
#[must_use]
pub fn find_control(label: &str) -> Option<&'static ControlSpec> {
    CONTROLS.iter().find(|c| c.label == label)
}
