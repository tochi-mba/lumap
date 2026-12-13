//! Named pins on a surface: "nose", "left eye", "keyhole". A point on the object, clicked on
//! the wall photo, kept in the surface's own 0..1 space so it moves with the surface, and
//! answered in every space a script needs (the surface's, the output's, the projector's
//! pixels and the camera's), so content can be placed on the object's features by name.

use super::super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::project::Pin;
use lumap_core::warp::WarpKind;
use serde_json::{json, Value};

/// How far outside its surface a pin may be put, in its own 0..1 space.
const SLACK: f64 = 0.05;

/// Where a point of the output (0..1) is on a four-corner surface, in its own 0..1 space.
fn on_surface(warp: &WarpKind, at: Vec2) -> Result<Vec2, String> {
    let WarpKind::Quad(q) = warp else {
        return Err("Pins go on a four-corner surface.".into());
    };
    let uv = q
        .homography()
        .ok()
        .and_then(|h| h.unmap(at))
        .filter(|uv| uv.is_finite())
        .ok_or("This surface has no area to pin on.")?;
    let inside = |v: f64| (-SLACK..=1.0 + SLACK).contains(&v);
    if !(inside(uv.x) && inside(uv.y)) {
        return Err("That point is not on the surface.".into());
    }
    Ok(Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0)))
}

/// Where a surface's point `uv` is in the output, 0..1.
fn on_output(warp: &WarpKind, uv: Vec2) -> Option<Vec2> {
    match warp {
        WarpKind::Quad(q) => q.homography().ok()?.map(uv),
        WarpKind::Bezier(b) => Some(b.evaluate(uv.x, uv.y)),
    }
}

