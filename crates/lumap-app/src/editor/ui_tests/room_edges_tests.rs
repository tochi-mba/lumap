//! Light on the room's edges in the library: pointing shows the place on the photo, on the
//! canvas and on the wall, and a click switches the light. The room is a drawn one
//! (`lumap_vision::testroom`), so its pictures can be shown to anybody.

use super::pad_pictures::{folder, with_the_shows_renderer};
use super::*;
use crate::editor::panels::steps::content_features::TITLE;
use egui_kittest::wgpu::WgpuTestRenderer;
use lumap_core::project::Project;
use lumap_session::scan::{drawn_scan, ScanData};
use lumap_session::state::room_edges::{EdgeLight, EdgeRow};
use lumap_vision::testroom::{DrawnRoom, DrawnScan};

/// The demo show on projectors the size the drawn room's scan was made at.
fn show() -> Project {
    let mut p = demo_project();
    for o in &mut p.outputs {
        (o.width, o.height) = DrawnRoom::shelves(0.0).small().projector.size;
    }
    p
}

/// The drawn room scanned by a projector that hangs four degrees off level. Made once.
fn scan(projector: &str) -> ScanData {
    static ROOM: std::sync::OnceLock<DrawnScan> = std::sync::OnceLock::new();
    let room = ROOM.get_or_init(|| DrawnRoom::shelves(4.0).small().scan());
    drawn_scan(projector, room.clone())
}

/// Puts a scan in the editor as a finished one is: the show knows its folder.
fn put(editor: &mut Editor, scan: ScanData) {
    let out = editor.project.output_mut(&scan.projector).unwrap();
    out.scan = Some(scan.folder.to_string_lossy().into_owned());
    editor.scans.put(scan);
}

fn library(mut h: Harness<'static, LumapApp>) -> Harness<'static, LumapApp> {
    // The check that the projector still stands where it was needs the wall, and has had it.
    h.state_mut().live.placed_checked_for_show = true;
    design_library(&mut h);
    h.state_mut().panels.library.filter =
        crate::editor::panels::steps::content::Filter::RoomEffects;
    settle(&mut h);
    h
}

fn on_edges() -> Harness<'static, LumapApp> {
    let mut editor = Editor::new(show(), None);
    put(&mut editor, scan("left"));
    library(harness(editor))
}

fn rows(h: &Harness<'static, LumapApp>) -> Vec<EdgeRow> {
    h.state().editor.room_edges()
}

/// The first edge the scan vouches for.
fn first(h: &Harness<'static, LumapApp>) -> EdgeRow {
    rows(h)
        .into_iter()
        .find(|r| r.sure && !r.keep_dark)
        .unwrap()
}

/// What the canvas shows while `row` is pointed at.
fn preview_of(row: &EdgeRow) -> crate::editor::canvas::PressPreview {
    crate::editor::canvas::PressPreview {
        output: row.projector.clone(),
        outline: row.quad.to_vec(),
        words: row.name.clone(),
    }
}

fn switch(row: &EdgeRow) -> String {
    format!("Light on {}", row.name)
}

/// The names of everything on screen that `want` picks.
fn named(h: &Harness<'static, LumapApp>, want: impl Fn(&str) -> bool) -> Vec<String> {
    use egui_kittest::kittest::NodeT as _;
    h.root()
        .children_recursive()
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| want(l))
        .collect()
}

/// Brings `label` into view and returns where it is.
fn into_view(h: &mut Harness<'static, LumapApp>, label: &str) -> egui::Rect {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(25);
    // Wrapped library rows can move again after the first scroll.
    h.get_by_label(label).scroll_to_me();
    h.run_steps(24);
    h.get_by_label(label).rect()
}

/// Where the middle of `row` is on the photo on screen.
fn on_photo(h: &mut Harness<'static, LumapApp>, row: &EdgeRow) -> egui::Pos2 {
    let label = format!("Photo of your room with its edges, {}", row.projector);
    let whole = into_view(h, &label);
    let scan = h.state().editor.scans.get(&row.projector).unwrap();
    let [l, t, r, b] = scan.lit_frame();
    let photo = scan.camera_photo();
    let wide = (r - l) * f64::from(photo.width) / ((b - t) * f64::from(photo.height));
    let high = whole.height();
    let picture =
        egui::Rect::from_center_size(whole.center(), egui::vec2(high * wide as f32, high));
    let n = row.seen.len() as f64;
    let at = row.seen.iter().fold([0.0, 0.0], |a, p| {
        [
            a[0] + (p.x - l) / (r - l) / n,
            a[1] + (p.y - t) / (b - t) / n,
        ]
    });
    picture.min + egui::vec2(at[0] as f32, at[1] as f32) * picture.size()
}

