//! Reusable room mappings (projector positions, warps, masks, pins and scans).
//!
//! A show mixes two different things: the *stage calibration* (where the projectors sit, their
//! edge blends, brightness/colour balance, camera scans, surface geometry, feather masks and
//! pins) and the *content* (videos, looks, cues, soundtrack and ambient show).
//!
//! Keeping a [`Mapping`] lets a user:
//! - Save named projector spots (e.g. "Desk shelf", "Living room corner"), move the projector
//!   elsewhere, map the new spot, and later recall the old spot in one click.
//! - Export a mapping bundle (`.lumap-map.toml` + optional `<name>.scan/`) to share, back up,
//!   or move between shows without recreating surfaces from scratch.

use crate::blend::EdgeBlend;
use crate::geom::Vec2;
use crate::mask::Mask;
use crate::project::{
    BlendMode, ColorAdjust, Crop, DisplayMark, Fit, Output, Pin, Placement, Project, ProjectError,
    Source, SourceKind, Surface, TestPattern,
};
use crate::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// Schema version written by this build.
pub const MAPPING_SCHEMA_VERSION: u32 = 1;

/// File extension used for standalone mapping files.
pub const MAPPING_EXTENSION: &str = "lumap-map.toml";

fn default_true() -> bool {
    true
}

fn default_one() -> f64 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_one(v: &f64) -> bool {
    (*v - 1.0).abs() < 1e-12
}

/// Complete portable calibration of a room/projector setup without its show media.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Mapping {
    /// File format version.
    pub schema_version: u32,
    /// Human-readable spot name (e.g. `"Studio desk"`, `"Bedroom alcove"`).
    #[serde(default)]
    pub name: String,
    /// Optional reminder about where the projector sits or points.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// Unix timestamp in seconds when this mapping was saved.
    #[serde(default)]
    pub saved_at: u64,
    /// Physical projectors, their blends, colour calibration and placement.
    #[serde(default)]
    pub outputs: Vec<MappedOutput>,
    /// Mapped surfaces (geometry, masks, pins, blend mode and brightness levels).
    #[serde(default)]
    pub surfaces: Vec<MappedSurface>,
}

/// Projector calibration entry stored inside a [`Mapping`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappedOutput {
    /// Projector id.
    pub id: String,
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Enabled outputs open a window in show mode.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Soft edge blend.
    #[serde(default = "EdgeBlend::none")]
    pub blend: EdgeBlend,
    /// Brightness / contrast / gamma / sharpen calibration.
    #[serde(default)]
    pub color: ColorAdjust,
    /// Window / display placement.
    #[serde(default)]
    pub placement: Option<Placement>,
    /// Optional relative folder containing this projector's saved camera scan.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scan: Option<String>,
    /// What is remembered of the display the projector was on.
    #[serde(
        default,
        skip_serializing_if = "crate::project::display_mark::nothing_to_keep"
    )]
    pub display: Option<DisplayMark>,
}

impl From<&Output> for MappedOutput {
    fn from(o: &Output) -> Self {
        Self {
            id: o.id.clone(),
            width: o.width,
            height: o.height,
            enabled: o.enabled,
            blend: o.blend,
            color: o.color,
            placement: o.placement.clone(),
            scan: o.scan.clone(),
            display: o.display.clone(),
        }
    }
}

impl MappedOutput {
    /// Converts into a live [`Output`] (overlay cleared).
    #[must_use]
    pub fn to_output(&self) -> Output {
        Output {
            id: self.id.clone(),
            width: self.width,
            height: self.height,
            enabled: self.enabled,
            blend: self.blend,
            color: self.color,
            placement: self.placement.clone(),
            overlay: None,
            scan: self.scan.clone(),
            display: self.display.clone(),
        }
    }
}

/// Surface calibration entry stored inside a [`Mapping`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MappedSurface {
    /// Surface id.
    pub id: String,
    /// Projector id this surface draws on.
    pub output: String,
    /// Draw order within the output; lower draws first.
    #[serde(default)]
    pub z: i32,
    /// Shown at all.
    #[serde(default = "default_true")]
    pub visible: bool,
    /// Opacity in `[0,1]`.
    #[serde(default = "default_one")]
    pub opacity: f64,
    /// Surface albedo trim in `[0,1]`.
    #[serde(default = "default_one", skip_serializing_if = "is_one")]
    pub level: f64,
    /// Perspective sub-region across shared room pictures.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_quad: Option<[Vec2; 4]>,
    /// Compositing blend mode.
    #[serde(default)]
    pub blend_mode: BlendMode,
    /// Normalised crop rectangle inside the source.
    #[serde(default)]
    pub crop: Crop,
    /// Quad or Bezier warp geometry.
    #[serde(default)]
    pub warp: WarpKind,
    /// Feathered or additive polygon masks.
    #[serde(default)]
    pub masks: Vec<Mask>,
    /// Locked calibration flag.
    #[serde(default)]
    pub locked: bool,
    /// Named anchor pins in surface `0..1` coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pins: Vec<Pin>,
}

