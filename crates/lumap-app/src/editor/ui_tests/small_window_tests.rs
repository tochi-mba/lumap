//! The editor on a small laptop: a 1366x768 display at 200 % leaves 683x384 points, and the
//! smallest window has 640x400. Every button is in the window there, or scrolls into it.

#![allow(clippy::unwrap_used)]

use super::every_control_tests::{collect_controls, AuditControl};
use super::*;
use crate::editor::panels::dialogs::help_topics;
use crate::editor::panels::first_light::words::{NOT_NOW, START};
use crate::editor::panels::shell::{Workspace, END_BLACKOUT};
use crate::editor::panels::steps::game_kit::{film_kit, KIT_CLOSE, KIT_EXPORT};
use crate::editor::panels::DesignTab;
use crate::editor::window_size::SMALLEST;

const LAPTOP: [f32; 2] = [683.0, 384.0];
/// The same display with the largest text, which leaves fewer points still.
const LAPTOP_LARGER_TEXT: [f32; 2] = [525.0, 295.0];

fn sized(size: [f32; 2]) -> Harness<'static, LumapApp> {
    let mut h = Harness::builder()
        .with_size(egui::Vec2::from(size))
        .build_ui_state(
            |ui, app: &mut LumapApp| app.frame(ui),
            app(Editor::new(demo_project(), None)),
        );
    crate::theme::apply(&h.ctx);
    // Scrolling lands at once, so that each control takes a few frames and not a third of a second.
    h.ctx.all_styles_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    h.run_steps(3);
    h
}

fn window(size: [f32; 2]) -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, size.into()).expand(1.0)
}

/// Checks that the buttons called `names` are whole in the window as it stands, unscrolled.
fn in_view(h: &Harness<'static, LumapApp>, size: [f32; 2], what: &str, names: &[&str]) {
    for name in names {
        let at = h.get_by_label(name).rect();
        assert!(
            window(size).contains_rect(at),
            "{what} at {size:?}: {name:?} is cut off, {at:?}"
        );
    }
}

/// The controls that are not whole in the window, and are not after scrolling to them either.
fn out_of_reach(h: &mut Harness<'static, LumapApp>, size: [f32; 2]) -> Vec<String> {
    let window = window(size);
    let away: Vec<AuditControl> = collect_controls(h)
        .into_iter()
        .filter(|c| !window.contains_rect(c.rect))
        .collect();
    let mut lost = Vec::new();
    for c in away {
        // One of several with this name: the one that is out of the window now.
        let Some(which) = h
            .query_all_by_label(&c.name)
            .position(|n| !window.contains_rect(n.rect()))
        else {
            continue;
        };
        h.query_all_by_label(&c.name)
            .nth(which)
            .unwrap()
            .scroll_to_me();
        h.run_steps(4);
        let now = h.query_all_by_label(&c.name).nth(which).map(|n| n.rect());
        if !now.is_some_and(|r| window.contains_rect(r)) {
            lost.push(format!("{:?} {:?} {now:?}", c.role, c.name));
        }
    }
    lost
}

#[test]
fn the_top_bar_keeps_its_words_and_blackout_in_a_narrow_window() {
    let _settings = settings_guard();
    for size in [LAPTOP, SMALLEST] {
        let mut h = sized(size);
        for black in [false, true] {
            h.state_mut().editor.project.blackout = black;
            settle(&mut h);
            let blackout = if black { END_BLACKOUT } else { "Blackout" };
            let tabs = Workspace::ALL.map(|ws| h.get_by_label(ws.label()).rect());
            for pair in tabs.windows(2) {
                assert!((pair[0].center().y - pair[1].center().y).abs() < 2.0);
                assert!(pair[1].left() >= pair[0].right(), "{size:?}: {tabs:?}");
            }
            in_view(&h, size, "the top bar", &["Menu", "Go live"]);
            let seen: Vec<egui::Rect> = h.query_all_by_label(blackout).map(|n| n.rect()).collect();
            assert!(
                seen.iter().any(|r| r.center().y < 40.0
                    && r.left() >= tabs[4].right()
                    && window(size).contains_rect(*r)),
                "{size:?}: {blackout} at {seen:?} runs under {:?}",
                tabs[4]
            );
        }
    }
}