/// A name for a new pin on `surface` that it has not got: `pin 1`, `pin 2`, ...
pub fn next_name(editor: &Editor, surface: &str) -> String {
    let taken = |n: &str| {
        editor
            .project
            .surface(surface)
            .is_some_and(|s| s.pins.iter().any(|p| p.name == n))
    };
    (1..=usize::MAX)
        .map(|i| format!("pin {i}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// Puts pin `name` on `surface` at output point `at` (0..1), moving it if it is there already.
/// One undo step. Returns where it is in the surface's own space.
pub fn pin(editor: &mut Editor, surface: &str, name: &str, at: Vec2) -> Result<Vec2, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("A pin needs a name.".into());
    }
    let s = editor
        .project
        .surface(surface)
        .ok_or_else(|| format!("No surface {surface}."))?;
    let uv = on_surface(&s.warp, at)?;
    let (id, name) = (surface.to_string(), name.to_string());
    editor.edit(move |p| {
        if let Some(s) = p.surface_mut(&id) {
            s.pins.retain(|p| p.name != name);
            s.pins.push(Pin { name, at: uv });
        }
    });
    Ok(uv)
}

/// Takes pin `name` off `surface`. One undo step. False when it was not there.
pub fn unpin(editor: &mut Editor, surface: &str, name: &str) -> bool {
    let there = editor
        .project
        .surface(surface)
        .is_some_and(|s| s.pins.iter().any(|p| p.name == name));
    if there {
        let (id, name) = (surface.to_string(), name.to_string());
        editor.edit(move |p| {
            if let Some(s) = p.surface_mut(&id) {
                s.pins.retain(|p| p.name != name);
            }
        });
    }
    there
}

/// Renames pin `from` on `surface` to `to`. One undo step.
pub fn rename(editor: &mut Editor, surface: &str, from: &str, to: &str) -> Result<(), String> {
    let to = to.trim().to_string();
    let s = editor
        .project
        .surface(surface)
        .ok_or_else(|| format!("No surface {surface}."))?;
    if to.is_empty() || s.pins.iter().any(|p| p.name == to) {
        return Err("Pin names are not empty, and one to a name on a surface.".into());
    }
    let (id, from) = (surface.to_string(), from.to_string());
    editor.edit(move |p| {
        if let Some(pin) = p
            .surface_mut(&id)
            .and_then(|s| s.pins.iter_mut().find(|p| p.name == from))
        {
            pin.name = to;
        }
    });
    Ok(())
}

/// A surface's pins in every space: `at` (the surface's own 0..1), `output` (0..1), `projector`
/// (pixels) and `camera` (pixels, when the projector has a scan and the camera saw the spot).
pub fn list(editor: &Editor, surface: &str) -> Result<Value, String> {
    let s = editor
        .project
        .surface(surface)
        .ok_or_else(|| format!("No surface {surface}."))?;
    let scan = editor.scans.get(&s.output);
    let size = editor
        .project
        .output(&s.output)
        .map_or((1.0, 1.0), |o| (f64::from(o.width), f64::from(o.height)));
    let round = |v: f64| (v * 1000.0).round() / 1000.0;
    let pins: Vec<Value> = s
        .pins
        .iter()
        .map(|p| {
            let out = on_output(&s.warp, p.at);
            let px = out.map(|o| Vec2::new(o.x * size.0, o.y * size.1));
            let cam = scan.as_ref().zip(out).and_then(|(scan, o)| {
                let (w, h) = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
                scan.map.sample(Vec2::new(o.x * w, o.y * h))
            });
            json!({
                "name": p.name,
                "at": [round(p.at.x), round(p.at.y)],
                "output": out.map(|o| [round(o.x), round(o.y)]),
                "projector": px.map(|o| [o.x.round(), o.y.round()]),
                "camera": cam.map(|c| [c.x.round(), c.y.round()]),
            })
        })
        .collect();
    Ok(json!({ "surface": surface, "pins": pins }))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn pins_are_named_points_that_move_with_their_surface() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        let output = editor.project.outputs[0].id.clone();
        let id = crate::outline_surface::add_outline_surface(
            &mut editor,
            &output,
            "face",
            &[[0.2, 0.2], [0.6, 0.2], [0.6, 0.6], [0.2, 0.6]],
        )
        .unwrap();
        assert_eq!(next_name(&editor, &id), "pin 1");
        let uv = pin(&mut editor, &id, "nose", Vec2::new(0.4, 0.3)).unwrap();
        assert!(
            (uv.x - 0.5).abs() < 1e-9 && (uv.y - 0.25).abs() < 1e-9,
            "{uv:?}"
        );
        assert_eq!(next_name(&editor, &id), "pin 1");
        pin(&mut editor, &id, "pin 1", Vec2::new(0.3, 0.5)).unwrap();
        assert_eq!(next_name(&editor, &id), "pin 2");
        // Moving a pin keeps one of that name.
        pin(&mut editor, &id, "nose", Vec2::new(0.41, 0.3)).unwrap();
        assert_eq!(editor.project.surface(&id).unwrap().pins.len(), 2);
        // In every space.
        let all = list(&editor, &id).unwrap();
        let nose = &all["pins"][1];
        assert_eq!(nose["name"], "nose");
        let out = nose["output"].as_array().unwrap();
        assert!((out[0].as_f64().unwrap() - 0.41).abs() < 1e-3, "{nose}");
        assert!(nose["projector"].is_array() && nose["camera"].is_null());
        // The surface moves; the pin goes with it.
        let mut q = match &editor.project.surface(&id).unwrap().warp {
            WarpKind::Quad(q) => *q,
            WarpKind::Bezier(_) => unreachable!(),
        };
        for c in &mut q.corners {
            c.x += 0.1;
        }
        editor.set_warp(&id, WarpKind::Quad(q));
        let moved = list(&editor, &id).unwrap();
        let x = moved["pins"][1]["output"][0].as_f64().unwrap();
        assert!((x - 0.51).abs() < 1e-3, "{x}");
        // Renamed, taken off, and the bad ones say why.
        rename(&mut editor, &id, "nose", "tip").unwrap();
        assert!(rename(&mut editor, &id, "tip", "pin 1").is_err());
        assert!(unpin(&mut editor, &id, "tip"));
        assert!(!unpin(&mut editor, &id, "tip"));
        editor.undo();
        assert!(editor
            .project
            .surface(&id)
            .unwrap()
            .pins
            .iter()
            .any(|p| p.name == "tip"));
        assert!(pin(&mut editor, &id, " ", Vec2::new(0.4, 0.3)).is_err());
        assert!(pin(&mut editor, &id, "far", Vec2::new(0.95, 0.95)).is_err());
        assert!(pin(&mut editor, "nope", "x", Vec2::new(0.4, 0.3)).is_err());
        assert!(list(&editor, "nope").is_err());
    }
}
