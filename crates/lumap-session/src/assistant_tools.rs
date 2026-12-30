//! Quick local tools used by the Claude Assistant (`assistant-preflight-see-design`):
//!
//! 1. [`preflight_check`]: fast local scan contrast/trouble/framing verdict before sending a photo.
//! 2. [`snap_named_surface`]: maps a camera-space `(u, v)` hint into projector space via `corr`
//!    (`to_projector`) and snaps to the nearest detected room face in one undo step.
//! 3. [`design_from_prompt`]: turns a plain-English mood/theme prompt into built-in looks across
//!    mapped surfaces plus a 3-cue show (`Intro`, `Peak`, `Calm`).
//! 4. `<show>.assistant/notes.md` persistent per-show notes helpers (`notes_path`, `load_notes`,
//!    `append_note`).

use super::Editor;
use lumap_core::cues::{capture, Cue};
use lumap_core::geom::Vec2;
use lumap_core::looks::{self, Look};
use lumap_core::project::{GeneratorKind, RoomEffect, Source, SourceKind};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::words::count;
use std::path::{Path, PathBuf};

/// Pre-flight photo & scan quality verdict for a projector before calling Claude vision.
#[derive(Debug, Clone, PartialEq)]
pub struct PreflightVerdict {
    /// Target projector id.
    pub projector: String,
    /// True when the scan/camera picture has clear contrast and no fatal blocks.
    pub ok: bool,
    /// Mean white brightness (`0.0..=1.0`).
    pub brightness: f64,
    /// Mean white-minus-black contrast (`0.0..=255.0`).
    pub contrast: f64,
    /// Actionable warnings or blockers detected locally.
    pub issues: Vec<String>,
    /// Concise one-line verdict for the Assistant steps feed.
    pub summary: String,
}

/// Evaluates local scan brightness, contrast, coverage, and trouble regions before photo upload.
#[must_use]
pub fn preflight_check(editor: &Editor, projector: &str) -> PreflightVerdict {
    let target = if projector.trim().is_empty() {
        editor.project.outputs.first().map_or("", |o| o.id.as_str())
    } else {
        projector
    };
    let Some(scan) = editor.scans.get(target) else {
        return PreflightVerdict {
            projector: target.to_string(),
            ok: false,
            brightness: 0.0,
            contrast: 0.0,
            issues: vec![format!("No finished scan loaded for projector {target:?}.")],
            summary: format!("No scan ready for {target}: scan the room first."),
        };
    };

    let white_sum: u64 = scan.white.data.iter().map(|&v| u64::from(v)).sum();
    let n = scan.white.data.len().max(1) as f64;
    let brightness = (white_sum as f64 / n) / 255.0;
    let contrast = scan.stats.mean_contrast;
    let mut issues = Vec::new();
    if contrast < crate::scan::session::story::MIN_GOOD_CONTRAST {
        issues.push(format!(
            "Low projector contrast ({contrast:.1} levels): dim room lights or close curtains."
        ));
    }
    if scan.stats.coverage < crate::scan::session::story::MIN_USABLE_COVERAGE {
        issues.push(format!(
            "Low coverage ({:.0}%): aim camera to capture more of the projected area.",
            scan.stats.coverage * 100.0
        ));
    }
    if !scan.stats.troubles.is_empty() {
        issues.push(format!(
            "{zones} detected in scan ({})",
            scan.stats.troubles[0].kind,
            zones = count(scan.stats.troubles.len(), "trouble zone")
        ));
    }
    let ok = issues.is_empty();
    let summary = if ok {
        format!(
            "{target}: pre-flight green (contrast {contrast:.1}, coverage {:.0}%, {} surfaces).",
            scan.stats.coverage * 100.0,
            scan.found.len()
        )
    } else {
        issues.join(" ")
    };
    PreflightVerdict {
        projector: target.to_string(),
        ok,
        brightness,
        contrast,
        issues,
        summary,
    }
}

