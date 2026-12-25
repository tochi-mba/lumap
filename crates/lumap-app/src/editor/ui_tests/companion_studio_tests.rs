//! The Companion Studio's four tabs: the animated rig, privacy and push to talk, the Simple and
//! Studio thresholds, and Connect AI's server switch and client set-up.

use super::companion_tests::studio_tab;
use super::*;
use crate::editor::panels::steps::companion_connect::{copy_label, SERVER_TOGGLE};
use crate::editor::panels::steps::companion_menu::CAMERA_WHEN;
use crate::editor::panels::steps::companion_rig_ui::{
    RigSlot, RIG_LAYERED, RIG_NONE, RIG_PICKER, RIG_SHEET,
};
use crate::editor::panels::steps::companion_studio::{StudioTab, MIC_GROUP, TALK_BUTTON};
use crate::editor::panels::steps::companion_thresholds::{SIMPLE, STRICTNESS, STUDIO};
use crate::editor::panels::steps::companion_ui::WHERE_GROUP;
use lumap_control::mcp_config::McpClient;
use lumap_core::companion::{AvatarRig, PrivacyTier};

fn enabled() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(&mut h, "Enable AI Companion");
    h.state_mut().editor.project.companion.speak_audio = false;
    settle(&mut h);
    companion_tests::open_more(&mut h);
    h
}

#[test]
fn the_studio_tab_stays_open_when_the_canvas_selection_changes() {
    let _settings = settings_guard();
    let mut h = enabled();
    for tab in StudioTab::ALL {
        assert!(h.query_by_label(tab.label()).is_some(), "no {tab:?} tab");
    }
    studio_tab(&mut h, StudioTab::Presence);
    assert!(h.query_by_label(WHERE_GROUP).is_some());
    h.state_mut().editor.selection = Selection::Surface {
        id: "wall-left".into(),
        mask: None,
    };
    settle(&mut h);
    assert_eq!(h.state().canvas.companion.studio_tab, StudioTab::Presence);
    assert!(h.query_by_label(WHERE_GROUP).is_some());
    assert!(h.query_by_label(MIC_GROUP).is_none(), "only one tab shows");
}

#[test]
fn appearance_turns_the_avatar_rig_on_picks_its_images_and_off_again() {
    let _settings = settings_guard();
    let mut h = enabled();
    assert!(h.state().editor.project.companion.avatar_rig.is_none());
    click(&mut h, RIG_PICKER);
    click(&mut h, RIG_SHEET);
    assert!(matches!(
        h.state().editor.project.companion.avatar_rig,
        Some(AvatarRig::SpriteSheet(_))
    ));
    // Browse fills the sheet's path from the file dialog.
    fake(&mut h, |d| {
        d.media = vec![PathBuf::from("faces/nova_sheet.png")];
    });
    let browse = format!("Browse {}", RigSlot::Sheet.label().to_ascii_lowercase());
    click(&mut h, &browse);
    let Some(AvatarRig::SpriteSheet(sheet)) = h.state().editor.project.companion.avatar_rig.clone()
    else {
        panic!("expected a sprite sheet")
    };
    assert!(sheet.path.ends_with("nova_sheet.png"), "{}", sheet.path);

    click(&mut h, RIG_PICKER);
    click(&mut h, RIG_LAYERED);
    assert!(matches!(
        h.state().editor.project.companion.avatar_rig,
        Some(AvatarRig::Layered(_))
    ));
    for slot in RigSlot::LAYERS {
        assert!(h.query_by_label(slot.label()).is_some(), "{slot:?}");
    }
    click(&mut h, RIG_PICKER);
    click(&mut h, RIG_NONE);
    assert!(h.state().editor.project.companion.avatar_rig.is_none());
}

#[test]
fn privacy_tiers_set_the_senses_and_talk_now_opens_the_push_to_talk_hub() {
    let _settings = settings_guard();
    let mut h = enabled();
    studio_tab(&mut h, StudioTab::Voice);
    click(&mut h, PrivacyTier::AskFirst.label());
    let cfg = h.state().editor.project.companion.clone();
    assert!(cfg.mic.enabled && cfg.mic.push_to_talk && !cfg.allow_camera_view);
    assert_eq!(PrivacyTier::of(&cfg), Some(PrivacyTier::AskFirst));
    assert!(h.query_by_label(TALK_BUTTON).is_none());
    assert!(h.query_by_label(MIC_GROUP).is_none());

    // Open room listens for the wake word and lets the AI use the camera.
    click(&mut h, PrivacyTier::Open.label());
    let cfg = h.state().editor.project.companion.clone();
    assert!(cfg.mic.enabled && !cfg.mic.push_to_talk && cfg.allow_camera_view);
    assert!(h.query_by_label(TALK_BUTTON).is_none());
    assert!(h.query_by_label(MIC_GROUP).is_none());

    click(&mut h, PrivacyTier::Private.label());
    let cfg = h.state().editor.project.companion.clone();
    assert!(!cfg.mic.enabled && !cfg.allow_camera_view && !cfg.vision.enabled);
}

