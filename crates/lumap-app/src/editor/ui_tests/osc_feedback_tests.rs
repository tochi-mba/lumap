//! "Send changes to" on the OSC card refuses lumap's own port, through the real UI.

use super::*;
use crate::editor::panels::steps::controllers::FEEDBACK_APPLY;
use lumap_session::state::osc_feedback::TALKS_TO_ITSELF;

const FIELD: &str = "Send changes to (address:port)";

#[test]
fn lumaps_own_port_is_refused_where_it_is_typed_and_the_old_target_stays() {
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    let own = h.state_mut().editor.start_ephemeral_osc();
    workspace(&mut h, "Perform");
    h.get_by_role_and_label(Role::Button, "Control").click();
    settle(&mut h);
    // A desk program on this computer, on a port of its own.
    let desk = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let there = desk.local_addr().unwrap().to_string();
    h.state_mut().panels.feedback_target.clone_from(&there);
    click(&mut h, FEEDBACK_APPLY);
    assert_eq!(h.state().settings.osc_feedback, there);
    assert_eq!(h.query_all_by_label(TALKS_TO_ITSELF).count(), 0);

    // lumap's own port: the line is there while it is typed, before the button.
    h.state_mut().panels.feedback_target.clear();
    settle(&mut h);
    let field = h.get_by_role_and_label(Role::TextInput, FIELD);
    field.focus();
    field.type_text(&format!("localhost:{own}"));
    settle(&mut h);
    assert_eq!(h.query_all_by_label(TALKS_TO_ITSELF).count(), 1);
    click(&mut h, FEEDBACK_APPLY);
    assert_eq!(h.state().panels.error.as_deref(), Some(TALKS_TO_ITSELF));
    let sending = format!("Sending changes to {there}");
    assert!(h.query_by_label(&sending).is_some(), "the old one stays");
    assert_eq!(h.state().settings.osc_feedback, there);
}
