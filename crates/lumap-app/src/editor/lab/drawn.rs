//! A projector's picture without its window: `GET /lab/projector/<id>.png` asks the window for
//! a screenshot, which needs the window to paint. With the editor minimised, eframe paints
//! nothing, so the answer is drawn instead by the reference renderer (the same maths the
//! graphics card is tested against), off the frame. What it leaves out are the editor's own
//! marks on the wall: handles, the hand cursor, identify numbers.
//!
//! A shared screen's pixels never leave this computer in a lab picture (docs/design/screens.md):
//! while the show has a screen source, a projector's picture is always drawn here, each screen
//! a dark card with its name, and the editor's own picture (`GET /lab/ui.png`) is withheld while
//! a screen is uncovered or the screen picker is open. There is no switch that lets them out.

use super::images;
use crate::editor::helpers::scene_for;
use crate::editor::LumapApp;
use lumap_control::lab::{Pending, Reply};

/// Stands for the title of a window in what the lab is told of the editor.
const TITLE_KEPT: &str = "(the title of a window)";

/// True when the show has a shared screen (covered or not): a projector's lab picture is then
/// drawn with each screen replaced, never photographed from its window.
#[must_use]
pub fn has_screen(editor: &crate::editor::Editor) -> bool {
    editor
        .project
        .sources
        .iter()
        .any(|s| matches!(s.kind, lumap_core::project::SourceKind::Screen(_)))
}

/// Why the editor's own picture may not leave this computer now, or `None` when it may: the
/// editor's previews show an uncovered screen's pixels, and the picker shows other windows.
#[must_use]
pub fn ui_picture_withheld(editor: &crate::editor::Editor) -> Option<String> {
    if editor.screens.picker.open {
        return Some(
            "The screen picker is open and shows this computer's windows, so the editor's \
             picture is not sent. Close the picker and ask again."
                .into(),
        );
    }
    if editor.screens.back.titles().next().is_some() {
        return Some(
            "The editor names windows open on this computer, so its picture is not sent. Show \
             them again or leave them off, and ask again."
                .into(),
        );
    }
    let uncovered = editor.project.sources.iter().find_map(|s| match &s.kind {
        lumap_core::project::SourceKind::Screen(sc) if !editor.cover_screens.is_covered(&s.id) => {
            Some(sc.called.clone())
        }
        _ => None,
    })?;
    Some(format!(
        "The shared screen {uncovered} would show in the editor's picture, so it is not sent. \
         Cover the screens (Cover all) and ask again."
    ))
}

/// `tree` without the titles of windows the editor offers to show again or lists in the open
/// window picker: they are for the person at this computer only. A title that appears as part of a
/// longer label or value is masked too.
#[must_use]
pub fn without_titles(
    editor: &crate::editor::Editor,
    mut tree: Vec<super::plugin::Widget>,
) -> Vec<super::plugin::Widget> {
    let picker_titles = editor
        .screens
        .picker
        .open
        .then_some(editor.screens.picker.catalog.windows.as_slice())
        .into_iter()
        .flatten()
        .map(|w| w.title.as_str());
    let mut titles: Vec<&str> = editor
        .screens
        .back
        .titles()
        .chain(picker_titles)
        .filter(|t| !t.trim().is_empty())
        .collect();
    if titles.is_empty() {
        return tree;
    }
    titles.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    titles.dedup();
    for widget in &mut tree {
        if let Some(masked) = mask_titles(&widget.label, &titles) {
            widget.label = masked;
        }
        if let Some(value) = widget.value.as_mut() {
            if let Some(masked) = mask_titles(value, &titles) {
                *value = masked;
            }
        }
    }
    tree
}

