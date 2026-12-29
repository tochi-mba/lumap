//! Additional unit tests for `live_camera::let_go` hands-off status reporting and `/show/master`.

use super::{vision, BLACKOUT_KEPT_NOTE, HANDS_OFF_STATUS};
use crate::editor::Editor;
use lumap_core::cammap::{CamKey, Gesture};
use lumap_core::midimap::MidiMode;
use lumap_core::project::demo_project;
use lumap_vision::gestures::GestureReading;

fn gesture_seen(gesture: Gesture, value: f64) -> vision::Seen {
    vision::Seen {
        gestures: vec![GestureReading { gesture, value }],
        ..vision::Seen::default()
    }
}

#[test]
fn let_go_reports_hands_off_zone_stop_and_kept_blackout_truthfully() {
    let mut p = demo_project();
    p.camera.hand_signs_may_blackout = true;
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Fist,
        },
        "/show/blackout",
        MidiMode::Switch,
    );
    p.camera.map.learn(
        CamKey::Zone {
            zone: "door".into(),
        },
        "/show/blackout",
        MidiMode::Switch,
    );

    // Sign held blackout dipped to 0.45 when hands go off and camera stops: still dark.
    let mut a = crate::editor::ui_tests::app(Editor::new(p.clone(), None));
    a.camera_events(&gesture_seen(Gesture::Fist, 1.0));
    a.camera_events(&gesture_seen(Gesture::Fist, 0.45));
    a.editor.set_hands_enabled(false, 2.0);
    let mut gone = gesture_seen(Gesture::Fist, 0.45);
    a.let_go(&mut gone);
    assert!(a.editor.project.blackout);
    assert_eq!(
        a.editor.status,
        format!("{HANDS_OFF_STATUS}{BLACKOUT_KEPT_NOTE}")
    );

    // Hands off with no blackout kept omits the dark-wall note.
    let mut a = crate::editor::ui_tests::app(Editor::new(p.clone(), None));
    a.editor.set_hands_enabled(false, 1.0);
    let mut gone = vision::Seen::default();
    a.let_go(&mut gone);
    assert!(!a.editor.project.blackout);
    assert_eq!(a.editor.status, HANDS_OFF_STATUS);

    // Hands turned off earlier, then a zone stops while a person blackout is on.
    let mut a = crate::editor::ui_tests::app(Editor::new(p.clone(), None));
    a.editor.set_hands_enabled(false, 1.0);
    a.editor.toggle_blackout(1.5);
    let mut zone = vision::Seen {
        zones: vec![("door".into(), 0.9)],
        ..vision::Seen::default()
    };
    a.camera_events(&zone);
    a.let_go(&mut zone);
    assert!(a.editor.project.blackout);
    assert_eq!(
        a.editor.status,
        format!(
            "The camera stopped, so what a hand or a zone was holding is let go.{BLACKOUT_KEPT_NOTE}"
        )
    );

    // Hands turned off earlier, then a zone holding blackout stops: lifts blackout cleanly.
    let mut a = crate::editor::ui_tests::app(Editor::new(p, None));
    a.editor.set_hands_enabled(false, 1.0);
    let mut zone = vision::Seen {
        zones: vec![("door".into(), 0.9)],
        ..vision::Seen::default()
    };
    a.camera_events(&zone);
    assert!(a.editor.project.blackout);
    a.let_go(&mut zone);
    assert!(!a.editor.project.blackout);
    assert_eq!(
        a.editor.status,
        "The camera stopped, so what a hand or a zone was holding is let go."
    );
}

