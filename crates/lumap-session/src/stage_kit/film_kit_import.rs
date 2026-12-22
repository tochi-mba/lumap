//! 1-click Import Creator Film / Folder round-trip: matches `<surface_id>.mp4`/`.png`
//! renders (plus optional `markers.json`) or a single `1920x1080` master film onto surfaces in
//! a single undo step.

use crate::state::{source_kind_for, Editor};
use anyhow::{bail, Context};
use lumap_core::cues::{Cue, CueRole};
use lumap_core::game::build_stage_kit;
use lumap_core::geom::Vec2;
use lumap_core::params::ParamValue;
use lumap_core::project::{BlendMode, Playback, Project, Source, SourceKind};
use lumap_core::words::count;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

type RelativeEntry = (String, String, SourceKind, BlendMode, Option<[[f32; 2]; 4]>);

/// Whether an import matched a folder of per-surface files or one whole-room master film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    /// Per-surface files (`<surface_id>.mp4`/`.png` or sequence subfolders) + optional `markers.json`.
    PerSurfaceFolder,
    /// Single `1920x1080` master projector/stage video or image mapped via `source_quad`.
    MasterComposite,
    /// Only a `markers.json` timeline cue file was picked.
    MarkersOnly,
}

impl ImportMode {
    /// Short human-readable label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PerSurfaceFolder => "Per-surface folder",
            Self::MasterComposite => "Master film",
            Self::MarkersOnly => "Markers only",
        }
    }
}

/// One matched surface asset planned or applied during import.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchedSurfaceAsset {
    /// Target surface id in the project.
    pub surface_id: String,
    /// Source file or subfolder path on disk.
    pub path: PathBuf,
    /// File name shown in the summary checklist.
    pub file_name: String,
    /// Kind label (`"video"`, `"image"`, `"sequence"`).
    pub kind_label: String,
    /// Blend mode applied on import.
    pub blend_mode: BlendMode,
    /// Normalized `[TL, TR, BR, BL]` `source_quad` when mapping a single master film.
    pub stage_quad: Option<[[f32; 2]; 4]>,
}

/// One marker read from an optional `markers.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportedMarker {
    /// Timestamp in seconds.
    pub time_seconds: f64,
    /// Display label.
    pub label: String,
    /// Marker kind (`"cue"`, `"hit"`, `"lyric"`, `"beat"`, `"custom"`).
    pub kind: String,
}

/// Dry-run plan produced by [`plan_creator_film_import`].
#[derive(Debug, Clone, PartialEq)]
pub struct CreatorFilmImportPlan {
    /// Detected import mode.
    pub mode: ImportMode,
    /// Matched surface assets.
    pub matched: Vec<MatchedSurfaceAsset>,
    /// Project surfaces that had no matching file in the folder.
    pub unmatched_surfaces: Vec<String>,
    /// Media files in the folder that did not match any surface.
    pub ignored_files: Vec<String>,
    /// Parsed markers from `markers.json` when present.
    pub markers: Vec<ImportedMarker>,
}

/// Summary report returned after applying a creator film import in one undo step.
#[derive(Debug, Clone, PartialEq)]
pub struct CreatorFilmImportReport {
    /// Mode used.
    pub mode: ImportMode,
    /// Matched surfaces with their assigned files.
    pub matched: Vec<MatchedSurfaceAsset>,
    /// Project surfaces left untouched.
    pub unmatched_surfaces: Vec<String>,
    /// Extra media files ignored.
    pub ignored_files: Vec<String>,
    /// Number of markers imported into cues.
    pub markers_imported: usize,
}

impl CreatorFilmImportReport {
    /// Single-line status summary, e.g. `"Matched 7 surfaces: door_upper.mp4, counter_ledge.mp4..."`.
    #[must_use]
    pub fn summary_line(&self) -> String {
        if self.matched.is_empty() && self.markers_imported > 0 {
            return format!("Imported {}", count(self.markers_imported, "marker"));
        }
        let preview: Vec<&str> = self
            .matched
            .iter()
            .take(3)
            .map(|m| m.file_name.as_str())
            .collect();
        let tail = if self.matched.len() > 3 {
            format!(", +{} more", self.matched.len() - 3)
        } else {
            String::new()
        };
        let marker_note = if self.markers_imported > 0 {
            format!(" (+{})", count(self.markers_imported, "marker"))
        } else {
            String::new()
        };
        format!(
            "Matched {}: {}{tail}{marker_note}",
            count(self.matched.len(), "surface"),
            preview.join(", ")
        )
    }
}

