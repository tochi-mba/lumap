use super::*;
use lumap_core::project::{DeviceStatus, SourceKind, StatusStyle};

fn panel(h: &Harness<'static, LumapApp>, id: &str) -> DeviceStatus {
    match &h.state().editor.project.source(id).unwrap().kind {
        SourceKind::DeviceStatus(d) => d.clone(),
        other => panic!("not a status panel: {other:?}"),
    }
}

#[test]
fn the_status_inspector_switches_styles_by_label() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let id = h
        .state_mut()
        .editor
        .add_source(SourceKind::DeviceStatus(DeviceStatus::default()));
    h.state_mut().editor.selection = Selection::Source(id.clone());
    step(&mut h, "3 Content");
    assert_eq!(panel(&h, &id).style, StatusStyle::Orb);
    for style in [
        StatusStyle::Neon,
        StatusStyle::Retro,
        StatusStyle::Minimal,
        StatusStyle::Orb,
    ] {
        click(&mut h, "Status style");
        click(&mut h, style.label());
        assert_eq!(panel(&h, &id).style, style);
    }
    click(&mut h, "Show the phone battery");
    assert!(!panel(&h, &id).show_phone);
    click(&mut h, "Show the network name");
    assert!(panel(&h, &id).show_ssid);
    click(&mut h, "Status colour of its own");
    assert!(panel(&h, &id).color.is_some());
    click(&mut h, "Status layout");
    click(&mut h, "In a stack");
    assert_eq!(
        panel(&h, &id).layout,
        lumap_core::project::StatusLayout::Stack
    );
    // Every change was one step of undo.
    assert!(h.state_mut().editor.undo());
    assert_eq!(
        panel(&h, &id).layout,
        lumap_core::project::StatusLayout::Auto
    );
}
