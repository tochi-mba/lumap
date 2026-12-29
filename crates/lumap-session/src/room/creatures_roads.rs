//! Road-graph construction and multi-projector stitching for [`super::creatures`].
//!
//! Converts a scan's [`RoomFields`](lumap_vision::room_fields::RoomFields) anchors (ledges, lips,
//! corners, peaks) and mapped surface outlines into a single [`RoadGraph`] of walk, climb, leap,
//! and hidden legs, built once per scan or layout change off the frame loop.

use super::{
    surface_outline, ProjectorSpan, DEFAULT_JOIN_PX, DEFAULT_MAX_LEAP_PX, DEFAULT_WALK_SPEED_PX,
};
use crate::room::fields::fields_for;
use crate::room::source_size;
use crate::Editor;
use lumap_core::creature_roads::{RoadEdge, RoadGraph, RoadKind, RoadNode};
use lumap_core::project::{Project, Surface};
use lumap_vision::room_fields::RoomFields;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Builds a [`RoadGraph`] from [`RoomFields`] anchors (ledges, lips, corners, peaks) and mapped
/// surfaces, or from surface outlines alone when no scan features are present.
#[must_use]
pub fn build_roads_from_fields(
    fields: Option<&RoomFields>,
    surfaces: &[&Surface],
    size: (u32, u32),
    cover_ids: &[String],
    max_leap_px: f64,
    walk_speed_px: f64,
) -> RoadGraph {
    let speed = if walk_speed_px.is_finite() && walk_speed_px > 0.0 {
        walk_speed_px
    } else {
        DEFAULT_WALK_SPEED_PX
    };
    let max_leap = if max_leap_px.is_finite() && max_leap_px >= 0.0 {
        max_leap_px
    } else {
        DEFAULT_MAX_LEAP_PX
    };
    let mut graph = RoadGraph::new();
    let mut next_id = 0u32;

    if let Some(rf) = fields {
        add_anchor_roads(&mut graph, &mut next_id, rf, speed);
    }
    if graph.nodes().is_empty() {
        add_surface_outline_roads(&mut graph, &mut next_id, surfaces, size, speed);
    }
    add_cover_hidden_roads(&mut graph, &mut next_id, surfaces, size, cover_ids, speed);
    connect_nearby_and_leaps(&mut graph, DEFAULT_JOIN_PX, max_leap, speed);
    graph
}

fn add_anchor_roads(graph: &mut RoadGraph, next_id: &mut u32, fields: &RoomFields, speed: f64) {
    let anchors = &fields.anchors;
    for rail in anchors.rails() {
        let len = f64::from(rail.length());
        if !len.is_finite() || len < 2.0 {
            continue;
        }
        let a_id = push_node(
            graph,
            next_id,
            f64::from(rail.a[0]),
            f64::from(rail.a[1]),
            "rail-a",
        );
        let b_id = push_node(
            graph,
            next_id,
            f64::from(rail.b[0]),
            f64::from(rail.b[1]),
            "rail-b",
        );
        let kind = if rail.is_level() {
            RoadKind::Walk
        } else {
            RoadKind::Climb
        };
        let _ = add_bidir_edge(graph, a_id, b_id, kind, len, speed, None);
    }
    for corner in &anchors.corners {
        push_node(
            graph,
            next_id,
            f64::from(corner.at[0]),
            f64::from(corner.at[1]),
            "corner",
        );
    }
    for peak in &anchors.peaks {
        push_node(
            graph,
            next_id,
            f64::from(peak.at[0]),
            f64::from(peak.at[1]),
            "peak",
        );
    }
}

fn add_surface_outline_roads(
    graph: &mut RoadGraph,
    next_id: &mut u32,
    surfaces: &[&Surface],
    size: (u32, u32),
    speed: f64,
) {
    let (w, h) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
    for surface in surfaces {
        let outline = surface_outline(&surface.warp);
        if outline.len() < 2 {
            continue;
        }
        let mut ids = Vec::with_capacity(outline.len());
        for [u, v] in &outline {
            let id = push_node(
                graph,
                next_id,
                f64::from(*u) * w,
                f64::from(*v) * h,
                &surface.id,
            );
            ids.push(id);
        }
        for i in 0..ids.len() {
            let a = ids[i];
            let b = ids[(i + 1) % ids.len()];
            let (Some(na), Some(nb)) = (graph.node(a), graph.node(b)) else {
                continue;
            };
            let len = na.distance_to(nb);
            if len < 1.0 {
                continue;
            }
            let kind = if (na.x - nb.x).abs() >= (na.y - nb.y).abs() {
                RoadKind::Walk
            } else {
                RoadKind::Climb
            };
            let _ = add_bidir_edge(graph, a, b, kind, len, speed, None);
        }
    }
}