/// Plans matching a folder of per-surface renders (and optional `markers.json`) or a single
/// `1920x1080` master video/PNG onto `project.surfaces`.
pub fn plan_creator_film_import(
    project: &Project,
    path: &Path,
) -> anyhow::Result<CreatorFilmImportPlan> {
    if !path.exists() {
        bail!("Path does not exist: {}", path.display());
    }
    if path.is_file() {
        return plan_single_file(project, path);
    }
    if path.is_dir() {
        return plan_folder(project, path);
    }
    bail!("Unsupported path: {}", path.display());
}

fn plan_single_file(project: &Project, path: &Path) -> anyhow::Result<CreatorFilmImportPlan> {
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    if name.eq_ignore_ascii_case("markers.json") {
        let markers = load_markers_file(path)?;
        return Ok(CreatorFilmImportPlan {
            mode: ImportMode::MarkersOnly,
            matched: Vec::new(),
            unmatched_surfaces: project.surfaces.iter().map(|s| s.id.clone()).collect(),
            ignored_files: Vec::new(),
            markers,
        });
    }
    let Some(kind) = source_kind_for(path) else {
        bail!("Unsupported creator media file: {}", path.display());
    };
    let kind_label = kind_short_label(&kind);
    let kit = build_stage_kit(project);
    let corners_by_id: HashMap<&str, [[f32; 2]; 4]> = kit
        .surfaces
        .iter()
        .map(|s| (s.id.as_str(), s.corners))
        .collect();
    let matched: Vec<MatchedSurfaceAsset> = project
        .surfaces
        .iter()
        .map(|s| MatchedSurfaceAsset {
            surface_id: s.id.clone(),
            path: path.to_path_buf(),
            file_name: name.clone(),
            kind_label: kind_label.clone(),
            blend_mode: BlendMode::Normal,
            stage_quad: corners_by_id.get(s.id.as_str()).copied(),
        })
        .collect();
    if matched.is_empty() {
        bail!("Add at least one mapped surface before importing a master film.");
    }
    let markers_path = path
        .parent()
        .map(|p| p.join("markers.json"))
        .filter(|p| p.is_file());
    let markers = markers_path
        .map(|p| load_markers_file(&p))
        .transpose()?
        .unwrap_or_default();
    Ok(CreatorFilmImportPlan {
        mode: ImportMode::MasterComposite,
        matched,
        unmatched_surfaces: Vec::new(),
        ignored_files: Vec::new(),
        markers,
    })
}

fn plan_folder(project: &Project, dir: &Path) -> anyhow::Result<CreatorFilmImportPlan> {
    let mut candidates = collect_folder_candidates(dir)?;
    let renders_sub = dir.join("renders");
    if candidates.is_empty() && renders_sub.is_dir() {
        candidates = collect_folder_candidates(&renders_sub)?;
    }

    let markers_path = [dir.join("markers.json"), renders_sub.join("markers.json")]
        .into_iter()
        .find(|p| p.is_file());
    let markers = markers_path
        .map(|p| load_markers_file(&p))
        .transpose()?
        .unwrap_or_default();

    let mut matched = Vec::new();
    let mut used_paths = HashSet::new();
    let mut unmatched_surfaces = Vec::new();

    for surf in &project.surfaces {
        if let Some(best) = find_best_candidate(&surf.id, &candidates, &used_paths) {
            used_paths.insert(best.path.clone());
            matched.push(MatchedSurfaceAsset {
                surface_id: surf.id.clone(),
                path: best.path.clone(),
                file_name: best.file_name.clone(),
                kind_label: best.kind_label.clone(),
                blend_mode: best.blend_mode,
                stage_quad: None,
            });
        } else {
            unmatched_surfaces.push(surf.id.clone());
        }
    }

    if matched.is_empty() && markers.is_empty() {
        bail!(
            "No files matching mapped surfaces (e.g. <surface_id>.mp4 or .png) found in {}",
            dir.display()
        );
    }
    let ignored_files = candidates
        .into_iter()
        .filter(|c| !used_paths.contains(&c.path))
        .map(|c| c.file_name)
        .collect();
    Ok(CreatorFilmImportPlan {
        mode: ImportMode::PerSurfaceFolder,
        matched,
        unmatched_surfaces,
        ignored_files,
        markers,
    })
}

#[derive(Debug, Clone)]
struct FolderCandidate {
    path: PathBuf,
    file_name: String,
    stem_lower: String,
    kind_label: String,
    is_video: bool,
    blend_mode: BlendMode,
}

