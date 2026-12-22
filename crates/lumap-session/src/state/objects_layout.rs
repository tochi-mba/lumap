//! Surface edge snapping, leveling, projector display placement, and drag-and-drop file ingest.

use super::{source_kind_for, Editor, Selection};
use lumap_core::geom::Vec2;
use lumap_core::project::{Crop, Fit, Output, Source, SourceKind, Surface, TestPattern};
use lumap_core::warp::{Quad, WarpKind};
use lumap_core::words::count;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

impl Editor {
    /// Snaps a quad surface's four sides onto the strongest edges seen in its projector's scan.
    pub fn snap_surface_to_edges(&mut self, id: &str, reach: f64) -> Result<[[f64; 2]; 4], String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let surface = self
            .project
            .surface(id)
            .cloned()
            .ok_or_else(|| format!("No surface {id}."))?;
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or_else(|| format!("{} has no room scan yet.", surface.output))?;
        let corners = crate::scan::surface::snap_surface_to_edges(&scan, &surface, reach)
            .ok_or_else(|| format!("No strong edges found near {id}."))?;
        let quad = Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        };
        let target = id.to_string();
        self.edit(move |p| {
            if let Some(s) = p.surface_mut(&target) {
                s.warp = WarpKind::Quad(quad);
            }
        });
        self.history.name_top(format!("Snap {id} to edges"));
        self.status = format!("Snapped {id} to scanned edges");
        Ok(corners)
    }

    /// Squares a quad surface to real horizontal and vertical on the wall from its projector's scan.
    pub fn make_surface_level(&mut self, id: &str) -> Result<[[f64; 2]; 4], String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let surface = self
            .project
            .surface(id)
            .cloned()
            .ok_or_else(|| format!("No surface {id}."))?;
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or_else(|| format!("{} has no room scan yet.", surface.output))?;
        let corners = crate::scan::surface::level_surface_on_wall(&scan, &surface)
            .ok_or_else(|| format!("Scan cannot level {id} on {}.", surface.output))?;
        let quad = Quad {
            corners: corners.map(|[x, y]| Vec2::new(x, y)),
        };
        let target = id.to_string();
        self.edit(move |p| {
            if let Some(s) = p.surface_mut(&target) {
                s.warp = WarpKind::Quad(quad);
            }
        });
        self.history.name_top(format!("Make {id} level"));
        self.status = format!("Levelled {id} on wall");
        Ok(corners)
    }

    /// Flashes every output's identity for three seconds.
    pub fn identify(&mut self, now: Instant) {
        self.identify_until = Some(now + Duration::from_secs(3));
    }

    /// True while an identify flash is running (and clears it once it has expired).
    pub fn identify_active(&mut self, now: Instant) -> bool {
        match self.identify_until {
            Some(t) if now < t => true,
            Some(_) => {
                self.identify_until = None;
                false
            }
            None => false,
        }
    }

    /// Puts a projector on a display (full size, at the display's origin), or back to a
    /// floating window with `None`.
    pub fn place_output(&mut self, id: &str, monitor: Option<&super::super::MonitorInfo>) {
        let label = format!("Place projector {id}");
        let id = id.to_string();
        let target = monitor.map(|m| {
            (
                lumap_core::project::Placement {
                    monitor: m.name.clone(),
                    x: m.x,
                    y: m.y,
                },
                m.width,
                m.height,
            )
        });
        self.edit_named(label, move |p| {
            if let Some(o) = p.output_mut(&id) {
                match target {
                    Some((placement, w, h)) => {
                        o.placement = Some(placement);
                        o.width = w;
                        o.height = h;
                    }
                    None => o.placement = None,
                }
            }
        });
    }

    /// Puts each projector that is on in show mode but has no connected display onto a free
    /// display, avoiding `editor_monitor` when known (else avoiding display 0).
    pub fn place_on_free_displays_excluding(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        editor_monitor: Option<&str>,
    ) -> usize {
        let unplaced = self.unplaced_projectors(monitors);
        let free: Vec<super::super::MonitorInfo> = self
            .free_displays_excluding(monitors, editor_monitor)
            .into_iter()
            .cloned()
            .collect();
        let mut placed = 0;
        for (id, monitor) in unplaced.iter().zip(free) {
            self.place_output(id, Some(&monitor));
            placed += 1;
        }
        placed
    }

    /// Puts each projector that is on in show mode but has no connected display onto a free
    /// display (see [`Editor::free_displays`]). Returns how many it placed.
    pub fn place_on_free_displays(&mut self, monitors: &[super::super::MonitorInfo]) -> usize {
        self.place_on_free_displays_excluding(monitors, None)
    }

    /// Creates one full-size, placed output per monitor (skipping `editor_monitor`, or display 0
    /// if unknown, when `skip_editor` and more than one display exists), each with a grid surface
    /// in a single undo step.
    pub fn create_outputs_for_monitors_excluding(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        editor_monitor: Option<&str>,
        skip_editor: bool,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        let skip_idx = (skip_editor && monitors.len() > 1).then(|| {
            editor_monitor
                .and_then(|name| monitors.iter().position(|m| m.name == name))
                .unwrap_or(0)
        });
        let chosen: Vec<(String, i32, i32, u32, u32)> = monitors
            .iter()
            .enumerate()
            .filter(|&(i, _)| Some(i) != skip_idx)
            .map(|(_, m)| (m.name.clone(), m.x, m.y, m.width, m.height))
            .collect();
        if chosen.is_empty() {
            return ids;
        }
        let ok = self.edit_named("Set up projectors", |p| {
            if p.sources.is_empty() {
                let kind = SourceKind::TestPattern {
                    pattern: TestPattern::Grid,
                };
                let sid = p.fresh_id(kind.label());
                p.sources.push(Source { id: sid, kind });
            }
            let source = p.sources[0].id.clone();
            for (i, (name, x, y, w, h)) in chosen.into_iter().enumerate() {
                let id = p.fresh_id(&format!("projector-{}", i + 1));
                let surface_id = p.fresh_id(&format!("{id}-surface"));
                p.outputs.push(Output {
                    id: id.clone(),
                    width: w.max(1),
                    height: h.max(1),
                    enabled: true,
                    blend: lumap_core::blend::EdgeBlend::none(),
                    color: lumap_core::project::ColorAdjust::default(),
                    placement: Some(lumap_core::project::Placement {
                        monitor: name,
                        x,
                        y,
                    }),
                    overlay: None,
                    scan: None,
                });
                p.surfaces.push(Surface {
                    id: surface_id,
                    output: id.clone(),
                    source: source.clone(),
                    z: 0,
                    visible: true,
                    opacity: 1.0,
                    level: 1.0,
                    source_quad: None,
                    pins: Vec::new(),
                    blend_mode: lumap_core::project::BlendMode::Normal,
                    crop: Crop::default(),
                    fit: Fit::default(),
                    warp: WarpKind::default(),
                    masks: Vec::new(),
                    locked: false,
                    face_anchor: None,
                    nicknames: Vec::new(),
                    room_edge: None,
                    made_from: None,
                });
                ids.push(id);
            }
        });
        if !ok {
            return Vec::new();
        }
        self.open_outputs.extend(ids.iter().cloned());
        if let Some(first) = ids.first() {
            self.selection = Selection::Output(first.clone());
        }
        ids
    }

    /// Creates one full-size, placed output per monitor (skipping the first when
    /// `skip_primary`), each with a grid surface. Returns the new output ids.
    pub fn create_outputs_for_monitors(
        &mut self,
        monitors: &[super::super::MonitorInfo],
        skip_primary: bool,
    ) -> Vec<String> {
        self.create_outputs_for_monitors_excluding(monitors, None, skip_primary)
    }

    /// Adds sources for dropped or picked files in one atomic undo step. Images become image
    /// sources; a surface is added for each on the selected output (or the first output). Returns
    /// how many were added.
    pub fn add_files(&mut self, paths: &[PathBuf]) -> usize {
        let target = match &self.selection {
            Selection::Output(id) => Some(id.clone()),
            Selection::Surface { id, .. } => self.project.surface(id).map(|s| s.output.clone()),
            Selection::None | Selection::Source(_) => {
                self.project.outputs.first().map(|o| o.id.clone())
            }
        };
        let mut prepared = Vec::new();
        for path in paths {
            let Some(kind) = source_kind_for(path) else {
                self.status = format!("{}: unsupported file type", path.display());
                continue;
            };
            let stem = path
                .file_stem()
                .map_or_else(|| "file".into(), |s| s.to_string_lossy().into_owned());
            let relative = self.relative_path(path);
            let kind = match kind {
                SourceKind::Image { .. } => SourceKind::Image { path: relative },
                SourceKind::Video { playback, .. } => SourceKind::Video {
                    path: relative,
                    playback,
                },
                SourceKind::Sequence { fps, playback, .. } => SourceKind::Sequence {
                    path: relative,
                    fps,
                    playback,
                },
                other => other,
            };
            prepared.push((stem, kind));
        }
        if prepared.is_empty() {
            return 0;
        }
        let added = prepared.len();
        let mut last_sid = None;
        let ok = self.edit_named(format!("Add {files}", files = count(added, "file")), |p| {
            for (stem, kind) in prepared {
                let fit = Fit::for_content(&kind);
                let id = p.fresh_id(&stem);
                p.sources.push(Source {
                    id: id.clone(),
                    kind,
                });
                if let Some(output) = &target {
                    let sid = p.fresh_id(&format!("{id}-surface"));
                    let z = p.next_z_for_output(output);
                    p.surfaces.push(Surface {
                        id: sid.clone(),
                        output: output.clone(),
                        source: id,
                        z,
                        visible: true,
                        opacity: 1.0,
                        level: 1.0,
                        source_quad: None,
                        pins: Vec::new(),
                        blend_mode: lumap_core::project::BlendMode::Normal,
                        crop: Crop::default(),
                        fit,
                        warp: WarpKind::default(),
                        masks: Vec::new(),
                        locked: false,
                        face_anchor: None,
                        nicknames: Vec::new(),
                        room_edge: None,
                        made_from: None,
                    });
                    p.normalize_surface_order(output);
                    last_sid = Some(sid);
                }
            }
        });
        if !ok {
            return 0;
        }
        if let Some(sid) = last_sid {
            self.selection = Selection::Surface {
                id: sid,
                mask: None,
            };
        }
        self.status = format!("Added {added} to the show");
        added
    }

    /// Path to store in the project: relative to the project folder when possible.
    pub fn relative_path(&self, path: &Path) -> String {
        let base = self.base_dir();
        let base = std::fs::canonicalize(&base).unwrap_or(base);
        let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        full.strip_prefix(&base)
            .unwrap_or(&full)
            .to_string_lossy()
            .into_owned()
    }
}
