//! Export a self-contained Film & Story Kit for Blender 4.x/5.x, After Effects, `DaVinci`
//! Resolve, Premiere, `TouchDesigner`, and AI-video creators, plus 1-click round-trip import.

#[path = "film_kit_blender.rs"]
mod blender;
#[path = "film_kit_import.rs"]
mod import;
#[path = "film_kit_render.rs"]
mod render;
#[cfg(test)]
#[path = "film_kit_tests.rs"]
mod tests;

pub use blender::{blender_startup_script, readme_text};
pub use import::{
    apply_creator_film_import, plan_creator_film_import, CreatorFilmImportPlan,
    CreatorFilmImportReport, ImportedMarker, MatchedSurfaceAsset,
};
pub use render::{render_room_backdrop_rgba, render_surface_mask_l8, render_uv_guide_rgba};

use crate::scan::ScanData;
use crate::state::Editor;
use anyhow::Context;
use lumap_core::cues::start_times;
use lumap_core::game::{
    stage_masks, stage_point_for_output, StageFeature, StageKit, StageMask, StageSafeSpot,
};
use lumap_core::geom::Vec2;
use lumap_core::project::{BlendMode, Project, SourceKind, Surface, WidgetKind};
use lumap_core::warp::WarpKind;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Version of the `film-kit.json` manifest format.
pub const FILM_KIT_VERSION: u32 = 1;
/// Default timeline frame rate exported to Blender and NLEs.
pub const FILM_KIT_FPS: u32 = 30;
/// Maximum long-edge texture size suggested for rectified surface textures.
const MAX_RECTIFIED_TEX: f64 = 2048.0;
/// Minimum long-edge texture size suggested for tiny surfaces.
const MIN_RECTIFIED_LONG_EDGE: f64 = 512.0;

/// Output projector geometry exported in `film-kit.json` (strictly without camera metadata).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmOutput {
    /// Projector identifier.
    pub id: String,
    /// Projector width in pixels.
    pub width: u32,
    /// Projector height in pixels.
    pub height: u32,
    /// Whether this projector is enabled.
    pub enabled: bool,
    /// Normalized `[x, y, width, height]` region on the combined stage canvas.
    pub stage_rect: [f32; 4],
}

/// Bicubic Bezier control grid exported when a surface uses a curved warp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmBezier {
    /// Number of patches horizontally.
    pub cols: u32,
    /// Number of patches vertically.
    pub rows: u32,
    /// Control points in normalized `0..=1` projector coordinates.
    pub control_points_norm: Vec<[f32; 2]>,
    /// Control points in projector pixel coordinates.
    pub control_points_px: Vec<[f32; 2]>,
    /// Control points in normalized `0..=1` stage canvas coordinates.
    pub stage_control_points_norm: Vec<[f32; 2]>,
}

/// One mapped surface inside `film-kit.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmSurface {
    /// Surface id.
    pub id: String,
    /// Human-readable surface name.
    pub name: String,
    /// Optional friendly nicknames.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nicknames: Vec<String>,
    /// Projector output id this surface lives on.
    pub output_id: String,
    /// Semantic role (`"wall"`, `"door"`, `"floor"`, etc.).
    pub role: String,
    /// Blend mode (`"normal"`, `"add"`, `"multiply"`, `"screen"`).
    pub blend_mode: String,
    /// Z draw order within its output.
    pub z: i32,
    /// Whether the surface is visible.
    pub visible: bool,
    /// Opacity (`0..=1`).
    pub opacity: f64,
    /// Four corners `[TL, TR, BR, BL]` in normalized `0..=1` projector coordinates.
    pub corners_norm: [[f32; 2]; 4],
    /// Four corners `[TL, TR, BR, BL]` in projector pixel coordinates.
    pub corners_px: [[f32; 2]; 4],
    /// Four corners `[TL, TR, BR, BL]` in normalized `0..=1` stage canvas coordinates.
    pub stage_corners_norm: [[f32; 2]; 4],
    /// Optional Bezier control grid when curved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bezier: Option<FilmBezier>,
    /// Rectified wall-plane aspect ratio (`width / height`).
    pub aspect_ratio: f32,
    /// Recommended flat texture `[width, height]` in pixels so artists paint straight rectangles.
    pub recommended_tex_size: [u32; 2],
    /// Surface masks in stage coordinates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<StageMask>,
    /// Relative path to the white-on-black alpha mask PNG (`masks/<surface_id>.png`).
    pub mask_file: String,
}

