//! What some of the palette's commands do to the canvas and the selection.

use super::{CanvasState, CommandOp, Editor, PanelState, Selection, ShowTab, Workspace};

pub(super) fn execute_bus(
    cmd: lumap_core::command::Command,
    editor: &mut Editor,
    state: &mut PanelState,
) {
    if let lumap_core::command::Command::SelectSurface { .. } = &cmd {
        if state.workspace != Workspace::Design {
            state.workspace = Workspace::Design;
        }
    } else if let lumap_core::command::Command::GoCue { .. } = &cmd {
        state.workspace = Workspace::Perform;
        state.show_tab = ShowTab::Show;
    }
    let now = editor.sources.time();
    if let Err(why) = editor.dispatch(
        lumap_core::command::CommandEnvelope::new(lumap_core::command::Actor::Palette, cmd),
        now,
    ) {
        editor.problem(why);
    }
}

pub(super) fn execute_canvas_toggle(op: &CommandOp, canvas: &mut CanvasState) {
    if let Some(flag) = match op {
        CommandOp::ToggleGrid => Some(&mut canvas.show_grid),
        CommandOp::ToggleWallPhoto => Some(&mut canvas.wall_photo),
        CommandOp::ToggleFound => Some(&mut canvas.show_found),
        CommandOp::ToggleUnreached => Some(&mut canvas.show_unreached),
        CommandOp::ToggleFeatures => Some(&mut canvas.show_features),
        CommandOp::ToggleFocusMap => Some(&mut canvas.focus.map),
        CommandOp::ToggleFocusPreview => Some(&mut canvas.focus.preview),
        CommandOp::ToggleDeadZones => Some(&mut canvas.companion.show_dead_zones),
        _ => None,
    } {
        *flag = !*flag;
    }
}

pub(super) fn apply_order_selected(editor: &mut Editor, forward: bool, extreme: bool) {
    if let Selection::Surface { id, .. } = editor.selection.clone() {
        if extreme {
            editor.send_surface(&id, forward);
        } else {
            editor.move_surface(&id, if forward { 1 } else { -1 });
        }
    }
}

pub(super) fn group_selected_surfaces(editor: &mut Editor) {
    let selected = editor.selected_surfaces();
    let Some(output) = selected
        .first()
        .and_then(|id| editor.project.surface(id))
        .map(|s| s.output.clone())
    else {
        return;
    };
    let members: Vec<String> = selected
        .into_iter()
        .filter(|id| {
            editor
                .project
                .surface(id)
                .is_some_and(|s| s.output == output)
        })
        .collect();
    let n = editor
        .project
        .groups
        .iter()
        .filter(|g| g.output == output)
        .count()
        + 1;
    editor.create_group(&output, &format!("Group {n}"), &members);
}
