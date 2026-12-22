//! Surface edge snapping, leveling, projector display placement, and what a file becomes in a show.

use super::{source_kind_for, Editor, Selection};
use crate::scan::surface::EdgeSnap;
use lumap_core::geom::Vec2;
use lumap_core::project::{Crop, Fit, Output, Project, Source, SourceKind, Surface, TestPattern};
use lumap_core::warp::{Quad, WarpKind};
use std::path::Path;
use std::time::{Duration, Instant};

/// What the last *Snap to edges* did, for the surface's card.
pub(super) struct LastSnap {
    surface: String,
    /// The shape it left, how many undo steps there were and how many were ever recorded (a
    /// full history keeps the first count, an emptied one the second): once any of them
    /// changes the words are old.
    warp: WarpKind,
    steps: usize,
    recorded: u64,
    words: String,
}

impl Editor {
    /// What [`Editor::snap_surface_to_edges`] would do to surface `id` now, with nothing
    /// changed; an error with the reason when the surface cannot be snapped at all.
    pub fn foresee_snap(&self, id: &str, reach: Option<f64>) -> Result<EdgeSnap, String> {
        if self.show_mode {
            return Err("Leave show mode to change the surfaces.".into());
        }
        let surface = self
            .project
            .surface(id)
            .ok_or_else(|| format!("No surface {id}."))?;
        if surface.locked {
            return Err(format!("{id} is locked. Unlock it to snap it to edges."));
        }
        if matches!(surface.warp, WarpKind::Bezier(_)) {
            return Err(format!(
                "{id} is curved: only four-corner surfaces snap to edges."
            ));
        }
        if self.draws_the_room(surface) {
            return Err(format!(
                "{id} draws the whole room, so its corners do nothing."
            ));
        }
        let scan = self
            .scans
            .get(&surface.output)
            .ok_or_else(|| format!("{} has no room scan yet.", surface.output))?;
        crate::scan::surface::snap_surface_to_edges(&scan, surface, reach)
            .ok_or_else(|| format!("The scan of {} cannot place {id}.", surface.output))
    }

    /// What the last *Snap to edges* did to surface `id`, until the surface or the show is
    /// changed again.
    #[must_use]
    pub fn snapped_words(&self, id: &str) -> Option<&str> {
        let last = self.last_snap.as_ref().filter(|l| l.surface == id)?;
        let still = self.history.undo_len() == last.steps
            && self.history.recorded() == last.recorded
            && self
                .project
                .surface(id)
                .is_some_and(|s| s.warp == last.warp);
        still.then_some(last.words.as_str())
    }

    /// Puts each side of a four-corner surface on the edge its projector's scan shows for it,
    /// as one undo step, and says which sides it left alone and why. A surface that is on its
    /// edges already is good news and changes nothing; one where the scan tells of no side is
    /// an error with the reason. `reach` is in camera pixels; without one it is as far as a
    /// hand slips.
    pub fn snap_surface_to_edges(
        &mut self,
        id: &str,
        reach: Option<f64>,
    ) -> Result<EdgeSnap, String> {
        let snap = self.foresee_snap(id, reach)?;
        if !snap.tells() {
            return Err(format!("{id}: {}", snap.words()));
        }
        if snap.moved() > 0 {
            let quad = Quad {
                corners: snap.corners.map(|[x, y]| Vec2::new(x, y)),
            };
            let target = id.to_string();
            self.edit_named(format!("Snap {id} to edges"), move |p| {
                if let Some(s) = p.surface_mut(&target) {
                    s.warp = WarpKind::Quad(quad);
                }
            });
        }
        self.last_snap = self.project.surface(id).map(|s| LastSnap {
            surface: id.to_string(),
            warp: s.warp.clone(),
            steps: self.history.undo_len(),
            recorded: self.history.recorded(),
            words: snap.words(),
        });
        self.status = format!("{id}: {}", snap.words());
        Ok(snap)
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
                // The display it was on is behind it: what is remembered of that one goes.
                o.display = None;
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
            .filter(|(_, m)| !self.screens.displays.is_virtual(&m.name))
            .map(|(_, m)| (m.name.clone(), m.x, m.y, m.width, m.height))
            .collect();
        if chosen.is_empty() {
            self.status = "There is no display for a projector. Plug one in and set Windows to \
                           Extend (Win+P)."
                .into();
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
                    display: None,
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
                    guessed: None,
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

    /// The name and the content of a file or folder of frames, with its path as the show keeps
    /// it; `None` for a kind of file lumap does not show.
    pub(super) fn content_of(&self, path: &Path) -> Option<(String, SourceKind)> {
        let mut kind = source_kind_for(path)?;
        if let SourceKind::Image { path: kept }
        | SourceKind::Video { path: kept, .. }
        | SourceKind::Sequence { path: kept, .. } = &mut kind
        {
            *kept = self.relative_path(path);
        }
        let stem = path
            .file_stem()
            .map_or_else(|| "file".into(), |s| s.to_string_lossy().into_owned());
        Some((stem, kind))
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

/// Adds a surface of the shape `warp` that shows source `id` to `output`, over the others there,
/// and returns its id.
pub(super) fn surface_for(p: &mut Project, id: &str, output: &str, warp: WarpKind) -> String {
    let fit = p
        .source(id)
        .map_or_else(Fit::default, |s| Fit::for_content(&s.kind));
    let sid = p.fresh_id(&format!("{id}-surface"));
    let z = p.next_z_for_output(output);
    p.surfaces.push(Surface {
        id: sid.clone(),
        output: output.to_string(),
        source: id.to_string(),
        z,
        visible: true,
        opacity: 1.0,
        level: 1.0,
        source_quad: None,
        pins: Vec::new(),
        blend_mode: lumap_core::project::BlendMode::Normal,
        crop: Crop::default(),
        fit,
        warp,
        masks: Vec::new(),
        locked: false,
        face_anchor: None,
        nicknames: Vec::new(),
        room_edge: None,
        made_from: None,
        guessed: None,
    });
    p.normalize_surface_order(output);
    sid
}