/// Legible text/character placement spots from the companion `SafeMap`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmSafeMap {
    /// Projector id covered by the `SafeMap`.
    pub output_id: String,
    /// Grid columns.
    pub width: u32,
    /// Grid rows.
    pub height: u32,
    /// Best legible spots in stage coordinates.
    pub spots: Vec<StageSafeSpot>,
}

/// One audio track hint in `film-kit.json` (basename only, never full local paths).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmTrack {
    /// Audio filename hint (basename).
    pub filename: String,
    /// Display title.
    pub title: String,
    /// Start time on the show timeline in seconds.
    pub start_seconds: f64,
    /// Played duration in seconds.
    pub duration_seconds: f64,
}

/// A cue/story section range on the show timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmSection {
    /// Cue identifier.
    pub id: String,
    /// Section label.
    pub name: String,
    /// Start time in seconds.
    pub start_seconds: f64,
    /// End time in seconds.
    pub end_seconds: f64,
    /// Role (`"part"` or `"hit"`).
    pub role: String,
}

/// A timeline marker (cue, beat, lyric, or word-hit).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmMarker {
    /// Timestamp in seconds.
    pub time_seconds: f64,
    /// Marker label.
    pub label: String,
    /// Marker category (`"cue"`, `"beat"`, `"lyric"`, `"hit"`).
    pub kind: String,
}

/// Soundtrack timing, BPM, beats, sections, and lyric/hit markers when present.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmSoundtrack {
    /// Audio tracks in playing order.
    pub tracks: Vec<FilmTrack>,
    /// Total duration in seconds.
    pub total_duration_seconds: f64,
    /// Primary BPM when detected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// Beat timestamps in seconds across the timeline.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub beats_seconds: Vec<f64>,
    /// Cue/story sections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sections: Vec<FilmSection>,
    /// Timeline markers (cues, lyrics, word hits).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub markers: Vec<FilmMarker>,
}

/// Generated file manifest inside `film-kit.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilmFiles {
    /// UV alignment guide image (`uv-guide.png`).
    pub uv_guide: String,
    /// Darkened room scan backdrop (`room-backdrop.png`).
    pub room_backdrop: String,
    /// Blender 4.x/5.x startup script (`open_in_blender.py`).
    pub blender_script: String,
    /// Plain-English README (`README.txt`).
    pub readme: String,
    /// Per-surface white-on-black mask PNGs.
    pub masks: Vec<String>,
}

/// Complete `film-kit.json` manifest.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilmKitManifest {
    /// Format version ([`FILM_KIT_VERSION`]).
    pub version: u32,
    /// Project name (`"Untitled show"` when empty).
    pub project_name: String,
    /// Timeline frame rate (`30` by default).
    pub fps: u32,
    /// Combined stage canvas width in pixels.
    pub canvas_width: u32,
    /// Combined stage canvas height in pixels.
    pub canvas_height: u32,
    /// Projector outputs.
    pub outputs: Vec<FilmOutput>,
    /// Mapped surfaces with corners, Bezier grids, rectified sizes, and masks.
    pub surfaces: Vec<FilmSurface>,
    /// Scanned architectural features (`ledge`, `lip`, `corner`, `clutter`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub room_features: Vec<StageFeature>,
    /// Companion `SafeMap` readable text/character spots when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub safe_map: Option<FilmSafeMap>,
    /// Soundtrack beats, sections, and lyric/hit markers when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soundtrack: Option<FilmSoundtrack>,
    /// Relative paths of generated assets in the kit folder.
    pub files: FilmFiles,
}