/// Maps a normalised camera-space `(cx, cy)` (`0..1`) hint into projector space (`to_projector`)
/// using the scan's correspondence map, snaps to the nearest detected room face when available,
/// and creates a named [`lumap_core::project::Surface`] in one undo step.
pub fn snap_named_surface(
    editor: &mut Editor,
    projector: &str,
    name: &str,
    cam_hint_norm: [f64; 2],
) -> Result<String, String> {
    if !editor.wall_can_be_borrowed() && editor.show_mode {
        return Err("Cannot add surfaces while a live show is running.".into());
    }
    let Some(scan) = editor.scans.get(projector) else {
        return Err(format!("No scan available for projector {projector:?}."));
    };
    let (cw, ch) = (
        f64::from(scan.corr.cam_w.max(1)),
        f64::from(scan.corr.cam_h.max(1)),
    );
    let (pw, ph) = (
        f64::from(scan.corr.proj_w.max(1)),
        f64::from(scan.corr.proj_h.max(1)),
    );
    let cam_px = Vec2::new(
        cam_hint_norm[0].clamp(0.0, 1.0) * (cw - 1.0),
        cam_hint_norm[1].clamp(0.0, 1.0) * (ch - 1.0),
    );
    let proj_px = scan.corr.sample(cam_px).unwrap_or_else(|| {
        Vec2::new(
            cam_hint_norm[0].clamp(0.1, 0.9) * pw,
            cam_hint_norm[1].clamp(0.1, 0.9) * ph,
        )
    });

    // Prefer snapping onto a detected `found` quad/polygon near `proj_px`.
    let norm_center = Vec2::new(
        (proj_px.x / pw).clamp(0.1, 0.9),
        (proj_px.y / ph).clamp(0.1, 0.9),
    );
    let mut snapped_quad = None;
    let mut best_dist = f64::INFINITY;
    for sug in &scan.found {
        if sug.points.len() < 3 {
            continue;
        }
        let cx = sug.points.iter().map(|p| p.x).sum::<f64>() / sug.points.len() as f64;
        let cy = sug.points.iter().map(|p| p.y).sum::<f64>() / sug.points.len() as f64;
        let d = Vec2::new(cx, cy).distance(proj_px);
        if d < best_dist && d < pw.max(ph) * 0.28 {
            best_dist = d;
            if sug.points.len() == 4 {
                snapped_quad = Some([
                    Vec2::new(sug.points[0].x / pw, sug.points[0].y / ph),
                    Vec2::new(sug.points[1].x / pw, sug.points[1].y / ph),
                    Vec2::new(sug.points[2].x / pw, sug.points[2].y / ph),
                    Vec2::new(sug.points[3].x / pw, sug.points[3].y / ph),
                ]);
            }
        }
    }

    let corners = snapped_quad.unwrap_or([
        Vec2::new(
            (norm_center.x - 0.14).clamp(0.0, 1.0),
            (norm_center.y - 0.12).clamp(0.0, 1.0),
        ),
        Vec2::new(
            (norm_center.x + 0.14).clamp(0.0, 1.0),
            (norm_center.y - 0.12).clamp(0.0, 1.0),
        ),
        Vec2::new(
            (norm_center.x + 0.14).clamp(0.0, 1.0),
            (norm_center.y + 0.12).clamp(0.0, 1.0),
        ),
        Vec2::new(
            (norm_center.x - 0.14).clamp(0.0, 1.0),
            (norm_center.y + 0.12).clamp(0.0, 1.0),
        ),
    ]);

    editor
        .add_surface_shaped(
            projector,
            name,
            WarpKind::Quad(Quad { corners }),
            Vec::new(),
        )
        .ok_or_else(|| "Could not create surface in show mode.".to_string())
}

/// Result summary returned by [`design_from_prompt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignSummary {
    /// Theme slug chosen from the prompt.
    pub theme: &'static str,
    /// Number of surfaces assigned looks.
    pub surfaces: usize,
    /// Number of cues generated.
    pub cues: usize,
}

/// Approval preview shown before [`design_from_prompt_with_ledger`] rewrites surfaces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesignPreview {
    /// Prompt text that will be applied if approved.
    pub prompt: String,
    /// Theme slug chosen from the prompt.
    pub theme: &'static str,
    /// Number of surfaces that will be assigned new looks.
    pub surfaces: usize,
    /// Number of cues that will be appended.
    pub cues: usize,
}

