//! Content resolution helper extracted from `ambient::Editor::ambient_put_at`.

use super::Content;
use lumap_core::lamps::LightShape;
use lumap_core::project::{Project, SourceKind, OWN_SOURCE};

/// Resolves `content` into `(source_id, optional_new_source_kind, optional_light_shape)`.
pub(super) fn resolve_content(
    p: &Project,
    id: &str,
    content: Content,
    shape: impl FnOnce() -> Option<f64>,
) -> Result<(String, Option<SourceKind>, Option<LightShape>), String> {
    let own = format!("{OWN_SOURCE}{id}");
    let light = match content {
        Content::Light(s) => Some(s),
        _ => None,
    };
    let (source, made) = match content {
        Content::Source(s) => {
            if p.source(&s).is_none() {
                return Err(format!("no source {s:?}"));
            }
            (s, None)
        }
        Content::Look(name) => {
            let look = lumap_core::looks::find(&name)
                .ok_or_else(|| format!("no look called {name:?}"))?;
            // The same look on the same piece keeps the colour and speed it was given.
            let kind = look.in_place_of(p.source(&own).map(|s| &s.kind));
            (own, Some(kind))
        }
        Content::Kind(SourceKind::DeviceStatus(mut d)) => {
            // A status panel keeps its icons' shape on the place it is put.
            if d.wide <= 0.0 {
                d.wide = shape().unwrap_or(0.0) as f32;
            }
            (own, Some(SourceKind::DeviceStatus(d)))
        }
        Content::Kind(SourceKind::NowPlaying(mut np)) => {
            if np.wide <= 0.0 {
                np.wide = shape().unwrap_or(0.0) as f32;
            }
            (own, Some(SourceKind::NowPlaying(np)))
        }
        Content::Kind(kind) => (own, Some(kind)),
        Content::Light(_) => (own, Some(SourceKind::Solid { color: [1.0; 4] })),
    };
    Ok((source, made, light))
}