/// Report returned after writing a Film & Story Kit folder.
#[derive(Debug, Clone)]
pub struct FilmKitReport {
    /// The exported manifest.
    pub manifest: FilmKitManifest,
    /// Serialized `film-kit.json` text.
    pub json: String,
    /// Absolute paths of every file written.
    pub files: Vec<PathBuf>,
}

/// Builds a privacy-safe [`FilmKitManifest`] from the live editor state (project, scans,
/// `SafeMap`, soundtrack, and cues).
#[must_use]
pub fn build_film_kit_manifest(editor: &Editor) -> FilmKitManifest {
    let stage_kit = editor.stage_kit_for_engines();
    let base_dir = editor.base_dir();
    build_film_kit_manifest_from(&editor.project, &stage_kit, Some(&base_dir))
}

/// Pure manifest builder from `project`, precomputed `stage_kit`, and optional `base_dir` for
/// resolving local `.lrc` lyric files.
#[must_use]
pub fn build_film_kit_manifest_from(
    project: &Project,
    stage_kit: &StageKit,
    base_dir: Option<&Path>,
) -> FilmKitManifest {
    let out_rects = output_stage_rect_map(project, stage_kit);
    let out_dims: HashMap<&str, (u32, u32)> = project
        .outputs
        .iter()
        .map(|o| (o.id.as_str(), (o.width.max(1), o.height.max(1))))
        .collect();
    let outputs: Vec<FilmOutput> = project
        .outputs
        .iter()
        .map(|o| FilmOutput {
            id: o.id.clone(),
            width: o.width.max(1),
            height: o.height.max(1),
            enabled: o.enabled,
            stage_rect: out_rects
                .get(o.id.as_str())
                .copied()
                .unwrap_or([0.0, 0.0, 1.0, 1.0]),
        })
        .collect();
    let mut used_mask_names = BTreeSet::new();
    let surfaces: Vec<FilmSurface> = project
        .surfaces
        .iter()
        .map(|s| build_film_surface(project, s, &out_dims, &mut used_mask_names))
        .collect();
    let mask_files: Vec<String> = surfaces.iter().map(|s| s.mask_file.clone()).collect();
    let safe_map = stage_kit.safe_map.as_ref().map(|sm| FilmSafeMap {
        output_id: sm.output_id.clone(),
        width: sm.width,
        height: sm.height,
        spots: sm.spots.clone(),
    });
    let soundtrack = build_film_soundtrack(project, base_dir);
    let project_name = if stage_kit.project_name.trim().is_empty() {
        "Untitled show".to_string()
    } else {
        stage_kit.project_name.clone()
    };
    FilmKitManifest {
        version: FILM_KIT_VERSION,
        project_name,
        fps: FILM_KIT_FPS,
        canvas_width: stage_kit.canvas_width.max(1),
        canvas_height: stage_kit.canvas_height.max(1),
        outputs,
        surfaces,
        room_features: stage_kit.room_features.clone(),
        safe_map,
        soundtrack,
        files: FilmFiles {
            uv_guide: "uv-guide.png".to_string(),
            room_backdrop: "room-backdrop.png".to_string(),
            blender_script: "open_in_blender.py".to_string(),
            readme: "README.txt".to_string(),
            masks: mask_files,
        },
    }
}

/// Writes the complete Film & Story Kit folder (`film-kit.json`, `masks/*.png`, `uv-guide.png`,
/// `room-backdrop.png`, `open_in_blender.py`, and `README.txt`) into `dir`.
pub fn write_film_kit(editor: &Editor, dir: &Path) -> anyhow::Result<FilmKitReport> {
    let stage_kit = editor.stage_kit_for_engines();
    let scans: HashMap<String, Arc<ScanData>> = editor
        .project
        .outputs
        .iter()
        .filter_map(|o| editor.scans.get(&o.id).map(|s| (o.id.clone(), s)))
        .collect();
    let scan_refs: HashMap<String, &ScanData> =
        scans.iter().map(|(k, v)| (k.clone(), v.as_ref())).collect();
    let base_dir = editor.base_dir();
    let manifest = build_film_kit_manifest_from(&editor.project, &stage_kit, Some(&base_dir));
    write_film_kit_with(&editor.project, &manifest, &scan_refs, dir)
}