fn look_source(name: &str, speed: f32) -> SourceKind {
    looks::find(name).map_or_else(
        || SourceKind::Generator {
            pattern: GeneratorKind::Plasma,
            speed,
            color: [0.5, 0.8, 1.0, 1.0],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        },
        Look::source_kind,
    )
}

/// A mood the designer knows: words that call it up and the looks it uses.
struct Theme {
    name: &'static str,
    words: &'static [&'static str],
    looks: &'static [(&'static str, f32)],
}

const THEMES: &[Theme] = &[
    Theme {
        name: "Ocean Calm",
        words: &[
            "ocean",
            "sea",
            "water",
            "wave",
            "calm",
            "beach",
            "underwater",
            "reef",
            "jelly",
            "aqua",
            "tide",
            "serene",
            "relax",
            "spa",
        ],
        looks: &[("Bioluminescent jelly", 0.7), ("Water caustics", 0.6)],
    },
    Theme {
        name: "Warm Ember",
        words: &[
            "fire", "warm", "sunset", "ember", "flame", "cozy", "cosy", "hearth", "camp", "candle",
            "autumn", "glow", "dinner",
        ],
        looks: &[("Campfire", 0.85), ("Candlelight", 0.5)],
    },
    Theme {
        name: "Winter Drift",
        words: &[
            "snow",
            "winter",
            "frost",
            "ice",
            "icy",
            "christmas",
            "xmas",
            "holiday",
            "cold",
            "blizzard",
            "frozen",
        ],
        looks: &[("Kintsugi moon", 0.6)],
    },
    Theme {
        name: "Neon Pulse",
        words: &[
            "neon", "cyber", "party", "club", "rave", "dance", "disco", "techno", "electric",
            "edm", "dj", "synth",
        ],
        looks: &[("Astrolabe vault", 1.1), ("Neon outline", 1.2)],
    },
    Theme {
        name: "Night Sky",
        words: &[
            "star", "space", "galaxy", "cosmic", "night", "aurora", "northern", "planet", "moon",
            "astro",
        ],
        looks: &[("Starfield", 0.7), ("Northern lights", 0.6)],
    },
    Theme {
        name: "Romance",
        words: &[
            "love",
            "romantic",
            "romance",
            "wedding",
            "anniversary",
            "valentine",
            "heart",
            "date",
            "proposal",
        ],
        looks: &[("Anniversary", 1.0), ("Candlelight", 0.5)],
    },
    Theme {
        name: "Rainy Window",
        words: &[
            "rain",
            "rainy",
            "storm",
            "kyoto",
            "japan",
            "melancholy",
            "moody",
            "drizzle",
        ],
        looks: &[("Kyoto rain window", 0.8), ("Kintsugi moon", 0.6)],
    },
];

const STOP_WORDS: &[&str] = &[
    "with", "that", "this", "from", "into", "make", "some", "show", "wall", "look", "like", "feel",
    "very", "more", "less", "over", "onto", "room", "lumap", "please",
];

fn prompt_words(prompt: &str) -> Vec<String> {
    prompt
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() >= 2)
        .map(str::to_string)
        .collect()
}

/// A prompt word matches a keyword when it is the keyword or a longer form of it
/// (`waves` -> `wave`, `starry` -> `star`).
fn word_hits(words: &[String], keyword: &str) -> bool {
    words
        .iter()
        .any(|w| w == keyword || (keyword.len() >= 3 && w.starts_with(keyword)))
}

/// Catalogue looks the prompt names outright ("put the campfire up"), best first.
fn named_looks(words: &[String]) -> Vec<&'static Look> {
    let mut scored: Vec<(usize, &'static Look)> = looks::LOOKS
        .iter()
        .filter_map(|l| {
            let name_words = prompt_words(l.name);
            let key: Vec<&String> = name_words
                .iter()
                .filter(|w| w.len() >= 3 && !STOP_WORDS.contains(&w.as_str()))
                .collect();
            let all = !key.is_empty() && key.iter().all(|k| word_hits(words, k));
            all.then_some((key.len(), l))
        })
        .collect();
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    scored.into_iter().map(|(_, l)| l).collect()
}

