//! A projector's picture without its window: `GET /lab/projector/<id>.png` asks the window for
//! a screenshot, which needs the window to paint. With the editor minimised, eframe paints
//! nothing, so the answer is drawn instead by the reference renderer (the same maths the
//! graphics card is tested against), off the frame. What it leaves out are the editor's own
//! marks on the wall: handles, the hand cursor, identify numbers.

use super::images;
use crate::editor::helpers::scene_for;
use crate::editor::LumapApp;
use lumap_control::lab::{Pending, Reply};

/// Answers `pending` with projector `id`'s picture, drawn off the frame.
pub fn answer(app: &mut LumapApp, id: &str, pending: Pending) {
    let Some(output) = app.editor.project.output(id) else {
        pending.reply(Reply::Error(404, format!("No projector {id}.")));
        return;
    };
    let (w, h) = (output.width, output.height);
    // While a scan runs, its projector shows the pattern and every other one black.
    if let Some((showing, frame)) = &app.editor.scan_pattern {
        let frame = if showing == id {
            std::sync::Arc::clone(frame)
        } else {
            std::sync::Arc::new(lumap_sources::Frame::solid(w, h, [0, 0, 0, 255]))
        };
        std::thread::spawn(move || {
            pending.reply(images::png_reply(
                frame.width,
                frame.height,
                frame.rgba.clone(),
            ));
        });
        return;
    }
    let Some(mut scene) = scene_for(&mut app.editor, id) else {
        pending.reply(Reply::Error(
            500,
            format!("{id}'s picture could not be made."),
        ));
        return;
    };
    crate::editor::state::companion_view::hide_personal_media(
        &app.editor,
        std::sync::Arc::make_mut(&mut scene),
    );
    std::thread::spawn(move || {
        let img = lumap_render::software::render_at(&scene, w, h);
        pending.reply(images::png_reply(w, h, img.into_raw()));
    });
}