/// Writes a Film & Story Kit from pre-built components and optional scan photos into `dir`.
pub fn write_film_kit_with(
    project: &Project,
    manifest: &FilmKitManifest,
    scans: &HashMap<String, &ScanData, impl std::hash::BuildHasher>,
    dir: &Path,
) -> anyhow::Result<FilmKitReport> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let masks_dir = dir.join("masks");
    std::fs::create_dir_all(&masks_dir)
        .with_context(|| format!("creating {}", masks_dir.display()))?;

    let camera_secrets = collect_camera_names(project, scans);
    let mut files = Vec::new();

    let raw_json = serde_json::to_string_pretty(manifest).context("serialising film-kit.json")?;
    let json = redact_camera_names(&raw_json, &camera_secrets);
    let json_path = dir.join("film-kit.json");
    std::fs::write(&json_path, &json)
        .with_context(|| format!("writing {}", json_path.display()))?;
    files.push(json_path);

    for surf_meta in &manifest.surfaces {
        let Some(surf) = project.surface(&surf_meta.id) else {
            continue;
        };
        let (ow, oh) = project
            .output(&surf.output)
            .map_or((1920, 1080), |o| (o.width.max(1), o.height.max(1)));
        let mask_l8 = render_surface_mask_l8(surf, ow, oh);
        let img = image::GrayImage::from_raw(ow, oh, mask_l8)
            .context("building surface mask PNG buffer")?;
        let mask_path = dir.join(&surf_meta.mask_file);
        img.save(&mask_path)
            .with_context(|| format!("writing {}", mask_path.display()))?;
        files.push(mask_path);
    }

    let (uv_w, uv_h, uv_rgba) = render_uv_guide_rgba(project, manifest);
    let uv_img =
        image::RgbaImage::from_raw(uv_w, uv_h, uv_rgba).context("building uv-guide.png")?;
    let uv_path = dir.join("uv-guide.png");
    uv_img
        .save(&uv_path)
        .with_context(|| format!("writing {}", uv_path.display()))?;
    files.push(uv_path);

    let (bg_w, bg_h, bg_rgba) = render_room_backdrop_rgba(project, manifest, scans);
    let bg_img =
        image::RgbaImage::from_raw(bg_w, bg_h, bg_rgba).context("building room-backdrop.png")?;
    let bg_path = dir.join("room-backdrop.png");
    bg_img
        .save(&bg_path)
        .with_context(|| format!("writing {}", bg_path.display()))?;
    files.push(bg_path);

    let py = redact_camera_names(&blender_startup_script(manifest), &camera_secrets);
    let py_path = dir.join("open_in_blender.py");
    std::fs::write(&py_path, py).with_context(|| format!("writing {}", py_path.display()))?;
    files.push(py_path);

    let readme = redact_camera_names(&readme_text(manifest), &camera_secrets);
    let readme_path = dir.join("README.txt");
    std::fs::write(&readme_path, readme)
        .with_context(|| format!("writing {}", readme_path.display()))?;
    files.push(readme_path);

    Ok(FilmKitReport {
        manifest: manifest.clone(),
        json,
        files,
    })
}

