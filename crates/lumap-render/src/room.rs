//! Room views outside the editor: gives a [`SourceSet`] pre-built room-view meshes and
//! detected room edges supplied by `lumap-session` / `lumap-vision`.

use lumap_core::optics::ScanMesh;
use lumap_core::project::{Project, SourceKind};
use lumap_sources::room_edges::RoomEdgesSource;
use lumap_sources::SourceSet;
use std::collections::HashMap;
use std::sync::Arc;

/// True when the show has a room view or room edges, so its scans are worth reading.
pub fn wanted(project: &Project) -> bool {
    project.sources.iter().any(|s| {
        matches!(
            s.kind,
            SourceKind::RoomView { .. } | SourceKind::RoomEdges { .. }
        )
    })
}

/// Gives `sources` each scanned output's pre-built room-view mesh, and a picture to every
/// room-edges source whose projector was scanned. Returns how many cells each output left out
/// at depth steps, by output id.
pub fn attach<S: std::hash::BuildHasher>(
    project: &Project,
    scans: &HashMap<String, ScanMesh, S>,
    sources: &mut SourceSet,
) -> HashMap<String, usize> {
    let mut stepped = HashMap::new();
    for (output, scan) in scans {
        stepped.insert(output.clone(), scan.stepped);
        sources.set_room_mesh(output, Some(Arc::new(scan.mesh.clone())));
    }
    for s in &project.sources {
        let SourceKind::RoomEdges {
            projector,
            color,
            speed,
        } = &s.kind
        else {
            continue;
        };
        let Some(scan) = scans.get(projector) else {
            continue;
        };
        let Some(lines) = &scan.edges else {
            continue;
        };
        sources.insert(
            s.id.clone(),
            Box::new(RoomEdgesSource::new(
                lines.width,
                lines.height,
                &lines.data,
                *color,
                *speed,
            )),
        );
    }
    stepped
}
