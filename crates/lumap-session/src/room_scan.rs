//! Room views outside the editor: reads the scans beside a show and hands pre-built meshes
//! and edges through `lumap-render::room::attach`.

use lumap_core::optics::{EdgeImage, ScanMesh};
use lumap_core::project::Project;
use lumap_sources::SourceSet;
use lumap_vision::correspondence::{Correspondence, ProjectorMap};
use lumap_vision::depth::Steps;
use lumap_vision::reach::Reach;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::path::Path;

/// What a room view needs of one projector's scan.
#[derive(Debug, Clone)]
pub struct RoomScan {
    /// Projector pixel to camera pixel.
    pub map: ProjectorMap,
    /// Where the room steps back, in the camera's picture.
    pub steps: Steps,
    /// The camera's view with the projector dark.
    pub black: Gray,
    /// Where the projector's light ends in that view: its rectangle is no edge of the room.
    pub reach: Reach,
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
            reach: Reach::in_photo(corr),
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

    /// Builds the pre-computed [`ScanMesh`] (warp mesh + step count + optional edge image) for
    /// [`lumap_render::room::attach`].
    #[must_use]
    pub fn to_scan_mesh(&self, include_edges: bool) -> ScanMesh {
        let share =
            lumap_vision::room_view::mesh(&self.map, &self.steps, self.camera.0, self.camera.1);
        let edges = include_edges.then(|| {
            let lines = lumap_vision::room_view::room_edges(&self.black, &self.reach);
            EdgeImage {
                width: lines.width,
                height: lines.height,
                data: lines.data,
            }
        });
        ScanMesh {
            mesh: share.mesh,
            stepped: share.stepped,
            edges,
        }
    }
}

/// Reads the scan of every output that names one, when the show has room views or room edges.
/// Returns the scans by output id, and a warning for each that would not read.
pub fn load_scans(project: &Project, base_dir: &Path) -> (HashMap<String, RoomScan>, Vec<String>) {
    let mut scans = HashMap::new();
    let mut warnings = Vec::new();
    if !lumap_render::room::wanted(project) {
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

/// Converts loaded [`RoomScan`]s into [`ScanMesh`]es and attaches them to `sources` via
/// [`lumap_render::room::attach`]. Returns how many cells each output left out at depth steps.
pub fn attach<S: std::hash::BuildHasher>(
    project: &Project,
    scans: &HashMap<String, RoomScan, S>,
    sources: &mut SourceSet,
) -> HashMap<String, usize> {
    let need_edges = project
        .sources
        .iter()
        .any(|s| matches!(s.kind, lumap_core::project::SourceKind::RoomEdges { .. }));
    let meshes: HashMap<String, ScanMesh> = scans
        .iter()
        .map(|(k, scan)| (k.clone(), scan.to_scan_mesh(need_edges)))
        .collect();
    lumap_render::room::attach(project, &meshes, sources)
}