fn build_film_surface(
    project: &Project,
    surface: &Surface,
    out_dims: &HashMap<&str, (u32, u32)>,
    used_mask_names: &mut BTreeSet<String>,
) -> FilmSurface {
    let (ow, oh) = out_dims
        .get(surface.output.as_str())
        .copied()
        .unwrap_or((1920, 1080));
    let local = surface_corners_vec2(surface);
    let corners_norm = local.map(|c| [c.x as f32, c.y as f32]);
    let corners_px = local.map(|c| [(c.x * f64::from(ow)) as f32, (c.y * f64::from(oh)) as f32]);
    let stage_corners_norm = local.map(|c| {
        let [sx, sy] = stage_point_for_output(project, &surface.output, [c.x, c.y]);
        [sx as f32, sy as f32]
    });
    let (aspect_ratio, recommended_tex_size) = rectified_dimensions(local, ow, oh);
    let bezier = match &surface.warp {
        WarpKind::Quad(_) => None,
        WarpKind::Bezier(b) => Some(FilmBezier {
            cols: b.cols,
            rows: b.rows,
            control_points_norm: b
                .control_points
                .iter()
                .map(|p| [p.x as f32, p.y as f32])
                .collect(),
            control_points_px: b
                .control_points
                .iter()
                .map(|p| [(p.x * f64::from(ow)) as f32, (p.y * f64::from(oh)) as f32])
                .collect(),
            stage_control_points_norm: b
                .control_points
                .iter()
                .map(|p| {
                    let [sx, sy] = stage_point_for_output(project, &surface.output, [p.x, p.y]);
                    [sx as f32, sy as f32]
                })
                .collect(),
        }),
    };
    let mask_slug = unique_mask_slug(&surface.id, used_mask_names);
    FilmSurface {
        id: surface.id.clone(),
        name: surface.id.clone(),
        nicknames: surface.nicknames.clone(),
        output_id: surface.output.clone(),
        role: project.game.surface_role(&surface.id),
        blend_mode: blend_mode_name(surface.blend_mode).to_string(),
        z: surface.z,
        visible: surface.visible,
        opacity: surface.opacity,
        corners_norm,
        corners_px,
        stage_corners_norm,
        bezier,
        aspect_ratio,
        recommended_tex_size,
        masks: stage_masks(project, surface, false),
        mask_file: format!("masks/{mask_slug}.png"),
    }
}

pub(super) fn surface_corners_vec2(surface: &Surface) -> [Vec2; 4] {
    match &surface.warp {
        WarpKind::Quad(q) => q.corners,
        WarpKind::Bezier(b) => [
            b.evaluate(0.0, 0.0),
            b.evaluate(1.0, 0.0),
            b.evaluate(1.0, 1.0),
            b.evaluate(0.0, 1.0),
        ],
    }
}

/// Computes rectified physical wall-plane aspect ratio and `[width, height]` pixel texture size.
#[must_use]
pub fn rectified_dimensions(corners: [Vec2; 4], out_w: u32, out_h: u32) -> (f32, [u32; 2]) {
    let wf = f64::from(out_w.max(1));
    let hf = f64::from(out_h.max(1));
    let px = corners.map(|c| Vec2::new(c.x * wf, c.y * hf));
    let avg_w = 0.5 * (px[0].distance(px[1]) + px[3].distance(px[2]));
    let avg_h = (0.5 * (px[0].distance(px[3]) + px[1].distance(px[2]))).max(1.0);
    let aspect = (avg_w / avg_h).clamp(0.05, 20.0);
    let long_edge = avg_w
        .max(avg_h)
        .clamp(MIN_RECTIFIED_LONG_EDGE, MAX_RECTIFIED_TEX);
    let (w, h) = if aspect >= 1.0 {
        (long_edge, long_edge / aspect)
    } else {
        (long_edge * aspect, long_edge)
    };
    let even = |v: f64| ((v.round() as u32).max(64) + 1) & !1;
    (aspect as f32, [even(w), even(h)])
}

