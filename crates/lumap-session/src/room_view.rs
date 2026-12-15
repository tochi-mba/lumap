//! Designing on the room as the camera sees it, in the editor.
//!
//! A `room_view` source lays its content over the camera's picture of the room; each scanned
//! projector shows its share through its scan (`lumap_vision::room_view`). This keeps the
//! show's sources fed: each scanned output's mesh, rebuilt when its scan changes, and a picture
//! for every `room_edges` source once its projector's scan is in. [`lay_over_room`] puts a
//! piece of content over the whole room in one step.

use super::scan::ScanData;
use super::Editor;
use lumap_core::project::{BlendMode, CameraRole, Crop, Source, SourceKind, Surface};
use lumap_core::warp::WarpKind;
use lumap_sources::room_edges::RoomEdgesSource;
use lumap_sources::StaticSource;
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::Gray;
use std::collections::HashMap;
use std::sync::Arc;

/// Picks the `AudienceView` auxiliary scan when present ("Looks right from here"), falling back
/// to the Main camera's map so whole-room content lines up perfectly from the audience camera spot.
#[must_use]
pub fn preferred_room_view(
    scan: &ScanData,
) -> (
    &ProjectorMap,
    lumap_vision::depth::Steps,
    u32,
    u32,
    Option<&str>,
) {
    let mut audience: Vec<(&String, &super::scan::multicam::AuxScanView)> = scan
        .views
        .iter()
        .filter(|(_, v)| v.role == CameraRole::AudienceView)
        .collect();
    audience.sort_by(|a, b| a.0.cmp(b.0));
    if let Some((id, aux)) = audience.into_iter().next() {
        return (
            &aux.map,
            lumap_vision::depth::steps(&aux.corr),
            aux.corr.cam_w,
            aux.corr.cam_h,
            Some(id.as_str()),
        );
    }
    (
        &scan.map,
        scan.steps.clone(),
        scan.corr.cam_w,
        scan.corr.cam_h,
        None,
    )
}

/// Resolves the preferred camera view for a room scan, honoring any linked `Project::viewpoints`
/// camera slot before falling back to [`preferred_room_view`].
#[must_use]
pub fn preferred_room_view_for<'a>(
    scan: &'a ScanData,
    viewpoints: &[lumap_core::illusion::IllusionViewpoint],
) -> (
    &'a ProjectorMap,
    lumap_vision::depth::Steps,
    u32,
    u32,
    Option<&'a str>,
) {
    for vp in viewpoints {
        if let Some(cam_id) = &vp.camera_id {
            if let Some((id, aux)) = scan.views.get_key_value(cam_id) {
                return (
                    &aux.map,
                    lumap_vision::depth::steps(&aux.corr),
                    aux.corr.cam_w,
                    aux.corr.cam_h,
                    Some(id.as_str()),
                );
            }
        }
    }
    preferred_room_view(scan)
}

/// Returns `(camera_id, white_photo)` for the active Audience camera view when present (used by the
/// editor preview and phone remote).
#[must_use]
pub fn audience_preview_photo(scan: &ScanData) -> Option<(&str, &Gray)> {
    let mut audience: Vec<(&String, &super::scan::multicam::AuxScanView)> = scan
        .views
        .iter()
        .filter(|(_, v)| v.role == CameraRole::AudienceView)
        .collect();
    audience.sort_by(|a, b| a.0.cmp(b.0));
    audience
        .into_iter()
        .next()
        .map(|(id, aux)| (id.as_str(), &aux.white))
}

/// A source handed to the editor's sources with a token: while the show's sources keep it,
/// the token's count says so.
struct Held {
    inner: Box<dyn lumap_sources::FrameSource>,
    _alive: Arc<()>,
}

impl lumap_sources::FrameSource for Held {
    fn frame(&mut self, t: f64) -> Option<Arc<lumap_sources::Frame>> {
        self.inner.frame(t)
    }
    fn is_live(&self) -> bool {
        self.inner.is_live()
    }
    fn rests(&self) -> bool {
        self.inner.rests()
    }
    fn rest(&mut self, t: f64) {
        self.inner.rest(t);
    }
    fn set_playback(&mut self, playback: &lumap_core::project::Playback) {
        self.inner.set_playback(playback);
    }
    fn configure(&mut self, kind: &SourceKind) {
        self.inner.configure(kind);
    }
}