/// Replaces every occurrence of any title in `titles` (longest-first, non-blank) within `text`
/// with [`TITLE_KEPT`], returning `None` when nothing matched. Scans left-to-right without
/// re-scanning emitted placeholders.
fn mask_titles(text: &str, titles: &[&str]) -> Option<String> {
    if text.is_empty() {
        return None;
    }
    let mut out: Option<String> = None;
    let mut pos = 0;
    while pos < text.len() {
        let rest = &text[pos..];
        if let Some(title) = titles.iter().find(|t| rest.starts_with(**t)) {
            let buf = out.get_or_insert_with(|| {
                let mut s = String::with_capacity(text.len());
                s.push_str(&text[..pos]);
                s
            });
            buf.push_str(TITLE_KEPT);
            pos += title.len();
        } else {
            let Some(ch) = rest.chars().next() else {
                break;
            };
            if let Some(buf) = out.as_mut() {
                buf.push(ch);
            }
            pos += ch.len_utf8();
        }
    }
    out
}

/// Answers `pending` with projector `id`'s picture, drawn off the frame.
pub fn answer(app: &mut LumapApp, id: &str, pending: Pending) {
    let screens: std::collections::HashMap<String, (String, bool)> = app
        .editor
        .project
        .sources
        .iter()
        .filter_map(|s| match &s.kind {
            lumap_core::project::SourceKind::Screen(sc) => Some((
                s.id.clone(),
                (
                    sc.called.clone(),
                    app.editor.cover_screens.is_covered(&s.id),
                ),
            )),
            _ => None,
        })
        .collect();
    answer_with_screens(
        app,
        id,
        pending,
        |sid| screens.contains_key(sid),
        |sid| screens.get(sid).is_some_and(|(_, covered)| *covered),
        |sid| {
            screens
                .get(sid)
                .map_or_else(|| "Screen".to_string(), |(called, _)| called.clone())
        },
    );
}

