//! What a press of *Snap to edges* would do, before it is pressed: how many sides would move in
//! the button's name, how far and why the others stay on hover, and the new sides on the canvas
//! while the button is pointed at. The words are the session's (`scan::surface::EdgeSnap`).
//! Drawn on the editor's own canvas only, never on a projector.

use crate::editor::ghost_overlay::{is_pointed, Destination};
use crate::editor::handles::Mapping;
use crate::editor::panels::missing;
use crate::editor::scan::surface::EdgeSnap;
use crate::editor::Editor;
use crate::theme::{INK, SIGNAL};
use eframe::egui::{self, Shape, Stroke};
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::warp::WarpKind;
use lumap_vision::side_snap::SideSnap;
use std::sync::Arc;

/// The last answer, kept while the button is drawn frame after frame and its surface and scan
/// stay as they are: the answer takes a look at the whole photo.
#[derive(Clone)]
struct Foreseen {
    /// The frame it was last drawn in.
    frame: u64,
    surface: String,
    warp: WarpKind,
    /// Where the scan is in memory. A new scan is there before the old one goes, so from one
    /// frame to the next this tells them apart. No `Weak`: with one about, a save could not
    /// give the scan its new folder (`ScanStore::relocate`) and would load it again.
    scan: Option<usize>,
    snap: EdgeSnap,
}

/// What the canvas draws in the frame a button is pointed at.
#[derive(Clone)]
struct Pointed {
    frame: u64,
    output: String,
    snap: EdgeSnap,
}

fn kept_id() -> egui::Id {
    egui::Id::unique("lumap-snap-foreseen")
}

fn pointed_id() -> egui::Id {
    egui::Id::unique("lumap-snap-pointed")
}

fn foresee(ctx: &egui::Context, editor: &Editor, surface: &Surface) -> Result<EdgeSnap, String> {
    let frame = ctx.cumulative_frame_nr();
    let scan = editor
        .scans
        .get(&surface.output)
        .map(|s| Arc::as_ptr(&s) as usize);
    let kept = ctx.data(|d| d.get_temp::<Foreseen>(kept_id())).filter(|k| {
        k.frame + 1 >= frame && k.surface == surface.id && k.warp == surface.warp && k.scan == scan
    });
    let snap = if let Some(kept) = kept {
        kept.snap
    } else {
        editor.foresee_snap(&surface.id, None)?
    };
    let now = Foreseen {
        frame,
        surface: surface.id.clone(),
        warp: surface.warp.clone(),
        scan,
        snap: snap.clone(),
    };
    ctx.data_mut(|d| d.insert_temp(kept_id(), now));
    Ok(snap)
}

/// The *Snap to edges* button for `surface`, with its plain `label` and `hint`. It says what a
/// press would do, is greyed out with the reason when that is nothing, and has the canvas draw
/// the new sides while it is pointed at. `why_not` is a reason known already.
pub fn button(
    ui: &mut egui::Ui,
    editor: &Editor,
    surface: &Surface,
    why_not: Option<&str>,
    (label, hint): (&str, &str),
) -> egui::Response {
    let ahead = why_not.map_or_else(
        || foresee(ui.ctx(), editor, surface),
        |why| Err(why.to_string()),
    );
    let snap = match ahead {
        Ok(snap) => snap,
        Err(why) => return missing::waiting(ui, false, egui::Button::new(label), &why),
    };
    let words = snap.forecast();
    let name = format!("{label}: {}", snap.ahead());
    let r = missing::waiting(ui, snap.tells(), egui::Button::new(name), &words)
        .on_hover_text(format!("{hint}. {words}"));
    if is_pointed(&r) {
        let now = Pointed {
            frame: ui.ctx().cumulative_frame_nr(),
            output: surface.output.clone(),
            snap,
        };
        ui.ctx().data_mut(|d| d.insert_temp(pointed_id(), now));
    }
    r
}

/// Draws what the button pointed at in this frame would do to the picture of `output`: each
/// side that would move dashed at its new place, and a word on each that would not. Gives back
/// how many sides it drew.
pub fn paint(painter: &egui::Painter, map: &Mapping, output: &str) -> usize {
    let ctx = painter.ctx();
    let pointed = ctx.data(|d| d.get_temp::<Pointed>(pointed_id()));
    let frame = ctx.cumulative_frame_nr();
    let Some(now) = pointed.filter(|p| p.frame == frame && p.output == output) else {
        return 0;
    };
    let corners = now
        .snap
        .corners
        .map(|[x, y]| map.to_screen(Vec2::new(x, y)));
    for (i, side) in now.snap.sides.iter().enumerate() {
        let ends = [corners[i], corners[(i + 1) % 4]];
        let word = match side {
            SideSnap::Moved => {
                painter.line_segment(ends, Stroke::new(4.5, INK.gamma_multiply(0.7)));
                let line = Stroke::new(2.5, SIGNAL);
                painter.extend(Shape::dashed_line(&ends, line, 7.0, 5.0));
                continue;
            }
            SideSnap::Right => "on its edge",
            SideSnap::Left(_) => "stays",
        };
        Destination::caption(painter, ends[0].lerp(ends[1], 0.5), word);
    }
    now.snap.moved()
}
