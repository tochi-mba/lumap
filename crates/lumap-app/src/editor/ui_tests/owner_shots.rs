//! Pictures for the owner (never committed).
use super::*;
use crate::editor::panels::shell::Workspace;

fn page(editor: Editor) -> Harness<'static, LumapApp> {
    page_at(editor, 1.0)
}

/// The page in a window of 1280x760 with everything `zoom` times as large.
fn page_at(editor: Editor, zoom: f32) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1280.0, 760.0) / zoom)
        .with_pixels_per_point(1.25 * zoom)
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    let display = |n: i32| MonitorInfo {
        name: format!(r"\\.\DISPLAY{n}"),
        x: (n - 1) * 1920,
        y: 0,
        width: 1920,
        height: 1080,
        scale: if n == 1 { 1.25 } else { 1.0 },
    };
    h.state_mut().monitors = (1..=2).map(display).collect();
    h.state_mut().editor_monitor = Some(r"\\.\DISPLAY1".into());
    h.run_steps(6);
    h
}

fn shot(h: &mut Harness<'static, LumapApp>, name: &str) {
    h.run_steps(30);
    let dir = PathBuf::from(std::env::var("LUMAP_SHOTS").unwrap());
    let when = std::env::var("LUMAP_WHEN").unwrap();
    h.render()
        .unwrap()
        .save(dir.join(format!("{name} {when}.png")))
        .unwrap();
}

#[test]
#[ignore = "pictures"]
fn owner_shots() {
    let _settings = settings_guard();
    let mut h = page(Editor::new(demo_project(), None));
    h.state_mut().panels.home = true;
    shot(&mut h, "01 welcome page");

    let mut h = page(Editor::new(demo_project(), None));
    std::fs::write("friday.lumap.toml.autosave", "x").unwrap();
    h.state_mut().editor.recovery = Some("friday.lumap.toml.autosave".into());
    shot(&mut h, "02 recover an autosave");
    std::fs::remove_file("friday.lumap.toml.autosave").unwrap();

    let mut h = page(Editor::new(lumap_core::project::Project::default(), None));
    h.state_mut().panels.golive = true;
    shot(&mut h, "03 go live check with its fix buttons");

    let mut h = page(Editor::new(demo_project(), None));
    h.state_mut().panels.workspace = Workspace::Perform;
    let mut entry = lumap_core::playlist::PlaylistEntry::new("friday.lumap.toml");
    entry.record = true;
    h.state_mut().panels.playlist.playlist.add_entry(entry);
    h.run_steps(6);
    shot(&mut h, "04 recording card and playlist");
    h.state_mut().panels.settings_open = true;
    h.run_steps(6);
    h.get_by_label("Recordings folder").scroll_to_me();
    shot(&mut h, "05 recording in settings");

    let mut h = page(Editor::new(demo_project(), None));
    h.state_mut().panels.workspace = Workspace::Rig;
    h.state_mut().editor.selection = Selection::Output("left".into());
    shot(&mut h, "06 projector inspector");

    // A colour being chosen, in the inspector of a piece of plain colour.
    let mut project = demo_project();
    project.sources.push(
        toml::from_str("id = \"amber\"\nkind = \"solid\"\ncolor = [0.9, 0.5, 0.1, 1.0]\n").unwrap(),
    );
    let mut h = page(Editor::new(project, None));
    h.state_mut().panels.workspace = Workspace::Design;
    h.state_mut().editor.selection = Selection::Source("amber".into());
    h.run_steps(10);
    let colour = h.query_all_by_label("Colour").last().map(|n| n.click());
    if colour.is_some() {
        shot(&mut h, "07 choosing a colour");
    }

    // What is on the wall, above the canvas and on the live console.
    let mut project = demo_project();
    project.master = 0.0;
    let mut h = page(Editor::new(project, None));
    h.state_mut().panels.workspace = Workspace::Design;
    h.state_mut().editor.open_outputs = vec!["left".into()];
    shot(&mut h, "08 nothing to see and why");
    let mut h = page(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    h.state_mut().editor.project.blackout = true;
    shot(&mut h, "09 live console in a blackout");
    let mut h = page_at(Editor::new(demo_project(), None), 1.3);
    h.state_mut().panels.workspace = Workspace::Design;
    shot(&mut h, "10 the largest text");
}
