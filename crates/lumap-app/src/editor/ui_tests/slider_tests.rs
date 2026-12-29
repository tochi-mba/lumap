//! Regression tests for live-drag sliders, single-undo coalescing, and Surface <-> Content navigation.

#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::too_many_lines)]

use super::super::LumapApp;
use super::*;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::{demo_project, GeneratorKind, NowPlaying, SourceKind, TestPattern};

/// Waits until a control identified by `(role, label)` has settled after scrolling and layout
/// changes (a long inspector scrolls over several frames and re-wraps text once settled).
/// Returns its settled rect once two consecutive checks agree inside `content_rect`.
fn settled_rect(
    h: &mut Harness<'static, LumapApp>,
    role: Role,
    label: &str,
) -> egui::Rect {
    h.get_by_role_and_label(role, label).scroll_to_me();
    h.run_steps(20);
    let mut last = None;
    for _ in 0..8 {
        let now = h.get_by_role_and_label(role, label).rect();
        let on_screen = h.ctx.content_rect().contains(now.center());
        if on_screen && last == Some(now) {
            return now;
        }
        h.get_by_role_and_label(role, label).scroll_to_me();
        h.run_steps(12);
        last = Some(now);
    }
    h.get_by_role_and_label(role, label).rect()
}

/// Drags a slider reliably by re-checking its live rect immediately after hovering (so a
/// background preview frame shifting the inspector layout cannot make `drag_at` miss),
/// verifying both endpoints are on screen, and stepping smoothly across the track.
fn drag_slider(h: &mut Harness<'static, LumapApp>, label: &str, from_t: f32, to_t: f32) {
    let point = |rect: egui::Rect, t: f32| {
        let lo = rect.left() + 8.0;
        let hi = (rect.right() - 8.0).max(lo);
        let x = lo + (hi - lo) * t.clamp(0.0, 1.0);
        egui::pos2(x, rect.center().y)
    };
    let mut r = settled_rect(h, Role::Slider, label);
    for _ in 0..4 {
        let from = point(r, from_t);
        h.hover_at(from);
        h.run_steps(2);
        let live = h.get_by_role_and_label(Role::Slider, label).rect();
        let shifted = (live.center() - r.center()).length() > 1.0
            || (live.width() - r.width()).abs() > 1.0;
        if !shifted {
            r = live;
            break;
        }
        r = settled_rect(h, Role::Slider, label);
    }
    let from = point(r, from_t);
    let to = point(r, to_t);
    let screen = h.ctx.content_rect();
    assert!(
        screen.contains(from) && screen.contains(to),
        "slider {label:?} drag endpoints outside screen {screen:?}: \
         rect={r:?}, from={from:?}, to={to:?}"
    );
    h.drag_at(from);
    h.run_steps(2);
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        h.hover_at(from + (to - from) * t);
        h.run_steps(1);
    }
    h.drop_at(to);
    settle(h);
}

#[test]
fn generator_speed_slider_retains_dragged_value_with_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Generator {
        pattern: GeneratorKind::Plasma,
        speed: 1.0,
        color: [1.0; 4],
        audio_reactive: false,
        beats_per_cycle: None,
        dial: None,
        restart_token: 0,
        own: lumap_core::project::LookTuning::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);

    let before_undo = h.state().editor.history.undo_len();
    drag_slider(&mut h, "Animation speed", 0.5, 1.0);
    let after = match &h.state().editor.project.source(&id).unwrap().kind {
        SourceKind::Generator { speed, .. } => *speed,
        other => panic!("unexpected source kind: {other:?}"),
    };
    assert!(after > 1.5, "expected speed > 1.5 after drag, got {after}");
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
    assert!(h.state_mut().editor.undo());
    let reverted = match &h.state().editor.project.source(&id).unwrap().kind {
        SourceKind::Generator { speed, .. } => *speed,
        other => panic!("unexpected source kind: {other:?}"),
    };
    assert_eq!(reverted, 1.0);
}

