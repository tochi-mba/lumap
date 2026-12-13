//! One-click Ambient Room Presets and travel/scale safety helpers.

use super::Editor;
use lumap_core::project::{
    BlendMode, DeviceStatus, NowPlaying, Piece, Project, Source, SourceKind, OWN_SOURCE,
};

impl Editor {
    /// Applies one of the 1-click Ambient Room Presets (creating a projector and surface if empty),
    /// exits Game Mode, switches between-shows Ambient on, and shows it live immediately in one
    /// atomic undo step.
    #[allow(clippy::too_many_lines)]
    pub fn apply_ambient_preset(&mut self, preset: AmbientPreset) -> bool {
        if self.show_mode {
            return false;
        }
        self.exit_game_mode_for_content(preset.label());
        let ok = self.edit_named(format!("Apply {} preset", preset.label()), |p| {
            if p.outputs.is_empty() {
                let oid = p.fresh_id("output");
                p.outputs.push(lumap_core::project::Output {
                    id: oid,
                    width: 1920,
                    height: 1080,
                    enabled: true,
                    blend: lumap_core::blend::EdgeBlend::none(),
                    color: lumap_core::project::ColorAdjust::default(),
                    placement: None,
                    overlay: None,
                    scan: None,
                });
            }
            if p.surfaces.is_empty() {
                if let Some(first_out) = p.outputs.first().map(|o| o.id.clone()) {
                    if p.sources.is_empty() {
                        let grid = SourceKind::TestPattern {
                            pattern: lumap_core::project::TestPattern::Grid,
                        };
                        let grid_id = p.fresh_id(grid.label());
                        p.sources.push(Source {
                            id: grid_id,
                            kind: grid,
                        });
                    }
                    if let Some(src_id) = p.sources.first().map(|s| s.id.clone()) {
                        let sid = p.fresh_id("surface");
                        p.surfaces.push(lumap_core::project::Surface {
                            id: sid,
                            output: first_out,
                            source: src_id,
                            z: 0,
                            visible: true,
                            opacity: 1.0,
                            level: 1.0,
                            source_quad: None,
                            pins: Vec::new(),
                            blend_mode: BlendMode::Normal,
                            crop: lumap_core::project::Crop::default(),
                            warp: lumap_core::warp::WarpKind::default(),
                            masks: Vec::new(),
                            locked: false,
                            face_anchor: None,
                        });
                    }
                }
            }
            let sids: Vec<String> = p.surfaces.iter().map(|s| s.id.clone()).collect();
            if sids.is_empty() {
                return;
            }
            let primary = sids[0].clone();
            let secondary = sids.get(1).unwrap_or(&primary).clone();
            let tertiary = sids.get(2).unwrap_or(&secondary).clone();

            let clock_kind = |face| SourceKind::Clock {
                face,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                wide: false,
            };
            let add_piece = |proj: &mut Project,
                             id: &str,
                             surface: &str,
                             kind: SourceKind,
                             backdrop: bool,
                             opacity: f64| {
                let src_id = format!("{OWN_SOURCE}{id}");
                proj.sources.retain(|s| s.id != src_id);
                proj.sources.push(Source {
                    id: src_id.clone(),
                    kind,
                });
                proj.ambient.put(Piece {
                    opacity,
                    blend_mode: if surface == primary && backdrop {
                        BlendMode::Normal
                    } else {
                        BlendMode::Screen
                    },
                    visible: true,
                    backdrop,
                    ..Piece::new(id, surface, &src_id)
                });
            };

            p.ambient.pieces.clear();
            p.ambient.enabled = true;
            p.ambient.adapt_to_room_light = true;
            match preset {
                AmbientPreset::WarmRoom => {
                    let warm = lumap_core::looks::find("Candlelight").map_or(
                        SourceKind::Solid {
                            color: [1.0, 0.65, 0.25, 1.0],
                        },
                        lumap_core::looks::Look::source_kind,
                    );
                    add_piece(p, "preset-warm-look", &primary, warm, true, 0.9);
                    add_piece(
                        p,
                        "preset-warm-clock",
                        &secondary,
                        clock_kind(lumap_core::project::ClockFace::Analog),
                        false,
                        1.0,
                    );
                    p.ambient.level = 0.85;
                    if let Some((rgb, on, off)) =
                        lumap_core::haptics::LightbarConfig::parse_spec("warm")
                    {
                        p.game.lightbar.rgb = rgb;
                        p.game.lightbar.flash_on = on;
                        p.game.lightbar.flash_off = off;
                    }
                }
                AmbientPreset::DeskFocus => {
                    add_piece(
                        p,
                        "preset-focus-clock",
                        &primary,
                        clock_kind(lumap_core::project::ClockFace::Digital),
                        false,
                        1.0,
                    );
                    add_piece(
                        p,
                        "preset-focus-music",
                        &secondary,
                        SourceKind::NowPlaying(NowPlaying::default()),
                        false,
                        1.0,
                    );
                    add_piece(
                        p,
                        "preset-focus-status",
                        &tertiary,
                        SourceKind::DeviceStatus(DeviceStatus::default()),
                        false,
                        0.95,
                    );
                    p.ambient.level = 0.9;
                }
                AmbientPreset::CalmNight => {
                    let night = lumap_core::looks::find("Starfield").map_or(
                        SourceKind::Solid {
                            color: [0.08, 0.06, 0.18, 1.0],
                        },
                        lumap_core::looks::Look::source_kind,
                    );
                    add_piece(p, "preset-night-look", &primary, night, true, 0.8);
                    add_piece(
                        p,
                        "preset-night-clock",
                        &secondary,
                        clock_kind(lumap_core::project::ClockFace::Orbit),
                        false,
                        0.9,
                    );
                    p.ambient.level = 0.55;
                    if let Some((rgb, on, off)) =
                        lumap_core::haptics::LightbarConfig::parse_spec("#a855f7")
                    {
                        p.game.lightbar.rgb = rgb;
                        p.game.lightbar.flash_on = on;
                        p.game.lightbar.flash_off = off;
                    }
                }
            }
        });
        if !ok || self.project.surfaces.is_empty() {
            return false;
        }
        crate::lab::lint::refresh_all_ambient(self);
        self.ambient_show(true);
        self.invalidate_frame_scenes();
        self.status = format!("Ambient preset \"{}\" is live on the wall", preset.label());
        true
    }

