//! Large areas of white are softened on every projector until the owner says otherwise.

use super::*;
use crate::editor::panels::settings::HOLD_WHITE;
use crate::settings::Settings;

#[test]
fn softening_white_is_switched_in_the_settings_and_kept() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    assert!(
        !h.state().editor.stage.limits.full_white,
        "softened at first"
    );
    click(&mut h, HOLD_WHITE);
    settle(&mut h);
    assert!(h.state().editor.stage.limits.full_white);
    assert!(Settings::load().full_white);
    // Another show opened on this computer keeps the owner's choice.
    h.state_mut().editor = Editor::new(demo_project(), None);
    settle(&mut h);
    assert!(h.state().editor.stage.limits.full_white);
    click(&mut h, HOLD_WHITE);
    settle(&mut h);
    assert!(!h.state().editor.stage.limits.full_white);
    assert!(!Settings::load().full_white);
}