impl From<&Surface> for MappedSurface {
    fn from(s: &Surface) -> Self {
        Self {
            id: s.id.clone(),
            output: s.output.clone(),
            z: s.z,
            visible: s.visible,
            opacity: s.opacity,
            level: s.level,
            source_quad: s.source_quad,
            blend_mode: s.blend_mode,
            crop: s.crop,
            warp: s.warp.clone(),
            masks: s.masks.clone(),
            locked: s.locked,
            pins: s.pins.clone(),
        }
    }
}

impl MappedSurface {
    /// Converts into a [`Surface`] pointing at `source`.
    #[must_use]
    pub fn to_surface(&self, source: String) -> Surface {
        Surface {
            id: self.id.clone(),
            output: self.output.clone(),
            source,
            z: self.z,
            visible: self.visible,
            opacity: self.opacity,
            level: self.level,
            source_quad: self.source_quad,
            blend_mode: self.blend_mode,
            crop: self.crop,
            fit: Fit::default(),
            warp: self.warp.clone(),
            masks: self.masks.clone(),
            locked: self.locked,
            pins: self.pins.clone(),
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        }
    }
}

/// Summary returned after [`Mapping::apply_to`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ApplyReport {
    /// Number of projectors restored.
    pub outputs: usize,
    /// Number of surfaces restored.
    pub surfaces: usize,
    /// Surfaces whose existing source assignment in the target show was preserved by id.
    pub preserved_sources: usize,
    /// Newly created surfaces assigned to a default fallback source.
    pub assigned_default: usize,
    /// Number of outputs in the mapping that carried a camera scan reference.
    pub scans: usize,
}

impl Default for Mapping {
    fn default() -> Self {
        Self {
            schema_version: MAPPING_SCHEMA_VERSION,
            name: String::new(),
            note: String::new(),
            saved_at: 0,
            outputs: Vec::new(),
            surfaces: Vec::new(),
        }
    }
}

impl Mapping {
    /// Extracts a portable [`Mapping`] from `project`.
    #[must_use]
    pub fn from_project(
        project: &Project,
        name: impl Into<String>,
        note: impl Into<String>,
        saved_at: u64,
    ) -> Self {
        Self {
            schema_version: MAPPING_SCHEMA_VERSION,
            name: name.into(),
            note: note.into(),
            saved_at,
            outputs: project.outputs.iter().map(MappedOutput::from).collect(),
            surfaces: project.surfaces.iter().map(MappedSurface::from).collect(),
        }
    }

