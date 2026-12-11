use super::*;
use lumap_core::companion::{CompanionCommand, DeadZoneReason, COMPANION_SOURCE_ID};

#[test]
fn companion_card_enables_avoids_dead_zones_speaks_and_exports_sdk() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        folder: Some(dir.path().to_path_buf()),
        ..FakeDialogs::default()
    });

    step(&mut h, "4 Show");
    click(&mut h, "Interactive");
    assert!(h.query_by_label("AI Companion").is_some());
    assert!(!h.state().editor.project.companion.enabled);

    click(&mut h, "Enable AI Companion");
    assert!(h.state().editor.project.companion.enabled);
    assert!(h.state().editor.sources.contains(COMPANION_SOURCE_ID));

    // Add a user dead zone covering the left side, then try to move inside it -> automatically clamped out!
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::AddDeadZone {
            label: "Bedroom window".into(),
            rect: [0.0, 0.0, 0.45, 1.0],
            reason: DeadZoneReason::Window,
        });
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::Move {
            x: Some(0.15),
            y: Some(0.5),
            surface: None,
            size: None,
            instant: true,
        });
    assert!(h.state().editor.companion.last_placement.clamped);
    assert!(h.state().editor.companion.position[0] > 0.45);

    // Send speech bubble without invoking audio subprocess in headless tests.
    h.state_mut()
        .editor
        .apply_companion_command(CompanionCommand::Say {
            text: "Hello room!".into(),
            mood: None,
            duration: Some(60.0),
            speak: Some(false),
        });
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("Hello room!")
    );

    // Toggle granular AI vision masking options directly from the Step 4 panel.
    click(&mut h, "Leave out blurry zones");
    click(&mut h, "Outline mapped surfaces");
    assert!(h.state().editor.project.companion.vision.mask_blurry_zones);
    assert!(h.state().editor.project.companion.vision.annotate_surfaces);

    // Export the standardized SDK bundle. Re-scroll if an async vision preview
    // image finishes rendering and shifts the button between scroll and click.
    for _ in 0..3 {
        h.get_by_label("Export Companion SDK…").scroll_to_me();
        settle(&mut h);
        h.get_by_label("Export Companion SDK…").click();
        settle(&mut h);
        if h.state().editor.companion.last_sdk_export.is_some() {
            break;
        }
    }
    assert!(
        dir.path().join("companion_protocol.json").is_file(),
        "expected companion_protocol.json (panel error: {:?})",
        h.state().panels.error
    );
    assert!(dir.path().join("lumap_companion.py").is_file());
    assert!(dir.path().join("lumap_companion.mjs").is_file());
}

#[test]
fn companion_disclosure_surface_block_picker_and_speech_clear() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    step(&mut h, "4 Show");
    click(&mut h, "Interactive");
    assert!(h.query_by_label("Companion setup (disabled)").is_some());

    click(&mut h, "Enable AI Companion");
    assert!(h.query_by_label("Companion setup (disabled)").is_none());

    // Inline mapped-surface picker blocks a surface even with Selection::None.
    click(&mut h, "Block surface");
    assert!(
        !h.state().editor.project.companion.dead_zones.is_empty(),
        "inline surface picker should add a dead zone"
    );

    // Send speech bubble clears draft input afterwards.
    let say_box = h.get_by_label("Companion message");
    say_box.click();
    say_box.type_text("Hello projection");
    settle(&mut h);
    click(&mut h, "Send speech bubble");
    assert_eq!(
        h.state()
            .editor
            .companion
            .speech
            .as_ref()
            .map(|s| s.text.as_str()),
        Some("Hello projection")
    );
    click(&mut h, "Companion message");
    assert!(h.query_by_label("Hello projection").is_none());
}
