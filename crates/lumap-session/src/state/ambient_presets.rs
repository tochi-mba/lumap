//! Travel and shape helpers for ambient pieces.

use super::Editor;
use lumap_core::project::{Piece, Project, SourceKind};
use lumap_core::words::count;

impl Editor {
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
                    "ambient track {} failed travel check ({breaks}): [{}] {}",
                    path.display(),
                    first.kind,
                    first.message,
                    breaks = count(breaks.len(), "break")
                ));
            }
        }
        Ok(())
    }
}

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

/// `v` kept inside `lo..=hi`, or `fallback` when it is not a number.
pub(super) fn clean(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi)
    } else {
        fallback
    }
}
