use super::{apply_tile_to_surfaces, targets, CanvasState, Editor, Tile};

pub(super) fn toggle_off_hidden_strip(
    editor: &mut Editor,
    canvas: &CanvasState,
    target_ids: &[String],
) -> bool {
    let mut strips: Vec<String> = target_ids
        .iter()
        .filter(|sid| {
            lumap_session::room::whole::hidden_strip_for_surface(&editor.project, sid).is_some()
        })
        .cloned()
        .collect();
    if !strips.is_empty() && strips.len() == target_ids.len() {
        for sid in strips.drain(..) {
            lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
        }
        return true;
    }
    if target_ids.is_empty() {
        let preferred = super::super::map::current_projector(editor, canvas);
        let Some(sid) = super::super::room::target_projector(editor, preferred.as_deref())
            .and_then(|p| super::super::room::ensure_surface_for_tile(editor, &p))
        else {
            editor.problem("Add a projector in Rig first.");
            return true;
        };
        if lumap_session::room::whole::hidden_strip_for_surface(&editor.project, &sid).is_some() {
            lumap_session::room::whole::take_off_hidden_strip(editor, &sid);
            return true;
        }
    }
    false
}

pub(super) fn put_tile(editor: &mut Editor, canvas: &CanvasState, t: Tile) {
    let preferred = super::super::map::current_projector(editor, canvas);
    let proj = super::super::room::target_projector(editor, preferred.as_deref());
    match t {
        Tile::Room(_) | Tile::Paint(_) => {
            let Some(p) = proj else {
                return editor.problem("Add a projector in Rig first.");
            };
            let res = match t {
                Tile::Room(e) => super::super::room::apply_room_effect(editor, &p, e),
                Tile::Paint(i) => super::super::room::apply_paint_effect(editor, &p, i),
                _ => Ok(String::new()),
            };
            if let Err(e) = res {
                editor.problem(e);
            }
        }
        Tile::LastLight => match proj {
            Some(p) => {
                if let Some(sid) = super::super::room::ensure_surface_for_tile(editor, &p) {
                    apply_tile_to_surfaces(editor, &Tile::LastLight, &[sid]);
                }
            }
            None => editor.problem("Add a projector in Rig first."),
        },
        other => {
            let mut surfaces = targets(editor, canvas);
            if surfaces.is_empty() {
                if let Some(sid) =
                    proj.and_then(|p| super::super::room::ensure_surface_for_tile(editor, &p))
                {
                    surfaces.push(sid);
                }
            }
            if surfaces.is_empty() {
                editor.problem("Add a projector in Rig first.");
            } else if other == Tile::Screen {
                editor.open_screen_picker(surfaces, None, None);
            } else {
                apply_tile_to_surfaces(editor, &other, &surfaces);
            }
        }
    }
}
