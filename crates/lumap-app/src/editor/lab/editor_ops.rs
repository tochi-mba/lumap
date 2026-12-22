//! Editor-only lab action handlers (`Delete`, `Duplicate`, `Lock`, `Align`, `Curve`, `Mask`,
//! `ScanControl`, `IllusionViewpoint`) so lab scripts never need simulated button clicks for
//! pure editor operations.

use crate::editor::{AlignOp, LumapApp, Selection};
use lumap_control::lab::Action;
use lumap_core::illusion::IllusionViewpoint;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;
use lumap_core::Vec2;
use serde_json::{json, Value};
use std::time::Instant;

/// Executes one editor-only [`Action`]. Returns `Ok(Some(result))` when handled, or `Err(why)`
/// on validation/lookup failure.
#[allow(clippy::too_many_lines)]
pub(crate) fn run(
    app: &mut LumapApp,
    action: &Action,
    now: Instant,
) -> Result<Option<Value>, String> {
    let e = &mut app.editor;
    let shape_of = match action {
        Action::Delete { surface, .. } => surface.as_deref(),
        Action::Align { surface, .. }
        | Action::Curve { surface, .. }
        | Action::Mask { surface, .. } => Some(surface.as_str()),
        _ => None,
    };
    if let Some(why) = shape_of.and_then(|id| e.locked_refusal(id)) {
        return Err(why);
    }
    match action {
        Action::Delete {
            surface,
            cue,
            source,
        } => {
            if let Some(id) = surface {
                if e.project.surface(id).is_none() {
                    return Err(format!("No surface {id}."));
                }
                e.extra_selected.clear();
                e.selection = Selection::Surface {
                    id: id.clone(),
                    mask: None,
                };
                e.delete_selection();
                return Ok(Some(json!({ "deleted": "surface", "id": id })));
            }
            if let Some(id) = cue {
                let idx = e
                    .project
                    .cues
                    .iter()
                    .position(|c| c.id == *id)
                    .ok_or_else(|| format!("No cue {id}."))?;
                e.delete_cue(idx);
                return Ok(Some(json!({ "deleted": "cue", "id": id })));
            }
            if let Some(id) = source {
                if e.project.source(id).is_none() {
                    return Err(format!("No content {id}."));
                }
                if e.project.source_in_use(id) {
                    return Err(format!("{id} is still used by a surface or a room view."));
                }
                e.selection = Selection::Source(id.clone());
                e.delete_selection();
                return Ok(Some(json!({ "deleted": "source", "id": id })));
            }
            if matches!(e.selection, Selection::None) && e.extra_selected.is_empty() {
                return Err("Nothing is selected to delete (pass surface, cue, or source).".into());
            }
            let mut locked = e.selected_surfaces();
            locked.retain(|id| e.is_locked(id));
            let before = e.project.surfaces.len();
            e.delete_selection();
            if locked.is_empty() {
                return Ok(Some(json!({ "deleted": "selection" })));
            }
            if e.project.surfaces.len() == before {
                return Err(e.status.clone());
            }
            // The others went: that is no refusal, and the answer names what stayed.
            Ok(Some(json!({ "deleted": "selection", "locked": locked })))
        }
        Action::Duplicate { surface, cue } => {
            if let Some(id) = surface {
                let copy = e
                    .duplicate_surface(id)
                    .ok_or_else(|| format!("No surface {id}."))?;
                return Ok(Some(json!({ "surface": copy })));
            }
            if let Some(id) = cue {
                let mut cloned = e
                    .project
                    .cues
                    .iter()
                    .find(|c| c.id == *id)
                    .cloned()
                    .ok_or_else(|| format!("No cue {id}."))?;
                let mut candidate = format!("{id}-copy");
                let mut n = 2usize;
                while e.project.cues.iter().any(|c| c.id == candidate) {
                    candidate = format!("{id}-copy-{n}");
                    n += 1;
                }
                cloned.id.clone_from(&candidate);
                e.edit_named(format!("Duplicate cue {id}"), |p| p.cues.push(cloned));
                return Ok(Some(json!({ "cue": candidate })));
            }
            if let Selection::Surface { id, .. } = e.selection.clone() {
                let copy = e
                    .duplicate_surface(&id)
                    .ok_or_else(|| format!("No surface {id}."))?;
                return Ok(Some(json!({ "surface": copy })));
            }
            Err("Select a surface to duplicate, or pass surface or cue.".into())
        }
        Action::Lock { surface, locked } => {
            if e.project.surface(surface).is_none() {
                return Err(format!("No surface {surface}."));
            }
            e.set_locked(surface, *locked);
            Ok(Some(json!({ "surface": surface, "locked": locked })))
        }
        Action::Align { surface, op } => {
            if e.project.surface(surface).is_none() {
                return Err(format!("No surface {surface}."));
            }
            let parsed = parse_align_op(op)?;
            e.align(surface, parsed);
            Ok(Some(json!({ "surface": surface, "op": op })))
        }
        Action::Curve { surface, curved } => {
            let existing = e
                .project
                .surface(surface)
                .cloned()
                .ok_or_else(|| format!("No surface {surface}."))?;
            let cols = app.panels.mesh_cols.max(1);
            let rows = app.panels.mesh_rows.max(1);
            let next = if *curved {
                match &existing.warp {
                    WarpKind::Bezier(b) => WarpKind::Bezier(b.clone()),
                    other @ WarpKind::Quad(_) => WarpKind::Bezier(
                        other.to_bezier(cols, rows).map_err(|err| err.to_string())?,
                    ),
                }
            } else {
                match &existing.warp {
                    WarpKind::Bezier(b) => WarpKind::Quad(b.outer_quad()),
                    other @ WarpKind::Quad(_) => other.clone(),
                }
            };
            e.set_warp(surface, next);
            e.commit();
            Ok(Some(json!({ "surface": surface, "curved": curved })))
        }
        Action::Mask {
            surface,
            action: mask_op,
            points,
        } => {
            let mut masks = e
                .project
                .surface(surface)
                .map(|s| s.masks.clone())
                .ok_or_else(|| format!("No surface {surface}."))?;
            match mask_op.as_str() {
                "add" => {
                    if let Some(pts) = points {
                        if pts.len() < 3 {
                            return Err("A mask outline needs at least 3 points.".into());
                        }
                        masks.push(Mask {
                            points: pts.iter().map(|[x, y]| Vec2::new(*x, *y)).collect(),
                            feather: 0.02,
                            subtract: true,
                        });
                        e.set_masks(surface, masks.clone());
                        e.commit();
                    } else {
                        e.add_mask(surface);
                        masks = e
                            .project
                            .surface(surface)
                            .map(|s| s.masks.clone())
                            .unwrap_or_default();
                    }
                }
                "clear" => {
                    masks.clear();
                    e.set_masks(surface, masks.clone());
                    e.commit();
                }
                "invert" => {
                    if masks.is_empty() {
                        return Err(format!("{surface} has no cutouts to invert."));
                    }
                    for m in &mut masks {
                        m.subtract = !m.subtract;
                    }
                    e.set_masks(surface, masks.clone());
                    e.commit();
                }
                _ => {
                    return Err(format!(
                        "Unknown mask action {mask_op:?}: use add, clear, or invert."
                    ))
                }
            }
            Ok(Some(json!({ "surface": surface, "cutouts": masks.len() })))
        }
        Action::ScanControl { verb } => match verb.as_str() {
            "start" => {
                app.start_scan(crate::editor::scan::Kind::Full, None, now)?;
                // As for `/lab/scan`: nobody is at the screen to press "Scan anyway".
                app.live.lab_scan = true;
                Ok(Some(
                    json!({ "verb": "start", "running": app.scan_running() }),
                ))
            }
            // A person's review is theirs to answer; only the lab's own scan may be stopped.
            "cancel" if app.live.lab_scan || app.review_open().is_none() => {
                app.cancel_scan();
                Ok(Some(
                    json!({ "verb": "cancel", "running": app.scan_running() }),
                ))
            }
            "close" if app.review_open().is_none() => {
                app.close_scan();
                Ok(Some(
                    json!({ "verb": "close", "sheet": app.panels.scan_sheet }),
                ))
            }
            "cancel" | "close" => Err(app.review_open().unwrap_or_default().into()),
            "retry" | "check_again" => {
                waiting_scan(app)?.retry();
                Ok(Some(json!({ "verb": "retry" })))
            }
            "accept" | "scan_anyway" => {
                waiting_scan(app)?.accept();
                Ok(Some(json!({ "verb": "accept" })))
            }
            _ => Err(format!(
                "Unknown scan_control verb {verb:?}: use start, cancel, close, retry, or accept."
            )),
        },
        Action::IllusionViewpoint {
            id,
            name,
            pairs,
            white_ref,
            black_ref,
        } => {
            if !lumap_core::project::is_valid_id(id) {
                return Err(format!(
                    "Bad viewpoint id {id:?}: use letters, digits, - and _."
                ));
            }
            let vp = IllusionViewpoint {
                id: id.clone(),
                name: name.clone().unwrap_or_else(|| id.clone()),
                pairs: pairs.clone(),
                white_ref: white_ref.clone(),
                black_ref: black_ref.clone(),
                camera_id: None,
                azimuth_deg: None,
            };
            if vp.homography().is_none() {
                return Err(
                    "Illusion viewpoint needs at least 4 non-collinear (projector, viewer) pairs."
                        .into(),
                );
            }
            let id_copy = vp.id.clone();
            let pairs_len = vp.pairs.len();
            e.edit_named(format!("Save illusion viewpoint {id_copy}"), |p| {
                if let Some(existing) = p.viewpoints.iter_mut().find(|v| v.id == vp.id) {
                    *existing = vp;
                } else {
                    p.viewpoints.push(vp);
                }
            });
            Ok(Some(json!({
                "viewpoint": id_copy,
                "pairs": pairs_len,
                "total_viewpoints": e.project.viewpoints.len(),
            })))
        }
        _ => Ok(None),
    }
}