#[test]
fn cutout_feather_slider_retains_dragged_value_with_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Masks & Pins");
    click(&mut h, "+ cut-out");

    let before_undo = h.state().editor.history.undo_len();
    drag_slider(&mut h, "Feather", 0.0, 1.0);
    let feather = h.state().editor.project.surface("wall-left").unwrap().masks[0].feather;
    assert!(feather > 0.05, "expected feather > 0.05, got {feather}");
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
}

#[test]
fn now_playing_brightness_drag_does_not_flood_undo_stack() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::NowPlaying(NowPlaying::default()));
    h.state_mut().editor.selection = Selection::Source(id);
    settle(&mut h);

    let before_undo = h.state().editor.history.undo_len();
    h.state_mut().editor.poll_sources_now(true);
    settle(&mut h);
    drag_slider(&mut h, "Now playing brightness", 1.0, 0.0);
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);
}

#[test]
fn surface_inspector_content_tab_shows_settings_inline_without_jumping() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    design_library(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Content");
    // Surface settings appear inline while keeping the surface selected (no jump).
    assert!(
        h.query_by_role_and_label(Role::ComboBox, "Source")
            .is_some(),
        "Content tab should expose Source picker"
    );
    assert!(
        h.query_by_label("Animation speed").is_some() || h.query_by_label("Test pattern").is_some(),
        "Content tab should embed source settings inline"
    );
    assert_eq!(
        h.state().editor.selection,
        Selection::Surface {
            id: "wall-left".into(),
            mask: None
        }
    );
}

#[test]
fn source_inspector_edits_test_pattern_and_spout_sender() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let tp_id = h.state_mut().editor.add_source(SourceKind::TestPattern {
        pattern: TestPattern::Grid,
    });
    h.state_mut().editor.selection = Selection::Source(tp_id.clone());
    settle(&mut h);
    click(&mut h, "Test pattern");
    h.get_all_by_label("Grey ramp")
        .last()
        .unwrap()
        .scroll_to_me();
    settle(&mut h);
    h.get_all_by_label("Grey ramp").last().unwrap().click();
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.source(&tp_id).unwrap().kind,
        SourceKind::TestPattern {
            pattern: TestPattern::Ramp
        }
    );

    let sp_id = h.state_mut().editor.add_source(SourceKind::Spout {
        sender: String::new(),
    });
    h.state_mut().editor.selection = Selection::Source(sp_id.clone());
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, "Spout sender");
    field.scroll_to_me();
    field.focus();
    field.type_text("TouchDesigner");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(
        h.state().editor.project.source(&sp_id).unwrap().kind,
        SourceKind::Spout {
            sender: "TouchDesigner".into()
        }
    );
}

#[test]
fn make_unique_splits_shared_source_without_affecting_sibling() {
    let _settings = settings_guard();
    let mut p = demo_project();
    let shared_src = p.surface("wall-left").unwrap().source.clone();
    p.surface_mut("wall-right").unwrap().source = shared_src.clone();

    let mut h = harness(Editor::new(p, None));
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Content");
    assert!(h.query_by_label("Shared by 2 surfaces").is_some());

    let before_undo = h.state().editor.history.undo_len();
    click(&mut h, "Make unique");
    assert_eq!(h.state().editor.history.undo_len(), before_undo + 1);

    let new_src = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .source
        .clone();
    assert_ne!(new_src, shared_src);
    assert_eq!(
        h.state()
            .editor
            .project
            .surface("wall-right")
            .unwrap()
            .source,
        shared_src
    );
    // Sibling keeps original source parameters when editing the newly uniqued source.
    h.state_mut().editor.edit_source(&new_src, |k| {
        *k = SourceKind::Solid {
            color: [0.2, 0.4, 0.6, 1.0],
        };
    });
    assert_ne!(
        h.state().editor.project.source(&shared_src).unwrap().kind,
        h.state().editor.project.source(&new_src).unwrap().kind
    );
}