#[test]
fn a_click_on_a_row_lights_the_edge_and_the_same_click_takes_it_off() {
    let mut h = on_edges();
    let before = h.state().editor.project.clone();
    let row = first(&h);
    click(&mut h, &switch(&row));
    let lit = first(&h);
    assert_eq!(lit.name, row.name, "the row stays where it is");
    let EdgeLight::On { surface, .. } = &lit.light else {
        panic!("{:?}", lit.light);
    };
    assert!(matches!(
        &h.state().editor.selection,
        Selection::Surface { id, .. } if id == surface
    ));
    // Its look is on the row, and can be changed there.
    let look = format!("Look of the light on {}: Soft warm light", row.name);
    click(&mut h, &look);
    click(&mut h, "Bright white line");
    assert!(h
        .query_by_label(&format!(
            "Look of the light on {}: Bright white line",
            row.name
        ))
        .is_some());
    click(&mut h, &switch(&row));
    assert_eq!(h.state().editor.project, before);
}

// The wall fade uses Instant, independent of the harness frame clock.
fn wait_for_glow_to_fade(h: &mut Harness<'static, LumapApp>) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    h.step();
    while !h.state().editor.edge_glow_on("left").is_empty() && std::time::Instant::now() < deadline
    {
        std::thread::sleep(std::time::Duration::from_millis(16));
        h.step();
    }
}

#[test]
fn pointing_at_a_row_or_at_the_photo_shows_the_place_everywhere() {
    let mut h = on_edges();
    h.state_mut().editor.open_outputs.push("left".into());
    settle(&mut h);
    let row = first(&h);
    let at = into_view(&mut h, &switch(&row)).center();
    h.hover_at(at);
    h.run_steps(40);
    let here = Some(preview_of(&row));
    assert_eq!(h.state().canvas.preview, here);
    let glow = h.state().editor.edge_glow_on("left");
    assert_eq!(glow.len(), 1);
    assert_eq!(glow[0].0, row.quad);
    // Gone by itself once nothing is pointed at.
    h.hover_at(egui::pos2(2.0, 2.0));
    wait_for_glow_to_fade(&mut h);
    assert_eq!(h.state().canvas.preview, None);
    assert!(h.state().editor.edge_glow_on("left").is_empty());
    // The outline on the photo is the row.
    let on = on_photo(&mut h, &row);
    h.hover_at(on);
    h.run_steps(3);
    assert_eq!(h.state().canvas.preview, here);
    let before = h.state().editor.project.clone();
    click_at(&mut h, on);
    assert!(first(&h).light.is_on());
    click_at(&mut h, on);
    assert_eq!(h.state().editor.project, before);
}