/// The scan that waits for its camera to be put right, which the lab now answers for: from here
/// on it is the lab's, and goes on with advice nobody at the screen would see.
fn waiting_scan(app: &mut LumapApp) -> Result<&mut crate::editor::scan::ScanSession, String> {
    use crate::editor::scan::Phase;
    let scan = app
        .scan
        .as_mut()
        .filter(|s| matches!(s.phase(), Phase::Adjust(_)))
        .ok_or("No scan is waiting for an answer.")?;
    app.live.lab_scan = true;
    app.live.outcome = None;
    Ok(scan)
}

fn parse_align_op(op: &str) -> Result<AlignOp, String> {
    match op {
        "flip_h" | "flip_horizontal" => Ok(AlignOp::FlipHorizontal),
        "flip_v" | "flip_vertical" => Ok(AlignOp::FlipVertical),
        "rotate" | "rotate_quarter" | "quarter" => Ok(AlignOp::RotateQuarter),
        "fit" | "fill" | "fit_output" => Ok(AlignOp::FitOutput),
        "center" | "centre" | "center_h" | "center_v" => Ok(AlignOp::Centre),
        "match_aspect" | "aspect" => Ok(AlignOp::MatchSourceAspect),
        _ => Err(format!(
            "Unknown align op {op:?}: use flip_h, flip_v, rotate, fit, center, or match_aspect."
        )),
    }
}