#[test]
fn solid_pet_and_widget_edits_commit_single_undo_steps() {
    use lumap_core::pet::{PetConfig, PetPose};
    use lumap_core::project::{WidgetConfig, WidgetKind};

    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let solid_id = h.state_mut().editor.add_source(SourceKind::Solid {
        color: [1.0, 0.0, 0.0, 1.0],
    });
    h.state_mut().editor.selection = Selection::Source(solid_id.clone());
    settle(&mut h);
    let before_solid_undo = h.state().editor.history.undo_len();
    let before_epoch = h.state().editor.sources_epoch;
    h.state_mut()
        .editor
        .edit_source_live(&solid_id, false, |k| {
            if let SourceKind::Solid { color } = k {
                *color = [0.2, 0.8, 0.4, 1.0];
            }
        });
    h.state_mut().editor.commit();
    settle(&mut h);
    assert_eq!(h.state().editor.history.undo_len(), before_solid_undo + 1);
    assert_eq!(
        h.state().editor.sources_epoch,
        before_epoch,
        "Solid live configure must not trigger reload_sources()"
    );
    h.state_mut().editor.sources.poll_one(&solid_id);
    assert_ne!(
        h.state()
            .editor
            .sources
            .frame(&solid_id)
            .unwrap()
            .pixel(0, 0),
        [255, 0, 0, 255]
    );
    assert!(h.state_mut().editor.undo());
    settle(&mut h);
    h.state_mut().editor.sources.poll_one(&solid_id);
    assert_eq!(
        h.state()
            .editor
            .sources
            .frame(&solid_id)
            .unwrap()
            .pixel(0, 0),
        [255, 0, 0, 255]
    );

    let pet_id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Pet(PetConfig::default()));
    h.state_mut().editor.selection = Selection::Source(pet_id.clone());
    settle(&mut h);

    let before_pet = h.state().editor.history.undo_len();
    click(&mut h, "Pose");
    click(&mut h, "Walk");
    assert_eq!(h.state().editor.history.undo_len(), before_pet + 1);
    assert!(matches!(
        &h.state().editor.project.source(&pet_id).unwrap().kind,
        SourceKind::Pet(cfg) if cfg.pose == PetPose::Walk
    ));
    assert!(h.state_mut().editor.undo());
    assert!(matches!(
        &h.state().editor.project.source(&pet_id).unwrap().kind,
        SourceKind::Pet(cfg) if cfg.pose == PetPose::Idle
    ));

    let widget_id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Widget(WidgetConfig::preset(
            WidgetKind::QuoteOfDay,
        )));
    h.state_mut().editor.selection = Selection::Source(widget_id.clone());
    settle(&mut h);

    let before_widget = h.state().editor.history.undo_len();
    let _ = settled_rect(&mut h, Role::TextInput, "Title");
    let field = h.get_by_role_and_label(Role::TextInput, "Title");
    field.focus();
    field.type_text(" Morning");
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(h.state().editor.history.undo_len(), before_widget + 1);
    assert!(matches!(
        &h.state().editor.project.source(&widget_id).unwrap().kind,
        SourceKind::Widget(cfg) if cfg.title.ends_with(" Morning")
    ));
}

