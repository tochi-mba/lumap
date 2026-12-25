use super::super::Editor;
use lumap_core::project::{demo_project, Project};
use lumap_core::shortcuts::{read_room_shortcuts, ShortcutTarget};
use lumap_core::smart_home::InboundHookConfig;

#[test]
fn shortcut_keys_and_hook_secrets_stay_out_of_show_files_and_persist_here() {
    let dir = tempfile::tempdir().unwrap();
    let show_path = dir.path().join("room.lumap.toml");
    let mut initial = demo_project();
    std::fs::write(&show_path, initial.to_toml().unwrap()).unwrap();
    let mut e = Editor::new(initial.clone(), Some(show_path.clone()));
    let _ = &mut initial;
    e.use_this_computer_in(dir.path());

    let sc = e
        .create_room_shortcut("Door tag", &ShortcutTarget::ToggleBlackout, None)
        .unwrap();
    assert_eq!(sc.secret_token.len(), 32);
    let hook_id = e
        .add_inbound_hook(InboundHookConfig {
            id: "bell".into(),
            name: "Doorbell".into(),
            secret: String::new(),
        })
        .unwrap();
    let hook_secret = e
        .project
        .smart_home
        .inbound_hook(&hook_id)
        .unwrap()
        .secret
        .clone();
    assert_eq!(hook_secret.len(), 32);

    // Saved show file contains neither the shortcut key nor the webhook secret.
    let saved = e.project.to_toml().unwrap();
    assert!(
        !saved.contains(&sc.secret_token),
        "shortcut key leaked into show"
    );
    assert!(
        !saved.contains(&hook_secret),
        "webhook secret leaked into show"
    );
    std::fs::write(&show_path, &saved).unwrap();

    // Newer-file guard does not mistake an older show's shortcut key for an unknown field.
    let old_with_key = saved.replace(
        "label = \"Door tag\"",
        "label = \"Door tag\"\nsecret_token = \"OLD-SHORTCUT-KEY\"",
    );
    assert!(
        lumap_core::project::parts_lost(&old_with_key).is_none(),
        "parts_lost must ignore room_shortcuts.secret_token"
    );

    // Reopening on this computer restores both keys from this-computer.toml without putting
    // shortcut secrets back into Project::extra.
    let mut reopened = Editor::new(Project::from_toml(&saved).unwrap(), Some(show_path));
    reopened.use_this_computer_in(dir.path());
    assert_eq!(reopened.room_shortcuts()[0].secret_token, sc.secret_token);
    assert!(read_room_shortcuts(&reopened.project)[0]
        .secret_token
        .is_empty());
    let mut proj = reopened.project.clone();
    reopened.apply_local_shortcut_and_hook_keys(&mut proj);
    assert_eq!(
        proj.smart_home.inbound_hook(&hook_id).unwrap().secret,
        hook_secret
    );
}