#[test]
fn the_camera_tick_says_when_a_picture_leaves() {
    let _settings = settings_guard();
    let mut h = enabled();
    studio_tab(&mut h, StudioTab::Voice);
    assert!(h.query_by_label(CAMERA_WHEN).is_none());
    click(&mut h, PrivacyTier::Open.label());
    assert!(h.query_by_label(CAMERA_WHEN).is_some());
}

#[test]
fn simple_strictness_moves_both_thresholds_and_studio_shows_them() {
    let _settings = settings_guard();
    let mut h = enabled();
    studio_tab(&mut h, StudioTab::Presence);
    assert!(h.query_by_label("Maximum blur threshold").is_none());
    let before = h.state().editor.project.companion.clone();
    h.get_by_role_and_label(Role::Slider, STRICTNESS)
        .scroll_to_me();
    h.run_steps(20);
    let r = h.get_by_role_and_label(Role::Slider, STRICTNESS).rect();
    drag(
        &mut h,
        r.center(),
        egui::pos2(r.right() - 2.0, r.center().y),
    );
    let after = h.state().editor.project.companion.clone();
    assert!(
        after.max_blur_px < before.max_blur_px - 0.5,
        "stricter allows less blur: {} -> {}",
        before.max_blur_px,
        after.max_blur_px
    );
    assert!(after.min_light > before.min_light + 0.02);

    click(&mut h, STUDIO);
    assert!(h.query_by_label("Maximum blur threshold").is_some());
    assert!(h
        .query_by_role_and_label(Role::Slider, STRICTNESS)
        .is_none());
    click(&mut h, SIMPLE);
    assert!(h
        .query_by_role_and_label(Role::Slider, STRICTNESS)
        .is_some());

    // With both boxes empty the slider sets nothing: its button ticks one, in place.
    h.state_mut().editor.companion_settings(|c| {
        c.auto_avoid_blur = false;
        c.auto_avoid_shadows = false;
    });
    settle(&mut h);
    let fix = "Avoid blurry zones, to set how strict it is";
    click(&mut h, fix);
    assert!(h.state().editor.project.companion.auto_avoid_blur);
    assert!(!h.state().editor.project.companion.auto_avoid_shadows);
    assert!(h.query_by_label(fix).is_none(), "it is not needed now");
}

#[test]
fn connect_ai_runs_the_server_in_place_and_copies_client_set_up() {
    let _settings = settings_guard();
    let mut h = enabled();
    studio_tab(&mut h, StudioTab::Connect);
    click(&mut h, "Developers");
    let free = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    h.state_mut().panels.remote_port = free;
    h.state_mut().editor.remote_host = Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
    assert!(h.state().editor.remote.is_none());
    click(&mut h, SERVER_TOGGLE);
    assert!(h.state().editor.remote.is_some(), "server on {free}");
    let tools = lumap_control::mcp::tool_list(lumap_control::mcp::McpProfile::Companion);
    let n = tools.as_array().unwrap().len();
    assert!(h.query_by_label(&format!("MCP tools ({n})")).is_some());
    click(&mut h, &copy_label(McpClient::ClaudeDesktop));
    assert!(h.state().editor.status.contains("Claude Desktop"));
    click(&mut h, &copy_label(McpClient::Cursor));
    assert!(h.state().editor.status.contains(McpClient::Cursor.file()));
    copied_set_up_holds_only_the_chosen_key(&mut h);
    click(&mut h, SERVER_TOGGLE);
    assert!(h.state().editor.remote.is_none());
}

/// What the next click on `label` puts on the clipboard.
fn copied_by(h: &mut Harness<'static, LumapApp>, label: &str) -> String {
    h.get_by_label(label).scroll_to_me();
    h.run_steps(6);
    h.get_by_label(label).click();
    h.step();
    h.output()
        .platform_output
        .commands
        .iter()
        .find_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{label} copied nothing"))
}

/// The copied set-up carries the key of the profile chosen in **What the AI may do**, and never
/// the phone remote's own token, which gives everything.
fn copied_set_up_holds_only_the_chosen_key(h: &mut Harness<'static, LumapApp>) {
    use lumap_control::mcp::McpProfile;
    let (full, companion, studio) = {
        let remote = h.state().editor.remote.as_ref().unwrap();
        (
            remote.token().to_string(),
            remote.mcp_token(McpProfile::Companion),
            remote.mcp_token(McpProfile::Studio),
        )
    };
    for client in McpClient::ALL {
        let text = copied_by(h, &copy_label(client));
        assert!(
            !text.contains(&full),
            "{client:?} copies the full token: {text}"
        );
        assert!(text.contains(&companion), "{client:?}: {text}");
        assert!(!text.contains(&studio), "{client:?}: {text}");
    }
    click(h, "Everything");
    for client in McpClient::ALL {
        let text = copied_by(h, &copy_label(client));
        assert!(
            !text.contains(&full),
            "{client:?} copies the full token: {text}"
        );
        assert!(text.contains(&studio), "{client:?}: {text}");
        assert!(!text.contains(&companion), "{client:?}: {text}");
    }
    click(h, "Companion only");
}