#[test]
fn pet_path_snaps_to_a_scanned_ledge_in_one_click_and_one_undo_step() {
    use lumap_core::pet::PetConfig;
    use lumap_vision::room_features::{FeatureKind, RoomFeature};

    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let pet_id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Pet(PetConfig::default()));
    h.state_mut().editor.selection = Selection::Source(pet_id.clone());
    settle(&mut h);
    let path_of = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&pet_id)
        .unwrap()
        .kind
    {
        SourceKind::Pet(cfg) => cfg.path.clone(),
        other => panic!("not a pet: {other:?}"),
    };
    // On no surface yet, then on one whose projector is not scanned: the picker says why.
    assert!(h
        .query_by_label_contains("Put Mote on a surface first")
        .is_some());
    let on_wall = pet_id.clone();
    h.state_mut()
        .editor
        .edit(move |p| p.surface_mut("wall-left").unwrap().source = on_wall);
    h.state_mut().editor.commit();
    settle(&mut h);
    assert!(h
        .query_by_label("Scan this projector, to find Mote a ledge")
        .is_some());

    // The scan found a shelf under the left wall.
    let left = h.state().editor.project.outputs[0].id.clone();
    let mut scan = crate::editor::wall::tests::leaning_scan(&left);
    scan.features.push(RoomFeature {
        normal: [0.0, -1.0],
        score: 0.9,
        ..RoomFeature::from_outline(
            "shelf-1",
            FeatureKind::Ledge,
            vec![
                Vec2::new(0.2, 0.5),
                Vec2::new(0.7, 0.5),
                Vec2::new(0.7, 0.55),
                Vec2::new(0.2, 0.55),
            ],
        )
    });
    h.state_mut().editor.project.outputs[0].scan = Some(scan.folder.to_string_lossy().into());
    h.state_mut().editor.scans.put(scan);
    settle(&mut h);
    assert!(path_of(&h).is_empty());

    let before = h.state().editor.history.undo_len();
    click(&mut h, "Snap path to scanned ledge");
    let path = path_of(&h);
    assert_eq!(path.len(), 2, "a straight ledge is two waypoints: {path:?}");
    assert_eq!(h.state().editor.history.undo_len(), before + 1);
    // The path is in the pet's own picture: shown through the surface it lands on the top
    // edge of the shelf, left end first.
    let surface = h
        .state()
        .editor
        .project
        .surface("wall-left")
        .unwrap()
        .clone();
    for (pt, want) in path.iter().zip([[0.2, 0.5], [0.7, 0.5]]) {
        let uv = Vec2::new(
            (pt[0] - surface.crop.x) / surface.crop.w,
            (pt[1] - surface.crop.y) / surface.crop.h,
        );
        let on_wall = surface.warp.uv_to_output(uv);
        assert!(
            (on_wall.x - want[0]).abs() < 1e-6 && (on_wall.y - want[1]).abs() < 1e-6,
            "{pt:?} shows at {on_wall:?}, not {want:?}"
        );
    }
    assert!(h.state_mut().editor.undo());
    assert!(path_of(&h).is_empty());
}