fn output_stage_rect_map<'a>(
    project: &'a Project,
    stage_kit: &StageKit,
) -> HashMap<&'a str, [f32; 4]> {
    let mut map = HashMap::new();
    let total_w = project
        .outputs
        .iter()
        .map(|o| f64::from(o.width.max(1)))
        .sum::<f64>()
        .max(1.0);
    let max_h = project
        .outputs
        .iter()
        .map(|o| f64::from(o.height.max(1)))
        .fold(1.0, f64::max);
    let mut cursor_x = 0.0;
    for (idx, out) in project.outputs.iter().enumerate() {
        let rect = stage_kit.projectors.get(idx).copied().unwrap_or_else(|| {
            let w = f64::from(out.width.max(1));
            let h = f64::from(out.height.max(1));
            let r = [
                (cursor_x / total_w) as f32,
                0.0,
                (w / total_w) as f32,
                (h / max_h) as f32,
            ];
            cursor_x += w;
            r
        });
        map.insert(out.id.as_str(), rect);
    }
    map
}

fn unique_mask_slug(surface_id: &str, used: &mut BTreeSet<String>) -> String {
    let clean: String = surface_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let base = if clean.is_empty() {
        "surface".to_string()
    } else {
        clean
    };
    if used.insert(base.clone()) {
        return base;
    }
    for n in 2.. {
        let cand = format!("{base}_{n}");
        if used.insert(cand.clone()) {
            return cand;
        }
    }
    base
}

fn blend_mode_name(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "normal",
        BlendMode::Add => "add",
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
    }
}

fn build_film_soundtrack(project: &Project, base_dir: Option<&Path>) -> Option<FilmSoundtrack> {
    let has_tracks = !project.soundtrack.tracks.is_empty();
    let has_cues = !project.cues.is_empty();
    let lyric_markers = collect_lyric_markers(project, base_dir);
    if !has_tracks && !has_cues && lyric_markers.is_empty() {
        return None;
    }
    let segments = project.soundtrack.segments();
    let tracks: Vec<FilmTrack> = segments
        .iter()
        .filter_map(|seg| {
            let t = project.soundtrack.tracks.get(seg.track)?;
            // Projects can arrive from a different OS. Never export a parent directory.
            let filename = t
                .path
                .rsplit(['/', '\\'])
                .next()
                .unwrap_or_default()
                .to_owned();
            Some(FilmTrack {
                filename,
                title: t.label(),
                start_seconds: seg.start,
                duration_seconds: seg.end,
            })
        })
        .collect();
    let score = project.beatmap.score(&project.soundtrack);
    let bpm = score
        .songs
        .iter()
        .find_map(|s| (s.bpm.is_finite() && s.bpm > 0.0).then_some(s.bpm));
    let beats_seconds = collect_beats(&score, project);
    let (sections, cue_markers) = collect_cue_sections(project);
    let mut markers = cue_markers;
    markers.extend(lyric_markers);
    markers.sort_by(|a, b| a.time_seconds.total_cmp(&b.time_seconds));
    let cue_end = sections.last().map_or(0.0, |s| s.end_seconds);
    let total_duration_seconds = project.soundtrack.seconds().max(cue_end);
    Some(FilmSoundtrack {
        tracks,
        total_duration_seconds,
        bpm,
        beats_seconds,
        sections,
        markers,
    })
}

fn collect_beats(score: &lumap_core::autoshow::Score, project: &Project) -> Vec<f64> {
    let mut beats = Vec::new();
    for (idx, song) in score.songs.iter().enumerate() {
        let per_bar = project
            .soundtrack
            .tracks
            .get(idx)
            .and_then(|t| project.beatmap.song(&t.path))
            .map_or(4, lumap_core::beatmap::SongBeat::beats_per_bar);
        for (bi, &bar_start) in song.bars.iter().enumerate() {
            let next_bar = song.bars.get(bi + 1).copied().unwrap_or_else(|| {
                let fallback = if song.bpm > 0.0 {
                    f64::from(per_bar) * 60.0 / song.bpm
                } else {
                    2.0
                };
                bar_start + fallback
            });
            let step = ((next_bar - bar_start) / f64::from(per_bar.max(1))).max(0.05);
            for sub in 0..per_bar {
                let t = bar_start + f64::from(sub) * step;
                if t < song.end {
                    beats.push((t * 1000.0).round() / 1000.0);
                }
            }
        }
    }
    beats
}