fn collect_folder_candidates(dir: &Path) -> anyhow::Result<Vec<FolderCandidate>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            if file_name.eq_ignore_ascii_case("masks") || file_name.starts_with('.') {
                continue;
            }
            if dir_has_image_frames(&path) {
                out.push(FolderCandidate {
                    stem_lower: file_name.to_ascii_lowercase(),
                    blend_mode: blend_hint_from_name(&file_name),
                    path,
                    file_name,
                    kind_label: "sequence".to_string(),
                    is_video: true,
                });
            }
            continue;
        }
        let stem = path
            .file_stem()
            .map_or_else(String::new, |s| s.to_string_lossy().to_ascii_lowercase());
        if is_kit_guide_stem(&stem) {
            continue;
        }
        let Some(kind) = source_kind_for(&path) else {
            continue;
        };
        let is_video = matches!(kind, SourceKind::Video { .. } | SourceKind::Sequence { .. });
        out.push(FolderCandidate {
            stem_lower: stem,
            blend_mode: blend_hint_from_name(&file_name),
            kind_label: kind_short_label(&kind),
            path,
            file_name,
            is_video,
        });
    }
    out.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    Ok(out)
}

fn dir_has_image_frames(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|e| {
        e.path()
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
    })
}

fn is_kit_guide_stem(stem: &str) -> bool {
    matches!(
        stem,
        "uv-guide" | "uv_guide" | "room-backdrop" | "room_backdrop" | "stage_template"
    )
}

fn blend_hint_from_name(name: &str) -> BlendMode {
    let lower = name.to_ascii_lowercase();
    if lower.contains("_add.") || lower.contains("-add.") || lower.ends_with("_add") {
        BlendMode::Add
    } else if lower.contains("_screen.") || lower.contains("-screen.") || lower.ends_with("_screen")
    {
        BlendMode::Screen
    } else if lower.contains("_multiply.")
        || lower.contains("-multiply.")
        || lower.ends_with("_multiply")
    {
        BlendMode::Multiply
    } else {
        BlendMode::Normal
    }
}

fn normalize_key(s: &str) -> String {
    s.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn find_best_candidate<'a>(
    surface_id: &str,
    candidates: &'a [FolderCandidate],
    used: &HashSet<PathBuf>,
) -> Option<&'a FolderCandidate> {
    let sid_lower = surface_id.to_ascii_lowercase();
    let sid_norm = normalize_key(surface_id);
    let mut best: Option<(u8, &'a FolderCandidate)> = None;
    for cand in candidates {
        if used.contains(&cand.path) {
            continue;
        }
        let rank = if cand.stem_lower == sid_lower {
            u8::from(!cand.is_video)
        } else if !sid_norm.is_empty() && normalize_key(&cand.stem_lower) == sid_norm {
            if cand.is_video {
                2
            } else {
                3
            }
        } else if cand.stem_lower.starts_with(&format!("{sid_lower}_"))
            || cand.stem_lower.starts_with(&format!("{sid_lower}-"))
        {
            if cand.is_video {
                4
            } else {
                5
            }
        } else {
            continue;
        };
        if best.is_none_or(|(b_rank, _)| rank < b_rank) {
            best = Some((rank, cand));
        }
    }
    best.map(|(_, c)| c)
}