fn add_cover_hidden_roads(
    graph: &mut RoadGraph,
    next_id: &mut u32,
    surfaces: &[&Surface],
    size: (u32, u32),
    cover_ids: &[String],
    speed: f64,
) {
    let (w, h) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
    for surface in surfaces {
        if !cover_ids.iter().any(|c| c == &surface.id) {
            continue;
        }
        let outline = surface_outline(&surface.warp);
        if outline.len() < 3 {
            continue;
        }
        let (mut min_x, mut max_x) = (f64::INFINITY, f64::NEG_INFINITY);
        let mut sum_y = 0.0;
        for [u, v] in &outline {
            let px = f64::from(*u) * w;
            let py = f64::from(*v) * h;
            min_x = min_x.min(px);
            max_x = max_x.max(px);
            sum_y += py;
        }
        let cy = sum_y / outline.len() as f64;
        let len = (max_x - min_x).abs();
        if len < 2.0 {
            continue;
        }
        let left = push_node(graph, next_id, min_x, cy, "cover-left");
        let right = push_node(graph, next_id, max_x, cy, "cover-right");
        let _ = add_bidir_edge(graph, left, right, RoadKind::Hidden, len, speed, None);
    }
}

fn connect_nearby_and_leaps(graph: &mut RoadGraph, join_px: f64, max_leap_px: f64, speed: f64) {
    let nodes: Vec<RoadNode> = graph.nodes().to_vec();
    let existing: HashSet<(u32, u32)> = graph.edges().iter().map(|e| (e.from, e.to)).collect();
    for i in 0..nodes.len() {
        for j in (i + 1)..nodes.len() {
            let (a, b) = (&nodes[i], &nodes[j]);
            if existing.contains(&(a.id, b.id)) || existing.contains(&(b.id, a.id)) {
                continue;
            }
            let dist = a.distance_to(b);
            if dist <= join_px {
                let kind = if (a.x - b.x).abs() >= (a.y - b.y).abs() {
                    RoadKind::Walk
                } else {
                    RoadKind::Climb
                };
                let _ = add_bidir_edge(graph, a.id, b.id, kind, dist, speed, None);
            } else if max_leap_px > 0.0 && dist <= max_leap_px {
                let _ = add_bidir_edge(
                    graph,
                    a.id,
                    b.id,
                    RoadKind::Leap,
                    dist,
                    speed * 1.35,
                    Some(max_leap_px),
                );
            }
        }
    }
}

/// Stitches per-projector road graphs into one shared room-space graph, linking nodes across
/// adjacent projector seams so one creature walks seamlessly from one projector to the next.
#[must_use]
pub fn build_multi_projector_roads(
    spans: &[ProjectorSpan],
    local_graphs: &[(&str, &RoadGraph)],
    seam_join_px: f64,
    walk_speed_px: f64,
) -> RoadGraph {
    let speed = if walk_speed_px.is_finite() && walk_speed_px > 0.0 {
        walk_speed_px
    } else {
        DEFAULT_WALK_SPEED_PX
    };
    let join = if seam_join_px.is_finite() && seam_join_px >= 0.0 {
        seam_join_px
    } else {
        DEFAULT_JOIN_PX
    };
    let mut out = RoadGraph::new();
    let mut next_id = 0u32;
    let mut node_groups: Vec<(String, Vec<u32>)> = Vec::new();

    for span in spans {
        let Some((_, local)) = local_graphs.iter().find(|(p, _)| *p == span.projector) else {
            continue;
        };
        let mut remap: HashMap<u32, u32> = HashMap::new();
        let mut group_ids = Vec::with_capacity(local.nodes().len());
        for node in local.nodes() {
            let id = push_node(
                &mut out,
                &mut next_id,
                span.origin_x + node.x,
                span.origin_y + node.y,
                &format!("{}:{}", span.projector, node.label),
            );
            remap.insert(node.id, id);
            group_ids.push(id);
        }
        for edge in local.edges() {
            let (Some(&from), Some(&to)) = (remap.get(&edge.from), remap.get(&edge.to)) else {
                continue;
            };
            let _ = out.add_edge(RoadEdge {
                from,
                to,
                kind: edge.kind,
                real_length: edge.real_length,
                speed: edge.speed,
                max_leap: edge.max_leap,
            });
        }
        node_groups.push((span.projector.clone(), group_ids));
    }

    for i in 0..node_groups.len() {
        for j in (i + 1)..node_groups.len() {
            for &a_id in &node_groups[i].1 {
                for &b_id in &node_groups[j].1 {
                    let (Some(a), Some(b)) = (out.node(a_id), out.node(b_id)) else {
                        continue;
                    };
                    let d = a.distance_to(b);
                    if d <= join {
                        let _ =
                            add_bidir_edge(&mut out, a_id, b_id, RoadKind::Walk, d, speed, None);
                    }
                }
            }
        }
    }
    out
}

fn push_node(graph: &mut RoadGraph, next_id: &mut u32, x: f64, y: f64, label: &str) -> u32 {
    let id = *next_id;
    *next_id = next_id.saturating_add(1);
    graph.add_node(RoadNode {
        id,
        x,
        y,
        label: label.to_string(),
    });
    id
}