fn collect_cue_sections(project: &Project) -> (Vec<FilmSection>, Vec<FilmMarker>) {
    let starts = start_times(&project.cues);
    let mut sections = Vec::new();
    let mut markers = Vec::new();
    for (i, &start) in starts.iter().enumerate() {
        let cue = &project.cues[i];
        let end = starts
            .get(i + 1)
            .copied()
            .unwrap_or_else(|| start + cue.follow_seconds.unwrap_or(4.0).max(0.5));
        let label = if cue.name.trim().is_empty() {
            cue.id.clone()
        } else {
            cue.name.trim().to_string()
        };
        let role = if cue.is_hit() { "hit" } else { "part" }.to_string();
        let kind = if cue.is_hit() { "hit" } else { "cue" }.to_string();
        sections.push(FilmSection {
            id: cue.id.clone(),
            name: label.clone(),
            start_seconds: start,
            end_seconds: end,
            role,
        });
        markers.push(FilmMarker {
            time_seconds: start,
            label,
            kind,
        });
    }
    (sections, markers)
}

fn collect_lyric_markers(project: &Project, base_dir: Option<&Path>) -> Vec<FilmMarker> {
    let mut out = Vec::new();
    for src in &project.sources {
        let SourceKind::Widget(cfg) = &src.kind else {
            continue;
        };
        if cfg.kind != WidgetKind::KineticType {
            continue;
        }
        for line in cfg.text.lines() {
            parse_lrc_line_into(line, &mut out);
        }
        let path_str = cfg.path.trim();
        // A lyric file a show names on a network share is never opened (see
        // `lumap_sources::local_path`): the lyrics written in the show still play.
        if !path_str.is_empty() && lumap_sources::local_path::is_local(path_str) {
            let p = Path::new(path_str);
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(base) = base_dir {
                base.join(p)
            } else {
                p.to_path_buf()
            };
            if let Ok(text) = std::fs::read_to_string(resolved) {
                for line in text.lines() {
                    parse_lrc_line_into(line, &mut out);
                }
            }
        }
    }
    out
}

fn parse_lrc_line_into(line: &str, out: &mut Vec<FilmMarker>) {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') {
        return;
    }
    let Some((tag, rest)) = trimmed[1..].split_once(']') else {
        return;
    };
    let Some((mm, ss)) = tag.split_once(':') else {
        return;
    };
    let (Ok(min), Ok(sec)) = (mm.trim().parse::<f64>(), ss.trim().parse::<f64>()) else {
        return;
    };
    let text = rest.trim();
    if text.is_empty() {
        return;
    }
    out.push(FilmMarker {
        time_seconds: min * 60.0 + sec,
        label: text.to_string(),
        kind: "lyric".to_string(),
    });
}

fn collect_camera_names(
    project: &Project,
    scans: &HashMap<String, &ScanData, impl std::hash::BuildHasher>,
) -> Vec<String> {
    let mut names = BTreeSet::new();
    let push_if_nonempty = |s: &str, set: &mut BTreeSet<String>| {
        let t = s.trim();
        if !t.is_empty() && t.len() >= 3 {
            set.insert(t.to_string());
        }
    };
    push_if_nonempty(&project.camera.device, &mut names);
    push_if_nonempty(&project.camera.draw_device, &mut names);
    for slot in &project.camera.views {
        push_if_nonempty(&slot.name, &mut names);
        push_if_nonempty(&slot.hub_key(), &mut names);
    }
    for src in &project.sources {
        if let SourceKind::Camera { device } = &src.kind {
            push_if_nonempty(device, &mut names);
        }
    }
    for scan in scans.values() {
        push_if_nonempty(&scan.stats.camera, &mut names);
    }
    names.into_iter().collect()
}

fn redact_camera_names(text: &str, camera_names: &[String]) -> String {
    let mut out = text.to_string();
    for name in camera_names {
        if out.contains(name.as_str()) {
            out = out.replace(name.as_str(), "[redacted-camera]");
        }
    }
    out
}