#[test]
fn starter_and_studio_are_in_the_menu_where_the_bar_has_no_room() {
    let _settings = settings_guard();
    let mut h = sized(LAPTOP);
    assert!(!h.state().panels.ui_mode.is_studio());
    assert!(h.query_by_label("Show more tools").is_none());
    menu(&mut h, "Menu", "Show more tools");
    assert!(h.state().panels.ui_mode.is_studio());
    menu(&mut h, "Menu", "Show fewer tools");
    assert!(!h.state().panels.ui_mode.is_studio());
}

#[test]
fn every_control_of_every_workspace_can_be_reached_on_a_small_laptop() {
    let _settings = settings_guard();
    let mut lost = Vec::new();
    for ws in Workspace::ALL {
        for tab in [DesignTab::Surfaces, DesignTab::Library] {
            if ws != Workspace::Design && tab == DesignTab::Library {
                continue;
            }
            let mut h = sized(LAPTOP);
            h.state_mut().panels.workspace = ws;
            h.state_mut().panels.design_tab = tab;
            settle(&mut h);
            let found = out_of_reach(&mut h, LAPTOP);
            lost.extend(found.into_iter().map(|c| format!("{ws:?}: {c}")));
        }
    }
    assert!(lost.is_empty(), "out of reach:\n{}", lost.join("\n"));
}

#[test]
fn every_sheet_keeps_its_buttons_in_a_small_window() {
    type Open = fn(&mut LumapApp);
    let sheets: [(&str, Open, &[&str]); 7] = [
        (
            "Recover autosave",
            |app| app.editor.recovery = Some(config_dir().join("missing.autosave.lumap")),
            &["Recover", "Discard"],
        ),
        (
            "Unsaved changes",
            |app| {
                app.editor.dirty = true;
                app.request(Pending::Close);
            },
            &["Save and quit", "Cancel", "Quit without saving"],
        ),
        (
            "Keyboard shortcuts",
            |app| app.panels.help = true,
            &["Close"],
        ),
        (
            "Save room spot",
            |app| app.panels.save_mapping_open = true,
            &["Save spot", "Cancel"],
        ),
        (
            "Game kit",
            |app| app.panels.game_kit = Some(lumap_session::stage_kit::KitPacks::ALL),
            &[KIT_EXPORT, KIT_CLOSE],
        ),
        (
            "Go live check",
            |app| app.panels.golive = true,
            &["Go live anyway", "Not yet"],
        ),
        (
            "Settings",
            |app| app.panels.settings_open = true,
            &["Close settings"],
        ),
    ];
    let _settings = settings_guard();
    for size in [LAPTOP, SMALLEST] {
        for (what, open, buttons) in sheets {
            let mut h = sized(size);
            open(h.state_mut());
            h.run_steps(6);
            in_view(&h, size, what, buttons);
        }
    }
}

#[test]
fn what_the_game_kit_says_scrolls_and_its_buttons_do_not() {
    let _settings = settings_guard();
    let mut h = sized(LAPTOP);
    h.state_mut().panels.game_kit = Some(lumap_session::stage_kit::KitPacks::ALL);
    h.run_steps(6);
    let before = h.get_by_label(KIT_EXPORT).rect();
    let roles = h.get_by_label("Surface roles").rect();
    assert!(
        roles.bottom() > before.top(),
        "there is more than fits: {roles:?}"
    );
    h.get_by_label("Surface roles").scroll_to_me();
    h.run_steps(4);
    let roles = h.get_by_label("Surface roles").rect();
    assert!(roles.bottom() <= before.top(), "{roles:?}");
    assert_eq!(h.get_by_label(KIT_EXPORT).rect(), before);
}

#[test]
fn the_film_kits_sheets_keep_their_buttons_in_a_small_window() {
    let _settings = settings_guard();
    for (way_in, buttons) in [
        (
            film_kit::FILM_KIT,
            [film_kit::FILM_KIT_EXPORT, film_kit::FILM_KIT_CLOSE],
        ),
        (
            film_kit::IMPORT_CREATOR_FILM,
            [film_kit::IMPORT_FILM_APPLY, film_kit::IMPORT_FILM_CLOSE],
        ),
    ] {
        let mut h = sized(LAPTOP);
        workspace(&mut h, "Interactive");
        if h.query_by_label(way_in).is_none() {
            click(&mut h, crate::editor::panels::steps::game::DEV_SECTION);
        }
        click(&mut h, way_in);
        h.run_steps(3);
        in_view(&h, LAPTOP, way_in, &buttons);
    }
}