#[test]
fn hands_off_and_camera_stop_keep_master_fader_steady_both_ways() {
    for (min, max, initial) in [(0.0_f64, 1.0_f64, 0.72_f64), (1.0_f64, 0.0_f64, 0.0_f64)] {
        let mut p = demo_project();
        p.master = initial;
        p.camera.map.learn(
            CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            "/show/master",
            MidiMode::Fader,
        );
        p.camera.map.mappings[0].min = min;
        p.camera.map.mappings[0].max = max;
        let sign_val = if min < max { initial } else { 1.0 - initial };

        // Camera stops immediately after hands go off (previous still holds the sign).
        let mut a = crate::editor::ui_tests::app(Editor::new(p.clone(), None));
        a.camera_events(&gesture_seen(Gesture::OpenPalm, sign_val));
        a.editor.set_hands_enabled(false, 2.0);
        let mut gone = gesture_seen(Gesture::OpenPalm, sign_val);
        a.let_go(&mut gone);
        assert!(
            (a.editor.project.master - initial).abs() < 1e-6,
            "range {min}..{max} camera stop jumped master to {}",
            a.editor.project.master
        );

        // Camera stays running after hands go off and reports 0 for the sign.
        let mut a = crate::editor::ui_tests::app(Editor::new(p, None));
        a.camera_events(&gesture_seen(Gesture::OpenPalm, sign_val));
        a.editor.set_hands_enabled(false, 2.0);
        a.camera_events(&gesture_seen(Gesture::OpenPalm, 0.0));
        assert!(
            (a.editor.project.master - initial).abs() < 1e-6,
            "range {min}..{max} hands-off report jumped master to {}",
            a.editor.project.master
        );
    }
}

#[test]
#[allow(clippy::unwrap_used)]
fn letting_go_of_a_switch_sign_stops_no_cue_wipes_no_paint_and_touches_no_recording() {
    use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
    use lumap_core::project::{Brush, PaintInput, Source, SourceKind};
    let patch = |addr: &str, value: ParamValue| ParamPatch {
        address: ParamAddress::parse(addr).unwrap(),
        value,
    };

    // 1. /cue/stop tied to OpenPalm as a switch stops on press, ignores release.
    let mut p = demo_project();
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::OpenPalm,
        },
        "/cue/stop",
        MidiMode::Switch,
    );
    let mut a = crate::editor::ui_tests::app(Editor::new(p, None));
    a.editor.store_cue("A", 2.0);
    a.editor.project.cues[0]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
    a.editor.store_cue("B", 2.0);
    a.editor.project.cues[1]
        .values
        .insert("/surface/logo/opacity".into(), ParamValue::Number(0.0));
    assert!(a
        .editor
        .handle_control(&patch("/cue/go", ParamValue::Bool(true)), 10.0));
    assert!(a.editor.cues.is_fading());
    a.camera_events(&gesture_seen(Gesture::OpenPalm, 1.0));
    assert!(!a.editor.cues.is_fading());
    assert!(a
        .editor
        .handle_control(&patch("/cue/go", ParamValue::Bool(true)), 12.0));
    assert!(a.editor.cues.is_fading());
    a.camera_events(&gesture_seen(Gesture::OpenPalm, 0.0));
    assert!(a.editor.cues.is_fading());

    // 2. /paint/<id>/clear tied to Point as a switch wipes on press, ignores release.
    let id = "paint-cam-switch-release";
    let mut p = demo_project();
    p.sources.push(Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Hand,
            brush: Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Point,
        },
        &format!("/paint/{id}/clear"),
        MidiMode::Switch,
    );
    crate::editor::room::bring_paint_back(id);
    crate::editor::room::note_strokes(id, 3);
    let mut a = crate::editor::ui_tests::app(Editor::new(p, None));
    a.camera_events(&gesture_seen(Gesture::Point, 1.0));
    assert!(a.editor.can_bring_paint_back());
    assert!(a.editor.undo());
    crate::editor::room::note_strokes(id, 3);
    assert!(!a.editor.can_bring_paint_back());
    a.camera_events(&gesture_seen(Gesture::Point, 0.0));
    assert!(!a.editor.can_bring_paint_back());

    // 3. /record/active tied to ThumbsUp as a switch neither starts nor stops recording.
    let mut p = demo_project();
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::ThumbsUp,
        },
        "/record/active",
        MidiMode::Switch,
    );
    let mut a = crate::editor::ui_tests::app(Editor::new(p, None));
    a.camera_events(&gesture_seen(Gesture::ThumbsUp, 1.0));
    assert_eq!(a.editor.record_ask, None);
    assert!(!a.editor.recording);
    a.editor.recording = true;
    a.editor.record_ask = None;
    a.camera_events(&gesture_seen(Gesture::ThumbsUp, 0.0));
    assert_eq!(a.editor.record_ask, None);
    assert!(a.editor.recording);
}