/// What has been handed to the editor's sources, so it is only done again when a scan or the
/// sources change.
#[derive(Default)]
pub struct RoomViews {
    /// The sources these were handed to.
    epoch: Option<u64>,
    /// By output: the scan its mesh was built from, and how many cells it drew and left out
    /// at depth steps.
    meshes: HashMap<String, (Arc<ScanData>, usize, usize)>,
    /// By room-edges source: the projector and scan its picture came from, and a token its
    /// live source holds, so a source the show's sources were gone through without touching
    /// is known to be still there.
    edges: HashMap<String, (String, Arc<ScanData>, Arc<()>)>,
    /// The edges found in each projector's scan.
    found: HashMap<String, (Arc<ScanData>, Arc<Gray>)>,
}

impl RoomViews {
    /// Hands the editor's sources what its room views need now.
    pub fn sync(&mut self, editor: &mut Editor) {
        if self.epoch != Some(editor.sources_epoch) {
            self.meshes.clear();
            // A room-edges source that came through untouched still draws (it holds its
            // token) and keeps going; one that was opened again is attached anew below.
            self.edges
                .retain(|_, (_, _, alive)| Arc::strong_count(alive) > 1);
            self.epoch = Some(editor.sources_epoch);
        }
        let any_view = editor
            .project
            .sources
            .iter()
            .any(|s| matches!(s.kind, SourceKind::RoomView { .. }));
        let outputs: Vec<String> = editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.clone())
            .collect();
        for output in &outputs {
            let scan = editor.scans.get(output).filter(|_| any_view);
            let current = self.meshes.get(output).map(|m| &m.0);
            match scan {
                Some(scan) if current.is_none_or(|c| !Arc::ptr_eq(c, &scan)) => {
                    let (map, steps, cw, ch, _) =
                        preferred_room_view_for(&scan, &editor.project.viewpoints);
                    let share = lumap_vision::room_view::mesh(map, &steps, cw, ch);
                    editor
                        .sources
                        .set_room_mesh(output, Some(Arc::new(share.mesh)));
                    self.meshes
                        .insert(output.clone(), (scan, share.cells, share.stepped));
                }
                Some(_) => {}
                None => {
                    if self.meshes.remove(output).is_some()
                        || editor.sources.room_mesh(output).is_some()
                    {
                        editor.sources.set_room_mesh(output, None);
                    }
                }
            }
        }
        self.meshes.retain(|o, _| outputs.contains(o));
        let wanted: Vec<(String, String, [f32; 4], f32)> = editor
            .project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::RoomEdges {
                    projector,
                    color,
                    speed,
                } => Some((s.id.clone(), projector.clone(), *color, *speed)),
                _ => None,
            })
            .collect();
        self.edges.retain(|id, _| wanted.iter().any(|w| &w.0 == id));
        for (id, projector, color, speed) in wanted {
            let scan = editor.scans.get(&projector);
            let had = self.edges.get(&id).is_some_and(|(p, s, _)| {
                *p == projector && scan.as_ref().is_some_and(|n| Arc::ptr_eq(s, n))
            });
            if had {
                continue;
            }
            let Some(scan) = scan else {
                if self.edges.remove(&id).is_some() {
                    editor.sources.insert(
                        id,
                        Box::new(StaticSource(Arc::new(lumap_sources::Frame::solid(
                            16,
                            16,
                            [0, 0, 0, 0],
                        )))),
                    );
                }
                continue;
            };
            let lines = self.lines(&projector, &scan);
            let alive = Arc::new(());
            editor.sources.insert(
                id.clone(),
                Box::new(Held {
                    inner: Box::new(RoomEdgesSource::new(
                        lines.width,
                        lines.height,
                        &lines.data,
                        color,
                        speed,
                    )),
                    _alive: Arc::clone(&alive),
                }),
            );
            self.edges.insert(id, (projector, scan, alive));
        }
        self.found
            .retain(|p, _| self.edges.values().any(|(q, _, _)| q == p));
    }

    /// The edges in a projector's scan, found once per scan.
    fn lines(&mut self, projector: &str, scan: &Arc<ScanData>) -> Arc<Gray> {
        if let Some((s, g)) = self.found.get(projector) {
            if Arc::ptr_eq(s, scan) {
                return Arc::clone(g);
            }
        }
        // The dark photo alone shows next to nothing in a dark room: the lit photo's edges
        // and the room's depth steps count too.
        let g = Arc::new(lumap_vision::room_view::blended_edges(
            &scan.black,
            &scan.edges,
            &scan.corr,
            &scan.steps,
        ));
        self.found
            .insert(projector.to_string(), (Arc::clone(scan), Arc::clone(&g)));
        g
    }

    /// How many cells output `output`'s share of the room view draws and how many it leaves
    /// out at depth steps, once its scan is in.
    pub fn cells(&self, output: &str) -> Option<(usize, usize)> {
        self.meshes.get(output).map(|m| (m.1, m.2))
    }
}

