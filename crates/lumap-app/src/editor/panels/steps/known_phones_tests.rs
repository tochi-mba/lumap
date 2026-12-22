//! The Known phones card, pressed by somebody who is not a person at the computer.

use super::*;
use egui_kittest::kittest::Queryable;

#[test]
fn a_phone_that_has_the_pointer_lets_no_phone_in() {
    use lumap_sources::live_input::input_inject::{
        InputInjector as _, OsInputInjector, PointerInjectOp,
    };
    let mut editor = Editor::new(lumap_core::project::demo_project(), None);
    let desk = lumap_sources::live_input::web_page::FakeDesktop::default();
    editor.input_injector = OsInputInjector::with_helper(desk.starter());
    let _ = editor
        .input_injector
        .inject_pointer(PointerInjectOp::MoveDelta { dx: 1, dy: 1 });
    let mut applied = false;
    let mut h = egui_kittest::Harness::builder().build_ui_state(
        move |ui, editor: &mut Editor| {
            if !applied {
                crate::theme::apply(ui.ctx());
                applied = true;
            }
            crate::editor::web_page_ui::say_whose_hands(ui.ctx(), editor);
            known_phones_card(ui, lumap_control::web::RemoteRole::Full);
        },
        editor,
    );
    set_known_phones_ui(
        &h.ctx,
        KnownPhonesUiState {
            pending: vec![PendingPhoneRow {
                pending_id: "pend-7".into(),
                proposed_name: "Phone 2".into(),
                role: lumap_control::web::RemoteRole::Full,
                code: "42".into(),
            }],
            ..KnownPhonesUiState::default()
        },
    );
    h.run_steps(2);
    h.get_by_label("Allow Phone 2").click();
    h.run_steps(3);
    assert!(take_known_phones_actions(&h.ctx).is_empty());
    assert_eq!(
        h.state().status,
        crate::editor::web_page_ui::PHONE_HANDS,
        "and lumap says why"
    );
    // Turning one away is safe from anywhere.
    h.get_by_label("Deny Phone 2").click();
    h.run_steps(1);
    assert_eq!(
        take_known_phones_actions(&h.ctx),
        [KnownPhonesUiAction::DenyPending("pend-7".into())]
    );
}