/// One way the glow on the wall has to end.
type End = fn(&mut Harness<'static, LumapApp>);

/// Points at an edge's row, so that its glow is on the wall, then lets `end` happen.
fn the_glow_goes_when(what: &str, end: End) {
    let mut h = on_edges();
    h.state_mut().editor.open_outputs.push("left".into());
    settle(&mut h);
    let label = switch(&first(&h));
    let at = into_view(&mut h, &label).center();
    h.hover_at(at);
    h.run_steps(10);
    assert!(
        !h.state().editor.edge_glow_on("left").is_empty(),
        "{what}: pointer {at:?}, row {:?}, preview {:?}, glow rule {:?}",
        h.get_by_label(&label).rect(),
        h.state().canvas.preview.is_some(),
        h.state().editor.edge_glow_rule()
    );
    end(&mut h);
    wait_for_glow_to_fade(&mut h);
    assert!(h.state().editor.edge_glow_on("left").is_empty(), "{what}");
}

// Each of the four needs a scanned room and a window of its own: they run beside each other.
#[test]
fn the_glow_on_the_wall_goes_when_the_pointer_leaves() {
    the_glow_goes_when("the pointer left", |h| {
        h.event(egui::Event::PointerGone);
    });
}

#[test]
fn the_glow_on_the_wall_goes_when_the_window_loses_the_focus() {
    the_glow_goes_when("the window lost the focus", |h| {
        h.input_mut().focused = false;
    });
}

#[test]
fn the_glow_on_the_wall_goes_when_the_list_closes() {
    the_glow_goes_when("the list closed", |h| {
        h.state_mut().panels.workspace = crate::editor::panels::shell::Workspace::Rig;
    });
}

#[test]
fn the_glow_on_the_wall_goes_under_blackout() {
    the_glow_goes_when("blackout", |h| {
        h.state_mut().editor.project.blackout = true;
    });
}

#[test]
fn a_row_works_by_keyboard_and_shows_its_place_while_it_has_the_focus() {
    let mut h = on_edges();
    let row = first(&h);
    into_view(&mut h, &switch(&row));
    h.hover_at(egui::pos2(2.0, 2.0));
    h.get_by_label(&switch(&row)).focus();
    settle(&mut h);
    assert_eq!(h.state().canvas.preview, Some(preview_of(&row)));
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(first(&h).light.is_on());
    h.key_press(Key::Enter);
    settle(&mut h);
    assert!(!first(&h).light.is_on());
}

#[test]
fn the_less_sure_ones_wait_behind_a_button_and_no_two_controls_share_a_name() {
    let mut editor = Editor::new(show(), None);
    for projector in ["left", "right"] {
        let mut s = scan(projector);
        // Whatever the detector makes of the drawn room, one of each kind is there.
        let n = s.features.len();
        assert!(n >= 3, "{n} edges");
        s.features[0].sure = true;
        s.features[0].keep_dark = false;
        s.features[n - 2].sure = false;
        s.features[n - 2].keep_dark = false;
        s.features[n - 1].keep_dark = true;
        put(&mut editor, s);
    }
    let mut h = library(harness(editor));
    h.state_mut().editor.switch_all_room_edges(true).unwrap();
    settle(&mut h);
    let unsure = rows(&h)
        .into_iter()
        .find(|r| !r.sure && !r.keep_dark)
        .unwrap();
    assert!(h.query_by_label(&switch(&unsure)).is_none());
    let names = |h: &Harness<'static, LumapApp>| {
        named(h, |n| {
            [
                "Light on ",
                "All on",
                "All off",
                "Look of ",
                "Select ",
                "Show ",
                "Hide ",
            ]
            .iter()
            .any(|s| n.starts_with(s))
        })
    };
    let shut = names(&h);
    let buttons: Vec<String> = shut
        .iter()
        .filter(|n| n.contains("less sure of") || n.contains("better left dark"))
        .cloned()
        .collect();
    assert_eq!(buttons.len(), 4, "{shut:?}");
    for b in &buttons {
        click(&mut h, b);
    }
    assert!(h.query_by_label(&switch(&unsure)).is_some());
    let mut open = names(&h);
    assert!(open.len() > shut.len());
    open.sort();
    let all = open.len();
    open.dedup();
    assert_eq!(open.len(), all, "{open:?}");
}

#[test]
fn with_no_scan_there_is_one_sentence_and_one_thing_to_press() {
    let mut h = library(harness(Editor::new(show(), None)));
    assert!(h.query_by_label(TITLE).is_some());
    into_view(&mut h, "Scan the room for its edges");
    assert!(h.query_by_label("All on: light every edge").is_none());
}

#[test]
fn every_row_fits_the_narrowest_panel_with_large_text() {
    let mut h = on_edges();
    h.ctx.set_pixels_per_point(1.0);
    h.state_mut().editor.switch_all_room_edges(true).unwrap();
    h.ctx.all_styles_mut(|s| {
        for font in s.text_styles.values_mut() {
            font.size *= 1.5;
        }
    });
    h.set_size(egui::vec2(900.0, 700.0));
    h.run_steps(5);
    assert!(rows(&h).len() > 3);
    for row in rows(&h).iter().filter(|r| r.sure && !r.keep_dark) {
        let rect = into_view(&mut h, &switch(row));
        // Wrapped by words: never a tall ladder of letters.
        assert!(rect.height() < 130.0, "{}: {rect:?}", row.name);
        assert!(rect.width() > 120.0, "{}: {rect:?}", row.name);
    }
}

/// The library with the drawn room in a window of `size`, and a way to save what it shows.
struct Picture {
    h: Harness<'static, LumapApp>,
    out: PathBuf,
}

impl Picture {
    fn new(out: &std::path::Path, [wide, high]: [f32; 2], scanned: bool) -> Self {
        let mut editor = Editor::new(show(), None);
        if scanned {
            put(&mut editor, scan("left"));
        }
        let gpu = with_the_shows_renderer();
        let mut app = app(editor);
        app.surface_format = gpu.target_format;
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(wide, high))
            .with_pixels_per_point(1.5)
            .renderer(WgpuTestRenderer::from_render_state(gpu))
            .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
        crate::theme::apply(&h.ctx);
        h.run_steps(3);
        let h = library(h);
        Self {
            h,
            out: out.to_path_buf(),
        }
    }

    fn save(&mut self, name: &str) {
        self.h.run_steps(30);
        let picture = self.h.render().unwrap();
        picture.save(self.out.join(format!("{name}.png"))).unwrap();
    }

    fn top(&mut self) {
        let photo = "Photo of your room with its edges, left";
        let label = if self.h.query_by_label(photo).is_some() {
            photo
        } else {
            TITLE
        };
        into_view(&mut self.h, label);
    }
}