fn add_bidir_edge(
    graph: &mut RoadGraph,
    a: u32,
    b: u32,
    kind: RoadKind,
    len: f64,
    speed: f64,
    max_leap: Option<f64>,
) -> bool {
    let fwd = graph.add_edge(RoadEdge {
        from: a,
        to: b,
        kind,
        real_length: len,
        speed,
        max_leap,
    });
    let rev = graph.add_edge(RoadEdge {
        from: b,
        to: a,
        kind,
        real_length: len,
        speed,
        max_leap,
    });
    fwd.is_ok() && rev.is_ok()
}

pub(super) fn project_spans(project: &Project) -> Vec<ProjectorSpan> {
    let mut x = 0.0;
    let mut out = Vec::with_capacity(project.outputs.len());
    for output in &project.outputs {
        let w = f64::from(output.width.max(1));
        let h = f64::from(output.height.max(1));
        out.push(ProjectorSpan {
            projector: output.id.clone(),
            origin_x: x,
            origin_y: 0.0,
            width: w,
            height: h,
        });
        x += w;
    }
    out
}

pub(super) fn roads_cache_key(
    editor: &Editor,
    source_id: &str,
    cover_ids: &[String],
) -> (u64, bool) {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut h = DefaultHasher::new();
    source_id.hash(&mut h);
    cover_ids.hash(&mut h);
    let mut any_scan = false;
    for output in &editor.project.outputs {
        output.id.hash(&mut h);
        output.width.hash(&mut h);
        output.height.hash(&mut h);
        if let Some(scan) = editor.scans.get(&output.id) {
            any_scan = true;
            (Arc::as_ptr(&scan) as usize).hash(&mut h);
        }
    }
    for sf in &editor.project.surfaces {
        sf.id.hash(&mut h);
        sf.output.hash(&mut h);
        sf.source.hash(&mut h);
        for [u, v] in surface_outline(&sf.warp) {
            u.to_bits().hash(&mut h);
            v.to_bits().hash(&mut h);
        }
    }
    (h.finish(), !any_scan)
}

pub(super) fn build_project_roads(
    editor: &Editor,
    spans: &[ProjectorSpan],
    cover_ids: &[String],
) -> (RoadGraph, bool) {
    let mut locals: Vec<(String, RoadGraph)> = Vec::with_capacity(spans.len());
    let mut used_outline_only = true;
    for span in spans {
        let surfaces: Vec<&Surface> = editor
            .project
            .surfaces_for_output(&span.projector)
            .into_iter()
            .collect();
        let scan = editor.scans.get(&span.projector);
        let field_size = scan.as_ref().map(|s| source_size(Some(s)));
        let rf = scan
            .as_ref()
            .zip(field_size)
            .map(|(s, sz)| fields_for(s, sz));
        let proj_size = (
            span.width.round().max(1.0) as u32,
            span.height.round().max(1.0) as u32,
        );
        let has_anchors = rf.as_ref().is_some_and(|f| !f.anchors.is_empty());
        if has_anchors {
            used_outline_only = false;
        }
        let build_size = if has_anchors {
            field_size.unwrap_or(proj_size)
        } else {
            proj_size
        };
        let mut local = build_roads_from_fields(
            rf.as_deref(),
            &surfaces,
            build_size,
            cover_ids,
            DEFAULT_MAX_LEAP_PX,
            DEFAULT_WALK_SPEED_PX,
        );
        if has_anchors {
            if let Some(fs) = field_size {
                local = scale_roads_to_span(&local, fs, span);
            }
        }
        locals.push((span.projector.clone(), local));
    }
    let refs: Vec<(&str, &RoadGraph)> = locals.iter().map(|(p, g)| (p.as_str(), g)).collect();
    let stitched =
        build_multi_projector_roads(spans, &refs, DEFAULT_JOIN_PX, DEFAULT_WALK_SPEED_PX);
    (stitched, used_outline_only)
}

fn scale_roads_to_span(graph: &RoadGraph, from: (u32, u32), to: &ProjectorSpan) -> RoadGraph {
    let sx = to.width / f64::from(from.0.max(1));
    let sy = to.height / f64::from(from.1.max(1));
    let slen = sx.hypot(sy) / std::f64::consts::SQRT_2;
    let mut scaled = RoadGraph::new();
    for node in graph.nodes() {
        scaled.add_node(RoadNode {
            id: node.id,
            x: node.x * sx,
            y: node.y * sy,
            label: node.label.clone(),
        });
    }
    for edge in graph.edges() {
        let _ = scaled.add_edge(RoadEdge {
            from: edge.from,
            to: edge.to,
            kind: edge.kind,
            real_length: edge.real_length * slen,
            speed: edge.speed,
            max_leap: edge.max_leap.map(|cap| cap * slen),
        });
    }
    scaled
}