    /// Validates output ids, dimensions, and surface references.
    #[must_use]
    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();
        let mut seen_outputs = HashSet::new();
        for o in &self.outputs {
            if o.id.trim().is_empty() {
                issues.push("Output has an empty id".into());
            } else if !seen_outputs.insert(&o.id) {
                issues.push(format!("Duplicate output id {}", o.id));
            } else if !crate::project::is_valid_id(&o.id) {
                // A projector's id names its scan folder: a map someone sent may hold any text.
                issues.push(format!(
                    "Output id {:?} may hold only letters, digits, - and _",
                    o.id
                ));
            }
            if o.width == 0 || o.height == 0 {
                issues.push(format!("Output {} has zero dimensions", o.id));
            }
        }
        let mut seen_surfaces = HashSet::new();
        for s in &self.surfaces {
            if s.id.trim().is_empty() {
                issues.push("Surface has an empty id".into());
            } else if !seen_surfaces.insert(&s.id) {
                issues.push(format!("Duplicate surface id {}", s.id));
            }
            if !seen_outputs.contains(&s.output) {
                issues.push(format!(
                    "Surface {} references missing output {}",
                    s.id, s.output
                ));
            }
        }
        issues
    }

    /// Applies this mapping to `project`, replacing its outputs and surface geometry while
    /// preserving any existing surface-to-source assignments (matched by surface id) and all
    /// show-level sources, cues, soundtrack, and ambient settings.
    pub fn apply_to(&self, project: &mut Project) -> ApplyReport {
        // The fit belongs to what a surface shows, not to where it is, so it stays with it.
        let existing_sources: HashMap<String, (String, Fit)> = project
            .surfaces
            .iter()
            .map(|s| (s.id.clone(), (s.source.clone(), s.fit)))
            .collect();
        let valid_sources: HashSet<String> = project.sources.iter().map(|s| s.id.clone()).collect();

        // Pick a fallback source for surfaces that did not exist in the target show yet; if the
        // show has no sources yet, insert a clean test grid so validation succeeds out of the box.
        let fallback_source = if let Some(first) = project.sources.first() {
            first.id.clone()
        } else {
            let id = project.fresh_id("mapping-grid");
            project.sources.push(Source {
                id: id.clone(),
                kind: SourceKind::TestPattern {
                    pattern: TestPattern::Grid,
                },
            });
            id
        };

        let mut preserved_sources = 0usize;
        let mut assigned_default = 0usize;
        let mut scans = 0usize;

        project.outputs = self
            .outputs
            .iter()
            .map(|o| {
                if o.scan.is_some() {
                    scans += 1;
                }
                o.to_output()
            })
            .collect();

        project.surfaces = self
            .surfaces
            .iter()
            .map(|ms| {
                let (source, fit) = match existing_sources.get(&ms.id) {
                    Some((src, fit)) if valid_sources.contains(src) => {
                        preserved_sources += 1;
                        (src.clone(), *fit)
                    }
                    _ => {
                        assigned_default += 1;
                        (fallback_source.clone(), Fit::default())
                    }
                };
                Surface {
                    fit,
                    ..ms.to_surface(source)
                }
            })
            .collect();

        ApplyReport {
            outputs: project.outputs.len(),
            surfaces: project.surfaces.len(),
            preserved_sources,
            assigned_default,
            scans,
        }
    }

    /// Serializes to pretty TOML.
    pub fn to_toml(&self) -> Result<String, ProjectError> {
        toml::to_string_pretty(self).map_err(|e| ProjectError::Parse(e.to_string()))
    }

    /// Parses a mapping from TOML text.
    pub fn from_toml(text: &str) -> Result<Self, ProjectError> {
        let parsed: Self = toml::from_str(text)
            .map_err(|e| ProjectError::Parse(crate::private_parts::toml_error_words(text, &e)))?;
        if parsed.schema_version > MAPPING_SCHEMA_VERSION {
            return Err(ProjectError::TooNew {
                found: parsed.schema_version,
                supported: MAPPING_SCHEMA_VERSION,
            });
        }
        Ok(parsed)
    }

    /// Loads a mapping file from disk.
    pub fn load(path: &Path) -> Result<Self, ProjectError> {
        let text = std::fs::read_to_string(path)?;
        Self::from_toml(&text)
    }

    /// Writes a mapping file to disk, creating parent directories when needed.
    pub fn save(&self, path: &Path) -> Result<(), ProjectError> {
        if let Some(dir) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, self.to_toml()?)?;
        Ok(())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    #[test]
    fn mapping_round_trips_and_preserves_show_sources() {
        let mut src_show = demo_project();
        src_show.outputs[0].placement = Some(Placement {
            monitor: r"\\.\DISPLAY2".into(),
            x: 1920,
            y: 0,
        });
        src_show.outputs[0].scan = Some("wall.scan".into());
        let first_id = src_show.surfaces[0].id.clone();

        let map = Mapping::from_project(&src_show, "Living Room Wall", "On tall shelf", 123_456);
        assert!(map.validate().is_empty());

        let toml = map.to_toml().unwrap();
        let back = Mapping::from_toml(&toml).unwrap();
        assert_eq!(back, map);

        // Apply onto another project that already assigned a custom look to matching surface id.
        let mut target = demo_project();
        target.sources.push(Source {
            id: "custom-look".into(),
            kind: SourceKind::Generator {
                pattern: crate::project::GeneratorKind::Aurora,
                speed: 1.0,
                color: [1.0, 1.0, 1.0, 1.0],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: crate::project::LookTuning::default(),
            },
        });
        target.surface_mut(&first_id).unwrap().source = "custom-look".into();

        let report = back.apply_to(&mut target);
        assert_eq!(report.outputs, map.outputs.len());
        assert_eq!(report.surfaces, map.surfaces.len());
        assert_eq!(target.surface(&first_id).unwrap().source, "custom-look");
        assert!(target.validate().iter().all(|i| !i.error));
    }

    #[test]
    fn applying_to_empty_project_creates_fallback_source_and_validates() {
        let src_show = demo_project();
        let map = Mapping::from_project(&src_show, "Desk", "", 99);
        let mut empty = Project::default();
        let report = map.apply_to(&mut empty);
        assert_eq!(report.assigned_default, map.surfaces.len());
        assert_eq!(report.preserved_sources, 0);
        assert!(!empty.sources.is_empty());
        assert!(empty.validate().iter().all(|i| !i.error));
    }

    #[test]
    fn rejects_future_schema_and_catches_dangling_surface_output() {
        let err = Mapping::from_toml("schema_version = 999\n").unwrap_err();
        assert!(matches!(err, ProjectError::TooNew { found: 999, .. }));

        let bad = Mapping {
            outputs: vec![],
            surfaces: vec![MappedSurface::from(&demo_project().surfaces[0])],
            ..Mapping::default()
        };
        assert!(!bad.validate().is_empty());

        // A projector id names a scan folder, so one that could name any folder is refused.
        let mut odd = Mapping::from_project(&demo_project(), "Sent", "", 1);
        odd.outputs[0].id = "..\\..\\Documents".into();
        assert!(odd.validate().iter().any(|i| i.contains("only letters")));
    }
}