    pub(super) fn check_ambient_piece_travel(
        &self,
        piece: &Piece,
        source_kind: Option<&SourceKind>,
    ) -> Result<(), String> {
        use lumap_core::project::ambient_sound::{check_track_travel, TrackPoint};
        let base = self.base_dir();
        let (w, h) = self
            .project
            .surface(&piece.surface)
            .and_then(|s| self.project.output(&s.output))
            .map_or((1920.0, 1080.0), |o| {
                (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
            });

        let mut checks: Vec<(std::path::PathBuf, bool)> = Vec::new();
        if let Some(track) = piece.sound.as_ref().and_then(|s| s.track.as_ref()) {
            checks.push((
                lumap_sources::resolve(&track.to_string_lossy(), &base),
                true,
            ));
        }
        let media_path = match source_kind {
            Some(SourceKind::Video { path, .. } | SourceKind::Sequence { path, .. }) => Some(path),
            _ => None,
        };
        if let Some(rel) = media_path {
            let resolved = lumap_sources::resolve(rel, &base);
            if let Some(stem) = resolved.file_stem().and_then(|s| s.to_str()) {
                checks.push((resolved.with_file_name(format!("{stem}.track.json")), false));
            }
            if let Some(parent) = resolved.parent() {
                checks.push((parent.join("track.json"), false));
            }
        }

        let mut seen_paths = std::collections::HashSet::new();
        for (path, explicit) in checks {
            if !seen_paths.insert(path.clone()) {
                continue;
            }
            if !path.is_file() {
                if explicit {
                    return Err(format!("missing ambient track file: {}", path.display()));
                }
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("cannot read track {}: {e}", path.display()))?;
            let track: Vec<TrackPoint> = serde_json::from_str(&text)
                .map_err(|e| format!("invalid track JSON {}: {e}", path.display()))?;
            let breaks = check_track_travel(&track, w, h);
            if !breaks.is_empty() {
                let first = &breaks[0];
                return Err(format!(
                    "ambient track {} failed travel check ({} break(s)): [{}] {}",
                    path.display(),
                    breaks.len(),
                    first.kind,
                    first.message
                ));
            }
        }
        Ok(())
    }
}

/// One-click curated Ambient Room Presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientPreset {
    /// Warm candlelight backdrop paired with an analog clock and warm lamp glow.
    WarmRoom,
    /// Clean productivity wall with digital clock, Now Playing, and device status.
    DeskFocus,
    /// Low-glare night starfield + orbit clock + soft violet lamp.
    CalmNight,
}

impl AmbientPreset {
    /// Human-readable button label for this preset.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmRoom => "Warm room",
            Self::DeskFocus => "Desk focus",
            Self::CalmNight => "Calm night",
        }
    }
}

/// `v` kept inside `lo..=hi`, or `fallback` when it is not a number.
/// How many times as wide as tall a surface stands on its projector: the mean of its top and
/// bottom over the mean of its sides, in the projector's pixels, clamped to `0.1..=20.0`.
/// `None` for a surface with no size.
pub fn shape_of(p: &Project, surface: &str) -> Option<f64> {
    let s = p.surface(surface)?;
    let o = p.output(&s.output)?;
    let (w, h) = (f64::from(o.width), f64::from(o.height));
    let span = |a: lumap_core::geom::Vec2, b: lumap_core::geom::Vec2| {
        ((b.x - a.x) * w).hypot((b.y - a.y) * h)
    };
    let (across, down) = match &s.warp {
        lumap_core::warp::WarpKind::Quad(q) => (
            f64::midpoint(
                span(q.corners[0], q.corners[1]),
                span(q.corners[3], q.corners[2]),
            ),
            f64::midpoint(
                span(q.corners[0], q.corners[3]),
                span(q.corners[1], q.corners[2]),
            ),
        ),
        lumap_core::warp::WarpKind::Bezier(b) => (
            f64::midpoint(
                span(b.evaluate(0.0, 0.0), b.evaluate(1.0, 0.0)),
                span(b.evaluate(0.0, 1.0), b.evaluate(1.0, 1.0)),
            ),
            f64::midpoint(
                span(b.evaluate(0.0, 0.0), b.evaluate(0.0, 1.0)),
                span(b.evaluate(1.0, 0.0), b.evaluate(1.0, 1.0)),
            ),
        ),
    };
    (across > 0.0 && down > 0.0)
        .then(|| across / down)
        .filter(|r| r.is_finite())
        .map(|r| r.clamp(0.1, 20.0))
}

pub(super) fn clean(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}