/// The room view that shows `content` over the room now, if one does.
pub fn laid_over_room(editor: &Editor, content: &str) -> Option<String> {
    let view = editor
        .project
        .sources
        .iter()
        .find(|s| matches!(&s.kind, SourceKind::RoomView { content: c } if c == content))?;
    let shown = editor.project.surfaces.iter().any(|s| s.source == view.id);
    shown.then(|| view.id.clone())
}

/// Takes the room view of `content` off every projector, as one undo step. False when none was
/// on, and while the show runs.
pub fn take_off_room(editor: &mut Editor, content: &str) -> bool {
    let Some(view) = laid_over_room(editor, content) else {
        return false;
    };
    let done = editor.edit_named(format!("Take {content} off the room"), |p| {
        p.surfaces.retain(|s| s.source != view);
        if !p.source_in_use(&view) {
            p.sources.retain(|s| s.id != view);
        }
        p.prune_groups();
    });
    if done {
        editor.status = format!("{content} is off the room. Undo brings it back.");
    }
    done
}

/// Lays `content` over the whole room: a room view of it (the one the show has, or a new one)
/// and a surface showing it on every projector with a scan that has none yet. One undo step.
/// Returns the room view's id.
pub fn lay_over_room(editor: &mut Editor, content: &str) -> Result<String, String> {
    match editor.project.source(content).map(|s| &s.kind) {
        None => return Err(format!("there is no content called {content:?}")),
        Some(SourceKind::RoomView { .. }) => {
            return Err(format!("{content} is a room view already"));
        }
        Some(_) => {}
    }
    let scanned: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.scan.is_some())
        .map(|o| o.id.clone())
        .collect();
    if scanned.is_empty() {
        return Err("Scan the room in Rig first: a room view draws through the scans.".into());
    }
    let existing = editor
        .project
        .sources
        .iter()
        .find(|s| matches!(&s.kind, SourceKind::RoomView { content: c } if c == content))
        .map(|s| s.id.clone());
    let view = existing
        .clone()
        .unwrap_or_else(|| editor.fresh_id(&format!("room-{content}")));
    let mut surfaces = Vec::new();
    let mut taken: Vec<String> = Vec::new();
    for output in &scanned {
        let shown = editor
            .project
            .surfaces
            .iter()
            .any(|s| s.output == *output && s.source == view);
        if shown {
            continue;
        }
        let mut id = editor.fresh_id(&format!("{view}-{output}"));
        let mut n = 2;
        while taken.contains(&id) {
            id = editor.fresh_id(&format!("{view}-{output}-{n}"));
            n += 1;
        }
        taken.push(id.clone());
        surfaces.push((id, output.clone()));
    }
    if existing.is_some() && surfaces.is_empty() {
        return Ok(view);
    }
    let content = content.to_string();
    let new_view = view.clone();
    let added = surfaces.len();
    editor.edit(move |p| {
        if existing.is_none() {
            p.sources.push(Source {
                id: new_view.clone(),
                kind: SourceKind::RoomView { content },
            });
        }
        let top = p.surfaces.iter().map(|s| s.z).max().unwrap_or(0);
        for (k, (id, output)) in surfaces.into_iter().enumerate() {
            p.surfaces.push(Surface {
                id,
                output,
                source: new_view.clone(),
                z: top + 1 + k as i32,
                visible: true,
                opacity: 1.0,
                level: 1.0,
                source_quad: None,
                pins: Vec::new(),
                blend_mode: BlendMode::Normal,
                crop: Crop::default(),
                warp: WarpKind::default(),
                masks: Vec::new(),
                locked: false,
                face_anchor: None,
                nicknames: Vec::new(),
                room_edge: None,
            });
        }
    });
    editor.reload_sources();
    editor.status = format!(
        "{view} laid over the room on {added} projector{}",
        if added == 1 { "" } else { "s" }
    );
    Ok(view)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn scanned_demo() -> Editor {
        let mut p = demo_project();
        p.outputs[0].scan = Some("demo.scan/left".into());
        p.outputs[1].scan = Some("demo.scan/right".into());
        Editor::new(p, None)
    }

    #[test]
    fn content_is_laid_over_every_scanned_projector_in_one_step() {
        let mut e = scanned_demo();
        let before = e.project.surfaces.len();
        let view = lay_over_room(&mut e, "grid").unwrap();
        assert_eq!(view, "room-grid");
        assert_eq!(
            e.project.source(&view).map(|s| &s.kind),
            Some(&SourceKind::RoomView {
                content: "grid".into()
            })
        );
        let on: Vec<&str> = e
            .project
            .surfaces
            .iter()
            .filter(|s| s.source == view)
            .map(|s| s.output.as_str())
            .collect();
        assert_eq!(on, ["left", "right"]);
        assert_eq!(e.project.surfaces.len(), before + 2);
        assert!(e.project.is_valid(), "{:?}", e.project.validate());
        assert!(e.project.source_in_use("grid"), "the room view shows it");
        // Again: nothing new.
        assert_eq!(lay_over_room(&mut e, "grid").unwrap(), view);
        assert_eq!(e.project.surfaces.len(), before + 2);
        // One undo takes it all away.
        e.undo();
        assert!(e.project.source(&view).is_none());
        assert_eq!(e.project.surfaces.len(), before);
    }

    #[test]
    fn a_room_view_needs_content_and_a_scan() {
        let mut e = scanned_demo();
        assert!(lay_over_room(&mut e, "nothing").is_err());
        let view = lay_over_room(&mut e, "grid").unwrap();
        assert!(
            lay_over_room(&mut e, &view).is_err(),
            "not a room view of a room view"
        );
        let mut plain = Editor::new(demo_project(), None);
        let err = lay_over_room(&mut plain, "grid").unwrap_err();
        assert!(err.contains("Scan the room"), "{err}");
    }

    #[test]
    fn without_scans_nothing_is_handed_over() {
        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();
        e.add_source(SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        });
        let mut views = RoomViews::default();
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_none());
        assert_eq!(views.cells("left"), None);
        assert_eq!(e.sources.frame("room-edges").map(|f| f.width), Some(16));
    }

    #[test]
    fn a_scan_gives_its_output_a_mesh_and_its_edges_a_picture_once() {
        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();
        let edges = e.add_source(SourceKind::RoomEdges {
            projector: "left".into(),
            color: [1.0; 4],
            speed: 1.0,
        });
        e.scans.put(crate::scan::leaning_scan("left"));
        let mut views = RoomViews::default();
        views.sync(&mut e);
        let mesh = Arc::clone(e.sources.room_mesh("left").unwrap());
        assert!(mesh.is_well_formed() && !mesh.indices.is_empty());
        assert!(e.sources.room_mesh("right").is_none(), "no scan there");
        let (cells, stepped) = views.cells("left").unwrap();
        assert!(cells > 100, "{cells}");
        assert_eq!(stepped, 0, "a flat wall");
        e.sources.poll();
        assert_eq!(
            e.sources.frame(&edges).map(|f| (f.width, f.height)),
            Some((160, 90))
        );
        // Nothing changed: nothing is made again.
        views.sync(&mut e);
        assert!(Arc::ptr_eq(&mesh, e.sources.room_mesh("left").unwrap()));
        // An unrelated reload leaves the running edges source alone: its picture is still
        // the one it drew, not taken away by a new source put in its place.
        let drawn = Arc::clone(e.sources.frame(&edges).unwrap());
        e.reload_sources();
        views.sync(&mut e);
        let kept = e.sources.frame(&edges).unwrap();
        assert!(Arc::ptr_eq(&drawn, kept));
        // Incremental source reloads keep existing room meshes intact; clearing one re-feeds it.
        e.reload_sources();
        assert!(e.sources.room_mesh("left").is_some());
        e.sources.set_room_mesh("left", None);
        e.reload_sources();
        assert!(e.sources.room_mesh("left").is_none());
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_some());
        // Its projector changed to one without a scan: it goes back to nothing.
        e.edit_source(&edges, |k| {
            if let SourceKind::RoomEdges { projector, .. } = k {
                *projector = "right".into();
            }
        });
        views.sync(&mut e);
        e.sources.poll();
        assert_eq!(e.sources.frame(&edges).map(|f| f.width), Some(16));
        // No room view left: the mesh is taken back.
        e.edit(|p| {
            p.surfaces.retain(|s| !s.source.starts_with("room-grid"));
            p.sources.retain(|s| s.id != "room-grid");
        });
        views.sync(&mut e);
        assert!(e.sources.room_mesh("left").is_none());
    }

    #[test]
    fn audience_view_builds_anamorphic_room_mesh_from_audience_camera() {
        use super::super::scan::multicam::AuxScanView;
        use super::super::scan::ScanInfo;
        use lumap_vision::correspondence::Correspondence;

        let mut e = scanned_demo();
        lay_over_room(&mut e, "grid").unwrap();

        let mut scan = crate::scan::leaning_scan("left");
        let (pw, ph) = (scan.corr.proj_w, scan.corr.proj_h);
        // Audience camera sits off-axis: only the middle vertical slice maps straight, shifted +4 px.
        let (acw, ach) = (32u32, 24u32);
        let mut aproj = vec![[f32::NAN, f32::NAN]; (acw * ach) as usize];
        let aconf = vec![240u8; (acw * ach) as usize];
        for cy in 0..ach {
            for cx in 0..acw {
                let px = (f64::from(cx) / f64::from(acw)) * f64::from(pw);
                let py = (f64::from(cy) / f64::from(ach)) * f64::from(ph);
                aproj[(cy * acw + cx) as usize] = [px as f32, py as f32];
            }
        }
        let aux_corr = Correspondence {
            cam_w: acw,
            cam_h: ach,
            proj_w: pw,
            proj_h: ph,
            proj: aproj,
            confidence: aconf,
            band: Vec::new(),
        };
        let aux_map = aux_corr.invert();
        scan.views.insert(
            "sofa".into(),
            AuxScanView {
                camera_id: "sofa".into(),
                camera_name: "Sofa Camera".into(),
                role: CameraRole::AudienceView,
                corr: aux_corr,
                map: aux_map,
                white: Gray::from_fn(acw, ach, |x, _| (x * 6).min(255) as u8),
                black: Gray::from_fn(acw, ach, |_, _| 10),
                stats: ScanInfo {
                    camera: "Sofa Camera".into(),
                    ..scan.stats.clone()
                },
                lag_ms: 150,
            },
        );
        e.scans.put(scan);

        let loaded = e.scans.get("left").unwrap();
        let (_, _, vw, vh, picked) = preferred_room_view(&loaded);
        assert_eq!(picked, Some("sofa"));
        assert_eq!((vw, vh), (acw, ach));
        let (prev_id, prev_photo) = audience_preview_photo(&loaded).unwrap();
        assert_eq!(prev_id, "sofa");
        assert_eq!((prev_photo.width, prev_photo.height), (acw, ach));

        let mut views = RoomViews::default();
        views.sync(&mut e);
        let mesh = e.sources.room_mesh("left").unwrap();
        assert!(mesh.is_well_formed() && !mesh.indices.is_empty());

        // Render via software renderer to verify anamorphic whole-room output produces non-empty frame.
        e.sources.poll();
        let scene = lumap_render::scene::Scene::build(&e.project, "left", &e.sources, 2).unwrap();
        let rendered = lumap_render::software::render_at(&scene, 160, 90);
        assert!(rendered
            .as_raw()
            .chunks_exact(4)
            .any(|px| px[0] > 0 || px[1] > 0));
    }
}