fn kind_short_label(kind: &SourceKind) -> String {
    match kind {
        SourceKind::Video { .. } => "video".to_string(),
        SourceKind::Image { .. } => "image".to_string(),
        SourceKind::Sequence { .. } => "sequence".to_string(),
        _ => "media".to_string(),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum MarkersFile {
    Array(Vec<RawMarker>),
    Wrapped { markers: Vec<RawMarker> },
}

#[derive(Deserialize)]
struct RawMarker {
    #[serde(alias = "time_seconds", alias = "t", alias = "at")]
    time: f64,
    #[serde(default, alias = "text", alias = "name")]
    label: String,
    #[serde(default)]
    kind: String,
}

fn load_markers_file(path: &Path) -> anyhow::Result<Vec<ImportedMarker>> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let parsed: MarkersFile =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    let raw = match parsed {
        MarkersFile::Array(v) => v,
        MarkersFile::Wrapped { markers } => markers,
    };
    let mut out: Vec<ImportedMarker> = raw
        .into_iter()
        .filter(|m| m.time.is_finite() && m.time >= 0.0)
        .map(|m| ImportedMarker {
            time_seconds: m.time,
            label: if m.label.trim().is_empty() {
                "Marker".to_string()
            } else {
                m.label.trim().to_string()
            },
            kind: if m.kind.trim().is_empty() {
                "cue".to_string()
            } else {
                m.kind.trim().to_ascii_lowercase()
            },
        })
        .collect();
    out.sort_by(|a, b| a.time_seconds.total_cmp(&b.time_seconds));
    Ok(out)
}

/// Applies the planned creator film or folder import onto `editor` in a **single undo step**.
pub fn apply_creator_film_import(
    editor: &mut Editor,
    path: &Path,
) -> anyhow::Result<CreatorFilmImportReport> {
    let plan = plan_creator_film_import(&editor.project, path)?;
    let relative_entries: Vec<RelativeEntry> = plan
        .matched
        .iter()
        .filter_map(|m| {
            let rel = editor.relative_path(&m.path);
            let kind = source_kind_for_rel(&m.path, &rel)?;
            let src_base = match plan.mode {
                ImportMode::MasterComposite => "film_master".to_string(),
                _ => format!("film_{}", m.surface_id),
            };
            Some((
                m.surface_id.clone(),
                src_base,
                kind,
                m.blend_mode,
                m.stage_quad,
            ))
        })
        .collect();

    let markers_to_import = plan.markers.clone();
    let mode = plan.mode;
    let applied = editor.edit_named("Import creator film", |p| {
        let mut shared_master_id: Option<String> = None;
        for (surf_id, src_base, kind, blend, quad) in &relative_entries {
            let source_id = if mode == ImportMode::MasterComposite {
                if let Some(id) = &shared_master_id {
                    id.clone()
                } else {
                    let id = upsert_source(p, src_base, kind.clone());
                    shared_master_id = Some(id.clone());
                    id
                }
            } else {
                upsert_source(p, src_base, kind.clone())
            };
            if let Some(surface) = p.surface_mut(surf_id) {
                surface.source = source_id;
                // The kit has each film made at its surface's own shape.
                surface.fit = lumap_core::project::Fit::default();
                surface.visible = true;
                surface.opacity = 1.0;
                surface.blend_mode = *blend;
                surface.source_quad =
                    quad.map(|q| q.map(|pt| Vec2::new(f64::from(pt[0]), f64::from(pt[1]))));
            }
        }
        if !markers_to_import.is_empty() {
            append_marker_cues(p, &markers_to_import);
        }
    });
    if !applied {
        bail!("Cannot import creator film while show mode is locked.");
    }
    let report = CreatorFilmImportReport {
        mode: plan.mode,
        matched: plan.matched,
        unmatched_surfaces: plan.unmatched_surfaces,
        ignored_files: plan.ignored_files,
        markers_imported: plan.markers.len(),
    };
    editor.status = report.summary_line();
    Ok(report)
}

fn source_kind_for_rel(abs: &Path, rel: &str) -> Option<SourceKind> {
    if abs.is_dir() {
        return Some(SourceKind::Sequence {
            path: rel.to_string(),
            fps: 30.0,
            playback: Playback::default(),
        });
    }
    match source_kind_for(abs)? {
        SourceKind::Image { .. } => Some(SourceKind::Image {
            path: rel.to_string(),
        }),
        SourceKind::Video { playback, .. } => Some(SourceKind::Video {
            path: rel.to_string(),
            playback,
        }),
        SourceKind::Sequence { playback, .. } => Some(SourceKind::Sequence {
            path: rel.to_string(),
            fps: 30.0,
            playback,
        }),
        other => Some(other),
    }
}

fn upsert_source(project: &mut Project, base: &str, kind: SourceKind) -> String {
    if let Some(existing) = project.sources.iter().find(|s| s.kind == kind) {
        return existing.id.clone();
    }
    let id = project.fresh_id(base);
    project.sources.push(Source {
        id: id.clone(),
        kind,
    });
    id
}

fn append_marker_cues(project: &mut Project, markers: &[ImportedMarker]) {
    for (idx, m) in markers.iter().enumerate() {
        let id = project.fresh_id(&format!("marker_{}", m.label));
        let follow = markers
            .get(idx + 1)
            .map(|next| (next.time_seconds - m.time_seconds).max(0.1));
        let role = if m.kind == "hit" {
            CueRole::Hit
        } else {
            CueRole::Part
        };
        let mut values = BTreeMap::new();
        for s in &project.surfaces {
            values.insert(
                format!("/surface/{}/visible", s.id),
                ParamValue::Bool(s.visible),
            );
            values.insert(
                format!("/surface/{}/opacity", s.id),
                ParamValue::Number(s.opacity),
            );
        }
        project.cues.push(Cue {
            id,
            name: m.label.clone(),
            fade_seconds: 0.25,
            follow_seconds: follow,
            wait_for_go: false,
            role: Some(role),
            values,
        });
    }
}
