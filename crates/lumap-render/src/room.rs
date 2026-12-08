//! Room views outside the editor: reads the scans beside a show and gives its
//! [`SourceSet`] what room views need, each scanned projector's share of the camera's picture
//! ([`lumap_vision::room_view::mesh`]) and the edges of the room
//! ([`lumap_vision::room_view::edges`]). The editor does the same from the scans it already
//! holds; `lumap render` and the golden tests use this.

use lumap_core::project::{Project, SourceKind};
use lumap_sources::room_edges::RoomEdgesSource;
use lumap_sources::SourceSet;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::depth::Steps;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// What a room view needs of one projector's scan.
#[derive(Debug, Clone)]
pub struct RoomScan {
    /// Projector pixel to camera pixel.
    pub map: ProjectorMap,
    /// Where the room steps back, in the camera's picture.
    pub steps: Steps,
    /// The camera's view with the projector dark.
    pub black: Gray,
    /// The camera picture's size.
    pub camera: (u32, u32),
}

impl RoomScan {
    /// Builds it from a scan's camera-to-projector map and dark photo.
    pub fn new(corr: &Correspondence, black: Gray) -> Self {
        Self {
            map: corr.invert(),
            steps: lumap_vision::depth::steps(corr),
            black,
            camera: (corr.cam_w, corr.cam_h),
        }
    }

    /// Reads a scan folder (`scan.toml`, `cam2proj.png`, `black.png`). Heavy at full size
    /// (a second or two).
    pub fn load(folder: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(folder.join("scan.toml")).map_err(|e| e.to_string())?;
        let info: toml::Table = text.parse().map_err(|e| format!("scan.toml: {e}"))?;
        let size = info
            .get("projector_size")
            .and_then(toml::Value::as_array)
            .and_then(|a| match a.as_slice() {
                [w, h] => Some((w.as_integer()?, h.as_integer()?)),
                _ => None,
            })
            .and_then(|(w, h)| Some((u32::try_from(w).ok()?, u32::try_from(h).ok()?)))
            .ok_or("scan.toml names no projector size")?;
        let raw = image::open(folder.join("cam2proj.png"))
            .map_err(|e| format!("cam2proj.png: {e}"))?
            .into_rgba16();
        let corr =
            Correspondence::from_rgba16(raw.width(), raw.height(), size.0, size.1, raw.as_raw())
                .ok_or("the scan map does not match its sizes")?;
        let black = image::open(folder.join("black.png"))
            .map_err(|e| format!("black.png: {e}"))?
            .into_luma8();
        let black = Gray {
            width: black.width(),
            height: black.height(),
            data: black.into_raw(),
        };
        Ok(Self::new(&corr, black))
    }
}

/// True when the show has a room view or room edges, so its scans are worth reading.
pub fn wanted(project: &Project) -> bool {
    project.sources.iter().any(|s| {
        matches!(
            s.kind,
            SourceKind::RoomView { .. } | SourceKind::RoomEdges { .. }
        )
    })
}

/// Reads the scan of every output that names one, when the show has room views. Returns the
/// scans by output id, and a warning for each that would not read.
pub fn load_scans(project: &Project, base_dir: &Path) -> (HashMap<String, RoomScan>, Vec<String>) {
    let mut scans = HashMap::new();
    let mut warnings = Vec::new();
    if !wanted(project) {
        return (scans, warnings);
    }
    for o in &project.outputs {
        let Some(folder) = o.scan.as_deref() else {
            continue;
        };
        let folder = lumap_sources::resolve(folder, base_dir);
        match RoomScan::load(&folder) {
            Ok(scan) => {
                scans.insert(o.id.clone(), scan);
            }
            Err(e) => warnings.push(format!(
                "the scan of {:?} in {} did not read: {e}",
                o.id,
                folder.display()
            )),
        }
    }
    (scans, warnings)
}

/// Gives `sources` each scanned output's room-view mesh, and a picture to every room-edges
/// source whose projector was scanned. Returns how many cells each output left out at depth
/// steps, by output id.
pub fn attach<S: std::hash::BuildHasher>(
    project: &Project,
    scans: &HashMap<String, RoomScan, S>,
    sources: &mut SourceSet,
) -> HashMap<String, usize> {
    let mut stepped = HashMap::new();
    for (output, scan) in scans {
        let share =
            lumap_vision::room_view::mesh(&scan.map, &scan.steps, scan.camera.0, scan.camera.1);
        stepped.insert(output.clone(), share.stepped);
        sources.set_room_mesh(output, Some(Arc::new(share.mesh)));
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
        let lines = lumap_vision::room_view::edges(&scan.black);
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