/// Answers `pending` with projector `id`'s picture, redacting both personal media and any
/// screen sources as dark cards with their names so zero screen pixels leave the computer.
pub fn answer_with_screens(
    app: &mut LumapApp,
    id: &str,
    pending: Pending,
    is_screen: impl Fn(&str) -> bool,
    is_covered: impl Fn(&str) -> bool,
    label_for: impl Fn(&str) -> String,
) {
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
    let mutable_scene = std::sync::Arc::make_mut(&mut scene);
    crate::editor::state::companion_view::hide_personal_media(&app.editor, mutable_scene);
    crate::editor::state::companion_view::redact_screens_in_scene(
        mutable_scene,
        is_screen,
        is_covered,
        label_for,
        true,
        false,
    );
    std::thread::spawn(move || {
        let img = lumap_render::software::render_at(&scene, w, h);
        pending.reply(images::png_reply(w, h, img.into_raw()));
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_control::lab::{LabRequest, Pending, Reply};
    use lumap_core::project::{demo_project, GeneratorKind, Source, SourceKind};
    use lumap_sources::Frame;
    use std::time::Duration;

    #[test]
    fn lab_projector_png_redacts_private_images_until_shared() {
        let mut proj = demo_project();
        proj.outputs[0].width = 64;
        proj.outputs[0].height = 36;
        let dir = tempfile::tempdir().unwrap();
        let img_path = dir.path().join("private.png");
        let mut raw = image::RgbaImage::new(16, 16);
        for p in raw.pixels_mut() {
            *p = image::Rgba([240, 20, 20, 255]);
        }
        raw.save(&img_path).unwrap();
        proj.sources.push(Source {
            id: "priv".into(),
            kind: SourceKind::Image {
                path: img_path.to_string_lossy().into_owned(),
            },
        });
        proj.sources.push(Source {
            id: "gen".into(),
            kind: SourceKind::Generator {
                pattern: GeneratorKind::Caustics,
                speed: 1.0,
                color: [0.0, 0.9, 1.0, 1.0],
                audio_reactive: false,
                beats_per_cycle: None,
                dial: None,
                restart_token: 0,
                own: lumap_core::project::LookTuning::default(),
            },
        });
        proj.surfaces[0].source = "priv".into();
        if proj.surfaces.len() > 1 {
            proj.surfaces[1].source = "gen".into();
        }
        let mut editor = Editor::new(proj, None);
        editor.open_new_sources();
        let out_id = editor.project.outputs[0].id.clone();

        // When share_assistant_media is false, scene inspection replaces personal media pixels
        // (Image, PhotoFrame widget, and Camera source); when true, original pixels appear.
        let mut app = crate::editor::ui_tests::app(editor);
        app.editor.sources.insert(
            "priv".into(),
            Box::new(lumap_sources::StaticSource(std::sync::Arc::new(
                Frame::solid(16, 16, [240, 20, 20, 255]),
            ))),
        );
        app.editor.sources.poll_one("priv");
        for kind in [
            SourceKind::Image {
                path: img_path.to_string_lossy().into_owned(),
            },
            SourceKind::Widget(lumap_core::project::WidgetConfig::preset(
                lumap_core::project::WidgetKind::PhotoFrame,
            )),
            SourceKind::Camera {
                device: String::new(),
            },
        ] {
            app.editor
                .project
                .sources
                .iter_mut()
                .find(|s| s.id == "priv")
                .unwrap()
                .kind = kind;
            app.editor.share_assistant_media = false;
            let (pending, rx) = Pending::new(LabRequest::Projector { id: out_id.clone() });
            answer(&mut app, &out_id, pending);
            let Reply::Png(bytes) = rx.recv_timeout(Duration::from_secs(3)).unwrap() else {
                panic!("expected PNG reply");
            };
            let decoded = image::load_from_memory(&bytes).unwrap().to_rgba8();
            assert!(!decoded
                .pixels()
                .any(|p| p[0] > 210 && p[1] < 40 && p[2] < 40));

            app.editor.share_assistant_media = true;
            let (pending2, rx2) = Pending::new(LabRequest::Projector { id: out_id.clone() });
            answer(&mut app, &out_id, pending2);
            let Reply::Png(bytes2) = rx2.recv_timeout(Duration::from_secs(3)).unwrap() else {
                panic!("expected PNG reply");
            };
            let decoded2 = image::load_from_memory(&bytes2).unwrap().to_rgba8();
            assert!(decoded2.pixels().any(|p| p[0] > 180 && p[1] < 60));
        }
    }

    /// Takes `request` through the lab the way `--lab` does: submitted, then one frame.
    fn through_the_lab(
        app: &mut LumapApp,
        request: LabRequest,
    ) -> std::sync::mpsc::Receiver<Reply> {
        let rx = app.lab.submit(request);
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(app, &egui::Context::default(), std::time::Instant::now());
        let shot_asked = lab
            .waits
            .iter()
            .any(|w| matches!(w, super::super::Wait::Shot { .. }));
        app.lab = lab;
        assert!(
            !shot_asked,
            "a screenshot was asked for: its pixels would carry the shared screen"
        );
        rx
    }

    #[test]
    fn lab_and_wall_pictures_redact_screens_and_cover_them_black() {
        let mut proj = demo_project();
        proj.outputs[0].width = 64;
        proj.outputs[0].height = 36;
        (proj.outputs[0].blend, proj.surfaces[0].crop) = Default::default();
        proj.sources.push(Source {
            id: "film-screen".into(),
            kind: SourceKind::Screen(lumap_core::project::ScreenShare {
                called: "Film".into(),
                ..Default::default()
            }),
        });
        proj.surfaces[0].source = "film-screen".into();
        let mut editor = Editor::new(proj, None);
        editor.open_new_sources();
        let out_id = editor.project.outputs[0].id.clone();

        let mut app = crate::editor::ui_tests::app(editor);
        // Media shared with assistants and the projector's window open: the old way photographed
        // the window, shared screen and all.
        app.editor.share_assistant_media = true;
        if !app.editor.open_outputs.contains(&out_id) {
            app.editor.open_outputs.push(out_id.clone());
        }
        app.editor.sources.insert(
            "film-screen".into(),
            Box::new(lumap_sources::StaticSource(std::sync::Arc::new(
                Frame::solid(16, 16, [250, 20, 20, 255]),
            ))),
        );
        app.editor.sources.poll_one("film-screen");

        // GET /lab/projector/<id>.png: drawn here, the screen a dark card (zero red pixels).
        let rx = through_the_lab(&mut app, LabRequest::Projector { id: out_id.clone() });
        let Reply::Png(bytes) = rx.recv_timeout(Duration::from_secs(10)).unwrap() else {
            panic!("expected PNG reply");
        };
        let decoded = image::load_from_memory(&bytes).unwrap().to_rgba8();
        assert!(!decoded.pixels().any(|p| p[0] > 180 && p[1] < 60));

        // GET /lab/ui.png: the editor's previews would show the uncovered screen, so it is not sent.
        let rx = through_the_lab(&mut app, LabRequest::Ui);
        match rx.recv_timeout(Duration::from_secs(3)).unwrap() {
            Reply::Error(409, why) => assert!(why.contains("Film"), "{why}"),
            other => panic!("expected a refusal, got {other:?}"),
        }
        // Covered, the editor draws it black: its picture may be taken.
        app.editor.cover_screens.cover_all = true;
        let _ui = app.lab.submit(LabRequest::Ui);
        let mut lab = std::mem::take(&mut app.lab);
        lab.tick(
            &mut app,
            &egui::Context::default(),
            std::time::Instant::now(),
        );
        assert!(lab
            .waits
            .iter()
            .any(|w| matches!(w, super::super::Wait::Shot { .. })));
        app.lab = lab;
        app.editor.cover_screens.cover_all = false;

        // On the wall output, covering a screen turns its draw plain black (zero red pixels).
        let mut wall_scene = (*scene_for(&mut app.editor, &out_id).unwrap()).clone();
        crate::editor::state::companion_view::redact_screens_in_scene(
            &mut wall_scene,
            |id| id == "film-screen",
            |id| id == "film-screen",
            |_| "Film".to_string(),
            false,
            false,
        );
        let wall_img = lumap_render::software::render_at(&wall_scene, 64, 36);
        assert!(wall_img.pixels().all(|p| p.0 == [0, 0, 0, 255]));
    }

    fn widget(label: &str, value: Option<&str>) -> super::super::plugin::Widget {
        super::super::plugin::Widget {
            role: "Button".into(),
            label: label.into(),
            value: value.map(str::to_owned),
            rect: [0.0, 0.0, 100.0, 40.0],
            enabled: true,
            node_id: None,
        }
    }

    #[test]
    fn without_titles_masks_picker_catalog_and_substrings() {
        use lumap_sources::live_input::screens::FakeScreenBackend;

        let mut editor = Editor::new(demo_project(), None);
        editor.screens.picker.catalog.windows = vec![
            FakeScreenBackend::sample_window(1, 10, "mail.exe", "Private letter - Mail"),
            FakeScreenBackend::sample_window(2, 11, "mail.exe", "Mail"),
            FakeScreenBackend::sample_window(3, 12, "app.exe", "window"),
            FakeScreenBackend::sample_window(4, 13, "app.exe", "title"),
            FakeScreenBackend::sample_window(5, 14, "app.exe", "   "),
        ];
        let tree = vec![
            widget("Private letter - Mail", None),
            widget("Open Private letter - Mail now", Some("Re: Mail")),
            widget("My window title", None),
            widget("Café Mail", None),
            widget("Cancel", Some("Whole displays (2)")),
        ];

        // While closed, a stale catalogue does not mask labels.
        editor.screens.picker.open = false;
        assert_eq!(without_titles(&editor, tree.clone()), tree);

        // While open, exact matches, substrings, values, and overlaps are masked without
        // re-scanning emitted placeholders or letting blank titles match everything.
        editor.screens.picker.open = true;
        let masked = without_titles(&editor, tree);
        assert_eq!(masked[0].label, TITLE_KEPT);
        assert_eq!(masked[1].label, format!("Open {TITLE_KEPT} now"));
        assert_eq!(
            masked[1].value.as_deref(),
            Some("Re: (the title of a window)")
        );
        assert_eq!(masked[2].label, format!("My {TITLE_KEPT} {TITLE_KEPT}"));
        assert_eq!(masked[3].label, format!("Café {TITLE_KEPT}"));
        assert_eq!(masked[4].label, "Cancel");
        assert_eq!(masked[4].value.as_deref(), Some("Whole displays (2)"));
    }

    fn pump_picker_until(
        app: &mut LumapApp,
        ctx: &egui::Context,
        monitors: &[lumap_session::displays::MonitorInfo],
        thumbs: &mut crate::editor::thumbs::Thumbnails,
        rx: &std::sync::mpsc::Receiver<Reply>,
    ) -> Reply {
        use crate::editor::panels::steps::screens_picker::show_picker_window;
        {
            let mut lab = std::mem::take(&mut app.lab);
            lab.tick(app, ctx, std::time::Instant::now());
            app.lab = lab;
        }
        for _ in 0..20 {
            let raw = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 640.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(raw, |ui| {
                show_picker_window(
                    ui.ctx(),
                    &mut app.editor,
                    monitors,
                    Some(r"\\.\DISPLAY1"),
                    thumbs,
                );
            });
            out.textures_delta.clear();
            {
                let mut lab = std::mem::take(&mut app.lab);
                lab.tick(app, ctx, std::time::Instant::now());
                app.lab = lab;
            }
            if let Ok(reply) = rx.try_recv() {
                return reply;
            }
        }
        panic!("lab request did not complete within 20 frames");
    }

    #[test]
    #[allow(clippy::cast_possible_truncation)]
    fn lab_tree_hides_picker_window_title_and_click_at_selects_row() {
        use lumap_control::lab::UiEvent;
        use lumap_session::displays::MonitorInfo;
        use lumap_sources::live_input::screens::{
            FakeScreenBackend, ScreenBackend, ScreenRuntime, ScreenTarget,
        };
        use std::sync::Arc;

        let win = FakeScreenBackend::sample_window(10, 100, "notepad.exe", "Private letter");
        let d1 = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
        let fake = Arc::new(FakeScreenBackend::new(vec![win], vec![d1]));
        let rt = ScreenRuntime::new(fake as Arc<dyn ScreenBackend>);
        let proj = demo_project();
        let (sources, _) = lumap_sources::SourceSet::open_with_screens(
            &proj,
            std::path::Path::new("."),
            &lumap_sources::live_input::camera::backend(),
            &rt,
        );
        let mut editor = Editor::new(proj, None);
        editor.sources = sources;
        let target_surface = editor.project.surfaces[0].id.clone();
        editor.open_screen_picker(vec![target_surface], None, None);

        let monitors = vec![MonitorInfo {
            name: r"\\.\DISPLAY1".into(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
        }];
        let mut app = crate::editor::ui_tests::app(editor);
        let ctx = egui::Context::default();
        crate::theme::apply(&ctx);
        let mut thumbs = crate::editor::thumbs::Thumbnails::default();

        let rx = app.lab.submit(LabRequest::UiTree);
        let Reply::Json(body) = pump_picker_until(&mut app, &ctx, &monitors, &mut thumbs, &rx)
        else {
            panic!("expected JSON tree reply");
        };
        let dumped = body.to_string();
        assert!(dumped.contains(TITLE_KEPT), "{dumped}");
        assert!(!dumped.contains("Private letter"), "{dumped}");

        let row = body["widgets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["label"].as_str() == Some(TITLE_KEPT))
            .expect("masked picker row in tree");
        assert_eq!(row["role"].as_str(), Some("Button"));
        let rect = row["rect"].as_array().unwrap();
        let x = f64::midpoint(rect[0].as_f64().unwrap(), rect[2].as_f64().unwrap()) as f32;
        let y = f64::midpoint(rect[1].as_f64().unwrap(), rect[3].as_f64().unwrap()) as f32;

        let click_rx = app
            .lab
            .submit(LabRequest::UiInput(UiEvent::ClickAt { x, y }));
        let Reply::Json(_) = pump_picker_until(&mut app, &ctx, &monitors, &mut thumbs, &click_rx)
        else {
            panic!("expected JSON click reply");
        };
        assert_eq!(
            app.editor.screens.picker.selected,
            Some(ScreenTarget::Window { hwnd: 10, pid: 100 })
        );
    }
}