/// Catalogue looks whose blurb shares the most words with the prompt.
fn blurb_looks(words: &[String]) -> Vec<&'static Look> {
    let useful: Vec<&String> = words
        .iter()
        .filter(|w| w.len() >= 4 && !STOP_WORDS.contains(&w.as_str()))
        .collect();
    let mut scored: Vec<(usize, &'static Look)> = looks::LOOKS
        .iter()
        .map(|l| {
            let blurb = prompt_words(l.blurb);
            let n = useful.iter().filter(|u| word_hits(&blurb, u)).count();
            (n, l)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    scored.into_iter().take(2).map(|(_, l)| l).collect()
}

fn pick_theme(prompt: &str, projector: &str) -> (&'static str, Vec<SourceKind>) {
    let words = prompt_words(prompt);
    let best = THEMES
        .iter()
        .map(|t| (t.words.iter().filter(|k| word_hits(&words, k)).count(), t))
        .rev()
        .max_by_key(|(score, _)| *score)
        .filter(|(score, _)| *score > 0)
        .map(|(_, t)| t);
    let named = named_looks(&words);
    let (theme, mut picked): (&'static str, Vec<SourceKind>) = match best {
        Some(t) => (
            t.name,
            t.looks
                .iter()
                .map(|(n, speed)| look_source(n, *speed))
                .collect(),
        ),
        None if !named.is_empty() => ("Your pick", Vec::new()),
        None => {
            // What suits the occasion comes before a word a description happens to share. The
            // light round a door needs a door of its own, which a design does not choose.
            let mut suited = looks::occasions::suited(prompt);
            suited.retain(|l| l.kind != GeneratorKind::SomebodysInThere);
            let blurbs = if suited.is_empty() {
                blurb_looks(&words)
            } else {
                suited.into_iter().take(2).collect()
            };
            if blurbs.is_empty() {
                (
                    "Atmospheric Gallery",
                    vec![
                        look_source("Kintsugi moon", 0.8),
                        look_source("Starfield", 0.7),
                    ],
                )
            } else {
                (
                    "Prompt match",
                    blurbs.iter().map(|l| l.source_kind()).collect(),
                )
            }
        }
    };
    if theme == "Winter Drift" {
        picked.insert(
            0,
            SourceKind::Room {
                projector: projector.into(),
                effect: RoomEffect::Snow,
                color: RoomEffect::Snow.default_color(),
                speed: 0.8,
                text: String::new(),
                tuning: lumap_core::project::RoomTuning::default(),
            },
        );
    }
    // Looks the person named go first.
    for l in named.iter().rev() {
        let kind = l.source_kind();
        if !picked.contains(&kind) {
            picked.insert(0, kind);
        }
    }
    picked.truncate(3);
    (theme, picked)
}

/// Previews what [`design_from_prompt`] would change without touching the show.
pub fn preview_design(editor: &Editor, prompt: &str) -> Result<DesignPreview, String> {
    if !editor.wall_can_be_borrowed() && editor.show_mode {
        return Err("Show is live: cannot redesign surfaces right now.".into());
    }
    if editor.project.surfaces.is_empty() {
        return Err("Map at least one surface before designing from a prompt.".into());
    }
    let default_projector = editor
        .project
        .outputs
        .first()
        .map_or_else(|| "projector-1".to_string(), |o| o.id.clone());
    let (theme, _palette) = pick_theme(prompt, &default_projector);
    Ok(DesignPreview {
        prompt: prompt.trim().to_string(),
        theme,
        surfaces: editor.project.surfaces.len(),
        cues: 3,
    })
}

/// Designs a cohesive look assignment + 3-cue sequence (`Intro`, `Peak`, `Calm`) from `prompt`,
/// appended after any cues the show already has.
pub fn design_from_prompt(editor: &mut Editor, prompt: &str) -> Result<DesignSummary, String> {
    design_from_prompt_inner(editor, prompt, None)
}

/// Same as [`design_from_prompt`], also recording the before/after snapshot in `ledger` so
/// **Undo Co-Pilot changes** takes the design back cleanly.
pub fn design_from_prompt_with_ledger(
    editor: &mut Editor,
    prompt: &str,
    ledger: &mut Vec<super::assistant_bus::AssistantEdit>,
) -> Result<DesignSummary, String> {
    design_from_prompt_inner(editor, prompt, Some(ledger))
}

fn design_from_prompt_inner(
    editor: &mut Editor,
    prompt: &str,
    ledger: Option<&mut Vec<super::assistant_bus::AssistantEdit>>,
) -> Result<DesignSummary, String> {
    if !editor.wall_can_be_borrowed() && editor.show_mode {
        return Err("Show is live: cannot redesign surfaces right now.".into());
    }
    if editor.project.surfaces.is_empty() {
        return Err("Map at least one surface before designing from a prompt.".into());
    }
    let default_projector = editor
        .project
        .outputs
        .first()
        .map_or_else(|| "projector-1".to_string(), |o| o.id.clone());
    let (theme, palette) = pick_theme(prompt, &default_projector);
    let before = std::sync::Arc::new(editor.project.clone());
    let mut created_sources = 0usize;
    let mut surf_count = 0usize;
    let cue_count = 3usize;

    let applied = editor.edit_named(format!("Assistant design: {theme}"), |p| {
        let mut src_ids = Vec::new();
        for kind in palette {
            let sid = p.fresh_id(kind.label());
            p.sources.push(Source {
                id: sid.clone(),
                kind,
            });
            src_ids.push(sid);
            created_sources += 1;
        }
        for (i, surf) in p.surfaces.iter_mut().enumerate() {
            surf.source.clone_from(&src_ids[i % src_ids.len()]);
            surf.fit = lumap_core::project::Fit::default();
            surf.visible = true;
            surf.opacity = 1.0;
            surf_count += 1;
        }
        for o in &mut p.outputs {
            o.overlay = None;
        }
        // The new cues go after the person's own; nothing already cued is lost.
        let master_before = p.master;
        for (idx, (cname, master, fade_s)) in [
            ("Intro", 0.55, 2.5),
            ("Peak", 1.0, 3.0),
            ("Calm", 0.35, 4.0),
        ]
        .iter()
        .enumerate()
        {
            p.master = *master;
            p.cues.push(Cue {
                role: None,
                wait_for_go: false,
                id: p.fresh_id(cname),
                name: (*cname).into(),
                fade_seconds: *fade_s,
                follow_seconds: if idx < 2 { Some(6.0) } else { None },
                values: capture(p),
            });
        }
        p.master = master_before;
    });
    if applied {
        if let Some(ledger) = ledger {
            let after = std::sync::Arc::new(editor.project.clone());
            ledger.push(super::assistant_bus::AssistantEdit {
                label: format!("Design from prompt: {theme}"),
                before,
                after,
            });
        }
    }
    if created_sources > 0 {
        editor.open_new_sources();
        editor.poll_sources(true);
    }
    Ok(DesignSummary {
        theme,
        surfaces: surf_count,
        cues: cue_count,
    })
}

/// Resolves `<show>.assistant/notes.md` beside `project_path` (`None` when unsaved).
#[must_use]
pub fn notes_path(project_path: Option<&Path>) -> Option<PathBuf> {
    let p = project_path?;
    let stem = p.file_stem()?.to_string_lossy();
    let dir = p.parent().unwrap_or_else(|| Path::new("."));
    Some(dir.join(format!("{stem}.assistant")).join("notes.md"))
}

/// Loads saved `<show>.assistant/notes.md` text (empty string when absent or oversized).
#[must_use]
pub fn load_notes(project_path: Option<&Path>) -> String {
    let Some(path) = notes_path(project_path) else {
        return String::new();
    };
    crate::assistant_notes::read_bounded_text(&path).unwrap_or_default()
}

/// Appends one note line to `<show>.assistant/notes.md` and returns the written file path.
pub fn append_note(project_path: Option<&Path>, note: &str) -> Result<PathBuf, String> {
    let trimmed = note.trim();
    if trimmed.is_empty() {
        return Err("Note must not be empty.".into());
    }
    let path = notes_path(project_path)
        .ok_or_else(|| "Save the show first so notes can be stored beside it.".to_string())?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create assistant dir: {e}"))?;
    }
    let mut existing = std::fs::read_to_string(&path).unwrap_or_default();
    if !existing.is_empty() && !existing.ends_with('\n') {
        existing.push('\n');
    }
    existing.push_str("- ");
    existing.push_str(trimmed);
    existing.push('\n');
    std::fs::write(&path, existing).map_err(|e| format!("write notes: {e}"))?;
    Ok(path)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scan::ScanData;
    use lumap_core::geom::Homography;
    use lumap_core::project::demo_project;
    use lumap_vision::{correspondence::Correspondence, graycode::ScanStats, Gray, Rgba};

    #[test]
    fn an_occasion_with_no_theme_gets_looks_that_suit_it() {
        let (_, picked) = pick_theme("something for halloween", "left");
        assert_eq!(
            picked[0],
            looks::find("Under the wallpaper").unwrap().source_kind()
        );
        assert_eq!(
            picked[1],
            looks::find("Nocturnal alley").unwrap().source_kind()
        );
        let (theme, _) = pick_theme("christmas", "left");
        assert_eq!(theme, "Winter Drift", "a theme of its own goes first");
    }

    #[test]
    fn preflight_snap_design_and_show_notes_all_work_end_to_end() {
        let dir = tempfile::tempdir().unwrap();
        let show_file = dir.path().join("living-room.lumap.toml");
        let mut editor = Editor::new(demo_project(), Some(show_file.clone()));

        // Missing scan preflight reports clear guidance.
        let v_missing = preflight_check(&editor, "left");
        assert!(!v_missing.ok);

        // Install synthetic flat-wall scan on "left".
        let (cw, ch, pw, ph) = (80u32, 45u32, 320.0_f64, 180.0_f64);
        let h = Homography::from_points(
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(80.0, 0.0),
                Vec2::new(80.0, 45.0),
                Vec2::new(0.0, 45.0),
            ],
            [
                Vec2::new(0.0, 0.0),
                Vec2::new(pw, 0.0),
                Vec2::new(pw, ph),
                Vec2::new(0.0, ph),
            ],
        )
        .unwrap();
        let proj: Vec<[f32; 2]> = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| Vec2::new(f64::from(x), f64::from(y))))
            .map(|c| h.map(c).map_or([0.0, 0.0], |p| [p.x as f32, p.y as f32]))
            .collect();
        let scan = ScanData::build(
            "left",
            dir.path().join("left"),
            "cam",
            Correspondence {
                cam_w: cw,
                cam_h: ch,
                proj_w: pw as u32,
                proj_h: ph as u32,
                confidence: vec![255; proj.len()],
                band: Vec::new(),
                proj,
            },
            Gray::from_fn(cw, ch, |_, _| 200),
            Gray::from_fn(cw, ch, |_, _| 20),
            &Rgba::from_gray(&Gray::from_fn(cw, ch, |_, _| 180)),
            &ScanStats {
                valid_fraction: 0.95,
                mean_contrast: 120.0,
                ..Default::default()
            },
        );
        editor.scans.put(scan);

        let v_ok = preflight_check(&editor, "left");
        assert!(v_ok.ok, "expected green preflight: {v_ok:?}");

        let sid = snap_named_surface(&mut editor, "left", "poster", [0.5, 0.5]).unwrap();
        assert!(editor.project.surface(&sid).is_some());

        editor.store_cue("Mine", 1.0);
        let designed = design_from_prompt(&mut editor, "calm ocean evening").unwrap();
        assert_eq!(designed.theme, "Ocean Calm");
        assert!(designed.surfaces >= 1);
        assert_eq!(editor.project.cues.len(), 4, "the person's cue is kept");
        assert_eq!(editor.project.cues[0].name, "Mine");

        let note_file = append_note(Some(&show_file), "Doorway wall needs warm tint").unwrap();
        assert!(note_file.exists());
        assert!(load_notes(Some(&show_file)).contains("Doorway wall needs warm tint"));
    }
}