#[test]
#[ignore = "writes inspection PNGs when LUMAP_PICTURES is set"]
fn pictures_of_the_rooms_edges() {
    let Some(out) = folder() else { return };
    let _settings = settings_guard();
    for (size, width) in [([1400.0, 900.0], "normal"), ([900.0, 700.0], "narrow")] {
        let mut p = Picture::new(&out, size, true);
        p.top();
        p.save(&format!("edges 1 at rest, {width}"));
        let sure: Vec<EdgeRow> = rows(&p.h)
            .into_iter()
            .filter(|r| r.sure && !r.keep_dark)
            .collect();
        let at = p.h.get_by_label(&switch(&sure[0])).rect().center();
        p.h.hover_at(at);
        p.save(&format!("edges 2 pointing at a row, {width}"));
        for row in &sure[..2.min(sure.len())] {
            p.h.state_mut()
                .editor
                .switch_room_edge("left", &row.id, true)
                .unwrap();
        }
        p.h.hover_at(egui::pos2(2.0, 2.0));
        p.save(&format!("edges 3 two lit, {width}"));
        let more = named(&p.h, |n| n.starts_with("Show ") && n.ends_with(", left"));
        for label in more {
            click(&mut p.h, &label);
        }
        p.top();
        p.save(&format!("edges 4 the less sure ones open, {width}"));
        if let Some(unsure) = rows(&p.h).iter().rfind(|r| !r.sure && !r.keep_dark) {
            into_view(&mut p.h, &switch(unsure));
        }
        p.save(&format!("edges 4 their rows, {width}"));
    }
    let mut p = Picture::new(&out, [1400.0, 900.0], false);
    p.top();
    p.save("edges 5 no scan");
    // The projector's own window while a row is pointed at.
    let mut p = Picture::new(&out, [1400.0, 900.0], true);
    p.h.state_mut().editor.open_outputs.push("left".into());
    p.top();
    let row = first(&p.h);
    let at = p.h.get_by_label(&switch(&row)).rect().center();
    p.h.hover_at(at);
    // The glow comes over a third of a second.
    for _ in 0..40 {
        p.h.run_steps(1);
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    p.save("edges 6 the wall while pointing");
}

#[test]
fn use_these_on_the_strip_adds_what_is_worth_mapping_and_says_what_is_left_out() {
    use lumap_vision::find::{Suggestion, SuggestionKind};

    let mut h = harness(Editor::new(show(), None));
    design_surfaces(&mut h);
    let mut s = scan("left");
    let (pw, ph) = (f64::from(s.photo.width), f64::from(s.photo.height));
    s.found = vec![
        Suggestion {
            kind: SuggestionKind::Quad,
            points: vec![
                Vec2::new(pw * 0.1, ph * 0.1),
                Vec2::new(pw * 0.4, ph * 0.1),
                Vec2::new(pw * 0.4, ph * 0.5),
                Vec2::new(pw * 0.1, ph * 0.5),
            ],
            score: 0.9,
            label: "Panel, left".into(),
        },
        Suggestion {
            kind: SuggestionKind::Quad,
            points: vec![
                Vec2::new(pw * 0.55, ph * 0.2),
                Vec2::new(pw * 0.85, ph * 0.2),
                Vec2::new(pw * 0.85, ph * 0.6),
                Vec2::new(pw * 0.55, ph * 0.6),
            ],
            score: 0.8,
            label: "Grazed side, right".into(),
        },
    ];
    s.stretch = vec![Some(1.2), Some(lumap_vision::square::SHALLOW + 1.0)];
    put(&mut h.state_mut().editor, s);
    h.state_mut().canvas.show_found = true;
    settle(&mut h);

    assert!(h.query_by_label("Use this one").is_some());
    assert!(h.query_by_label("Combine into one surface").is_none());
    let before = h.state().editor.project.surfaces.len();
    click(&mut h, "Use this one");

    assert_eq!(h.state().editor.project.surfaces.len(), before + 1);
    assert!(h.state().editor.project.surface("panel-left").is_some());
    assert!(h
        .state()
        .editor
        .project
        .surface("grazed-side-right")
        .is_none());
    let said = &h.state().editor.status;
    assert!(said.contains("Left out: 1 too shallow to map."), "{said}");
    assert!(!h.state().canvas.show_found);
}