#[test]
fn the_help_sheet_and_the_output_menu_keep_their_way_out() {
    let _settings = settings_guard();
    let mut h = sized(LAPTOP);
    // With a projector window open the guide's address comes as a code to scan.
    help_topics::open_target(
        &h.ctx,
        "Documentation",
        help_topics::DOCUMENTATION_TARGET,
        false,
        true,
    );
    h.run_steps(4);
    in_view(&h, LAPTOP, "the help sheet", &["Close"]);
    click(&mut h, "Close");
    assert!(!help_topics::is_sheet_open(&h.ctx));

    click(&mut h, "Output: Off");
    in_view(
        &h,
        LAPTOP,
        "the output menu",
        &["Close output menu", "Open Stage view"],
    );
}

#[test]
fn first_light_is_reached_and_left_on_a_small_laptop() {
    let _settings = settings_guard();
    let mut h = sized(LAPTOP);
    h.state_mut().settings = crate::settings::Settings::default();
    h.state_mut().panels.saved_mappings.clear();
    h.state_mut().panels.home = true;
    settle(&mut h);
    click(&mut h, START);
    assert!(h.state().panels.first_light.is_some());
    in_view(&h, LAPTOP, "first light", &[NOT_NOW]);
    let lost = out_of_reach(&mut h, LAPTOP);
    assert!(lost.is_empty(), "out of reach: {lost:?}");
}

#[test]
fn larger_text_can_be_made_smaller_again_on_a_small_laptop() {
    let _settings = settings_guard();
    let mut h = sized(LAPTOP_LARGER_TEXT);
    in_view(&h, LAPTOP_LARGER_TEXT, "the top bar", &["Menu", "Go live"]);
    menu(&mut h, "Menu", "Settings\u{2026}");
    in_view(&h, LAPTOP_LARGER_TEXT, "Settings", &["Close settings"]);
    h.get_by_label("Text size").scroll_to_me();
    h.run_steps(4);
    in_view(&h, LAPTOP_LARGER_TEXT, "Settings", &["Text size"]);
}

#[test]
fn blackout_takes_a_click_at_its_left_edge_in_the_narrowest_bar() {
    let _settings = settings_guard();
    for size in [SMALLEST, LAPTOP_LARGER_TEXT] {
        let mut h = sized(size);
        for black in [true, false] {
            let words = if black { "Blackout" } else { END_BLACKOUT };
            let button = h
                .query_all_by_label(words)
                .map(|n| n.rect())
                .find(|r| r.center().y < 40.0)
                .unwrap();
            // What is cut off on the screen takes no click.
            click_at(&mut h, button.left_center() + egui::vec2(3.0, 0.0));
            let now = h.state().editor.project.blackout;
            assert_eq!(now, black, "{words} at {button:?} in {size:?}");
        }
    }
}

#[test]
fn it_looks_wrong_is_no_taller_than_what_it_says() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.looks_wrong.open_fresh();
    h.run_steps(4);
    let window = h
        .get_by_role_and_label(Role::Window, "It looks wrong")
        .rect();
    assert!(window.height() < 800.0, "{window:?} in a window of 900");
}

#[test]
fn larger_text_never_asks_for_a_window_wider_than_the_display() {
    let _settings = settings_guard();
    let ctx = egui::Context::default();
    let mut app = app(Editor::new(demo_project(), None));
    app.settings.text_size = crate::settings::TextSize::Larger;
    let mut told = Vec::new();
    for _ in 0..5 {
        let mut input = egui::RawInput::default();
        let info = input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        info.native_pixels_per_point = Some(2.0);
        // As eframe does it: in points of the text size of the frame before.
        info.monitor_size = Some(egui::Vec2::from(LAPTOP) / ctx.zoom_factor());
        let out = ctx.run_ui(input, |ui| app.size_the_text(ui.ctx()));
        for command in &out.viewport_output[&egui::ViewportId::ROOT].commands {
            if let egui::ViewportCommand::MinInnerSize(size) = command {
                told.push(size.x * ctx.zoom_factor());
            }
        }
    }
    assert!(!told.is_empty(), "the smallest size is told");
    assert!(told.iter().all(|w| *w <= LAPTOP[0] + 0.5), "{told:?}");
    assert!(told.last().unwrap() > &SMALLEST[0], "{told:?}");
}
