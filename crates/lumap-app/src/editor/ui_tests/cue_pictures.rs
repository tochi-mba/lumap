//! Pictures of working on a show that runs itself, from a made-up show: to look at after a
//! change, not a check. They are drawn only when `LUMAP_PICTURES` names a folder for them.

use super::context_menu_tests::{item, right_click_at};
use super::*;

/// The demo with a made show of a minute, on Perform.
fn made_show() -> Harness<'static, LumapApp> {
    let mut editor = Editor::new(demo_project(), None);
    editor.make_show(60.0);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 1000.0))
        .renderer(egui_kittest::wgpu::WgpuTestRenderer::default())
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Perform");
    h
}

/// Where the card of the cue called `name` is, brought into view.
fn card(h: &mut Harness<'static, LumapApp>, name: &str) -> egui::Pos2 {
    for _ in 0..2 {
        h.get_all_by_label(name).last().unwrap().scroll_to_me();
        h.run_steps(20);
    }
    let rect = h.get_all_by_label(name).last().unwrap().rect();
    rect.center()
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_working_on_a_show_that_runs_itself() {
    let Some(dir) = std::env::var_os("LUMAP_PICTURES").map(PathBuf::from) else {
        return;
    };
    let _settings = settings_guard();
    std::fs::create_dir_all(&dir).unwrap();
    let save = |h: &mut Harness<'static, LumapApp>, name: &str| {
        h.run_steps(3);
        let picture = h.render().unwrap();
        picture.save(dir.join(format!("{name}.png"))).unwrap();
    };
    let mut h = made_show();
    // Stored ten seconds and a bit into the show that plays.
    let now = h.state().editor.sources.time();
    h.state_mut().editor.cue_go(0, now - 10.2);
    h.run_steps(3);
    h.state_mut().editor.store_cue("My own look", 1.0);
    h.run_steps(3);
    card(&mut h, "My own look");
    save(&mut h, "01 a look stored while the show plays");

    let at = card(&mut h, "My own look");
    right_click_at(&mut h, at);
    save(&mut h, "02 the menu of a cue, with Wait here for GO");
    item(&mut h, crate::editor::panels::steps::cue_menu::WAIT);
    let now = h.state().editor.sources.time();
    let mine = h.state().editor.selected_cue.unwrap();
    h.state_mut().editor.cue_go(mine, now - 60.0);
    h.run_steps(3);
    card(&mut h, "My own look");
    save(&mut h, "03 the show and its song wait for GO");

    // Made again while the first one is on.
    h.state_mut().editor.make_show(90.0);
    h.run_steps(3);
    let note = h.state().editor.new_show_note().unwrap();
    card(&mut h, &note);
    save(&mut h, "04 a new show waits for the one that is on");
}
