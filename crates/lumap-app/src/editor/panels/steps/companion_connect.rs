//! Companion studio, Connect AI: the companion API and MCP server switched on in place (no trip
//! to Control > Phone remote), set-up text for Claude Desktop and Cursor copied in one click,
//! every MCP tool the chosen profile offers, and the SDK export.

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_control::mcp::McpProfile;
use lumap_control::mcp_config::{client_config, McpClient};

/// The server switch.
pub const SERVER_TOGGLE: &str = "Run the companion API and MCP server";
/// The copy-the-endpoint button.
pub const COPY_ENDPOINT: &str = "Copy MCP endpoint";

/// What the copy buttons are called for `client`.
#[must_use]
pub fn copy_label(client: McpClient) -> String {
    format!("Copy {} set-up", client.label())
}

/// What `profile` is called on screen.
#[must_use]
pub fn profile_name(profile: McpProfile) -> &'static str {
    match profile {
        McpProfile::Companion => "Companion only",
        McpProfile::Show => "Companion and show",
        McpProfile::Studio => "Everything",
    }
}

/// The Connect AI tab.
pub fn connect_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Companion API and MCP server");
    let running = editor.remote.is_some();
    let mut on = running;
    if ui
        .checkbox(&mut on, SERVER_TOGGLE)
        .on_hover_text(
            "The same server as the phone remote: any AI on this network can see the room and \
             drive the companion through it.",
        )
        .changed()
    {
        actions.remote_port = Some(if on { state.remote_port } else { 0 });
    }
    let Some(base) = editor.remote_plain_base_url().filter(|_| running) else {
        ui.label(
            RichText::new(format!(
                "Off. It listens on port {} when on.",
                state.remote_port
            ))
            .weak()
            .small(),
        );
        sdk(ui, editor, actions);
        return;
    };

    let profile = profile_picker(ui);
    // The AI gets the key of the profile chosen above, never the phone remote's own token: the
    // key is the limit, whatever the AI asks for.
    let token = editor
        .remote
        .as_ref()
        .map(|r| r.mcp_token(profile))
        .unwrap_or_default();

    let endpoint = if profile == McpProfile::Companion {
        format!("{base}/api/companion/mcp")
    } else {
        format!("{base}/api/companion/mcp?profile={}", profile.as_str())
    };
    ui.label(RichText::new(&endpoint).monospace().small());
    let exe = std::env::current_exe()
        .ok()
        .map_or_else(|| "lumap".to_string(), |p| p.display().to_string());
    ui.horizontal_wrapped(|ui| {
        if ui.button(COPY_ENDPOINT).clicked() {
            ui.ctx().copy_text(endpoint.clone());
            editor.status = "Copied the MCP endpoint".into();
        }
        for client in McpClient::ALL {
            if ui
                .button(copy_label(client))
                .on_hover_text(format!("Paste it into {}", client.file()))
                .clicked()
            {
                ui.ctx()
                    .copy_text(client_config(client, &base, &token, profile, &exe));
                editor.status = format!(
                    "Copied the {} set-up: paste it into {}",
                    client.label(),
                    client.file()
                );
            }
        }
    });
    ui.label(
        RichText::new(
            "The set-up holds a key that lets an AI do only what you chose above. Share it only \
             with your own AI, and copy it again after you change the choice. It stays the same \
             when lumap restarts, until you revoke it.",
        )
        .weak()
        .small(),
    );
    super::super::lab_pill::ai_keys(ui, &mut state.lab, true);

    let tools = lumap_control::mcp::tool_list(profile);
    let list = tools.as_array().cloned().unwrap_or_default();
    egui::CollapsingHeader::new(format!("MCP tools ({})", list.len()))
        .id_salt("lumap-companion-mcp-tools")
        .show(ui, |ui| {
            for t in &list {
                let name = t["name"].as_str().unwrap_or_default();
                let desc = t["description"].as_str().unwrap_or_default();
                let short: String = desc.chars().take(110).collect();
                ui.label(RichText::new(name).monospace().small())
                    .on_hover_text(desc);
                ui.label(RichText::new(short).weak().small());
            }
        });
    sdk(ui, editor, actions);
}

/// Which MCP tools the AI gets; the choice lasts as long as the window.
fn profile_picker(ui: &mut egui::Ui) -> McpProfile {
    let profile_key = ui.make_persistent_id("lumap-companion-mcp-profile");
    let mut profile: McpProfile = ui.data(|d| d.get_temp(profile_key)).unwrap_or_default();
    ui.label(RichText::new("What the AI may do").weak().small());
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for (p, says) in [
            (
                McpProfile::Companion,
                "Move, speak, show cards and set up the companion",
            ),
            (
                McpProfile::Show,
                "Also read the show and run the commands that are safe while it runs",
            ),
            (
                McpProfile::Studio,
                "Every command an AI may run, editing included",
            ),
        ] {
            if crate::theme::choice(ui, profile == p, profile_name(p))
                .on_hover_text(says)
                .clicked()
            {
                profile = p;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(profile_key, profile));
    profile
}

fn sdk(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    super::companion_ui::sdk_footer_section(ui, editor, actions);
    ui.label(
        RichText::new(
            "The SDK folder also holds mcp_tools.json, avatar_rig_examples.json and Claude \
             Desktop and Cursor set-up files (paste the key from a copied set-up into them).",
        )
        .weak()
        .small(),
    );
}