#[test]
fn surface_inspector_content_tab_shows_inline_transport_and_new_params() {
    use lumap_core::illusion::{IllusionConfig, IllusionShape};
    use lumap_core::project::{BannerLook, PictureFrame, Playback, RoomEffect};

    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let seq = dir.path().join("frames");
    std::fs::create_dir(&seq).unwrap();
    for i in 0..3u8 {
        image::RgbaImage::from_pixel(2, 2, image::Rgba([i * 50, 0, 0, 255]))
            .save(seq.join(format!("{i}.png")))
            .unwrap();
    }

    let mut h = harness(Editor::new(demo_project(), None));
    let seq_id = h.state_mut().editor.add_source(SourceKind::Sequence {
        path: seq.to_string_lossy().into(),
        fps: 10.0,
        playback: Playback::default(),
    });
    h.state_mut()
        .editor
        .project
        .surface_mut("wall-left")
        .unwrap()
        .source = seq_id;
    h.state_mut().editor.reload_sources();
    design_surfaces(&mut h);
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    click(&mut h, "Content");
    assert!(h.query_by_label("Pause").is_some());
    assert!(h.query_by_label("Restart").is_some());
    assert!(h.query_by_label("Relink file…").is_some());
    assert!(h
        .query_by_role_and_label(Role::Slider, "Position")
        .is_some());

    // Notifications, Room::Letters, Camera, and Illusion expose their newly added controls.
    let n_id = h.state_mut().editor.add_source(SourceKind::Notifications {
        speed: 2.5,
        color: [1.0; 4],
        passes: 2,
        wide: 4.0,
        images: true,
        image_peak: 0.6,
        picture: PictureFrame::default(),
        banner: BannerLook::default(),
    });
    h.state_mut().editor.selection = Selection::Source(n_id);
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::Slider, "Scroll speed")
        .is_some());
    assert!(h.query_by_role_and_label(Role::Slider, "Passes").is_some());

    let l_id = h.state_mut().editor.add_source(SourceKind::Room {
        projector: "left".into(),
        effect: RoomEffect::Letters,
        color: [1.0; 4],
        speed: 1.0,
        text: String::new(),
        tuning: lumap_core::project::RoomTuning::default(),
    });
    h.state_mut().editor.selection = Selection::Source(l_id);
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::TextInput, "Letters text")
        .is_some());

    let c_id = h.state_mut().editor.add_source(SourceKind::Camera {
        device: String::new(),
    });
    h.state_mut().editor.selection = Selection::Source(c_id);
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::ComboBox, "Camera device")
        .is_some());

    let i_id = h
        .state_mut()
        .editor
        .add_source(SourceKind::Illusion(IllusionConfig {
            shape: IllusionShape::Globe,
            ..Default::default()
        }));
    h.state_mut().editor.selection = Selection::Source(i_id);
    settle(&mut h);
    assert!(h
        .query_by_role_and_label(Role::Slider, "Spin speed")
        .is_some());
    assert!(h
        .query_by_role_and_label(Role::Slider, "Anchor X")
        .is_some());
}

#[test]
fn a_look_with_a_pulse_can_keep_the_songs_beat_and_one_without_is_not_asked() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let add = |h: &mut Harness<'static, LumapApp>, pattern| {
        let id = h.state_mut().editor.add_source(SourceKind::Generator {
            pattern,
            speed: 1.0,
            color: [1.0; 4],
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: lumap_core::project::LookTuning::default(),
        });
        h.state_mut().editor.selection = Selection::Source(id.clone());
        settle(h);
        id
    };
    add(&mut h, GeneratorKind::Plasma);
    assert!(h.query_by_label("Keep the song's beat").is_none());
    let id = add(&mut h, GeneratorKind::EdgeChase);
    let beats = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Generator {
            beats_per_cycle, ..
        } => *beats_per_cycle,
        other => panic!("unexpected source kind: {other:?}"),
    };
    click(&mut h, "Keep the song's beat");
    assert_eq!(beats(&h), Some(4.0), "one lap a bar");
    click(&mut h, "Keep the song's beat");
    assert_eq!(beats(&h), None);
}

#[test]
fn a_generators_move_with_the_music_box_flips_its_flag_in_one_undo_step() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h.state_mut().editor.add_source(SourceKind::Generator {
        pattern: GeneratorKind::Plasma,
        speed: 1.0,
        color: [1.0; 4],
        audio_reactive: false,
        beats_per_cycle: None,
        dial: None,
        restart_token: 0,
        own: lumap_core::project::LookTuning::default(),
    });
    h.state_mut().editor.selection = Selection::Source(id.clone());
    settle(&mut h);
    let reactive = |h: &Harness<'static, LumapApp>| match &h
        .state()
        .editor
        .project
        .source(&id)
        .unwrap()
        .kind
    {
        SourceKind::Generator { audio_reactive, .. } => *audio_reactive,
        other => panic!("unexpected source kind: {other:?}"),
    };

    let before = h.state().editor.history.undo_len();
    click(&mut h, "Move with the music");
    assert!(
        reactive(&h),
        "ticking it makes the generator move with the music"
    );
    assert_eq!(h.state().editor.history.undo_len(), before + 1);
    assert!(h.state_mut().editor.undo());
    assert!(!reactive(&h), "undo puts it back");
}
