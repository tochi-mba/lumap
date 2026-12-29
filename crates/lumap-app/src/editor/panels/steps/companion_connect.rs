//! Companion studio, Connect AI: the companion API and MCP server switched on in place (no trip
//! to Control > Phone remote), set-up text for Claude Desktop and Cursor copied in one click,
//! every MCP tool the chosen profile offers, and the SDK export.

#[path = "../../companion_wizard.rs"]
pub mod companion_wizard;

use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_control::mcp::McpProfile;
use lumap_control::mcp_config::{client_config, McpClient};

/// The server switch.
pub const SERVER_TOGGLE: &str = "Run the companion API and MCP server";
/// The switch allowing the companion to make looks, effects, and masks as a try.
pub const MAKE_THINGS_TOGGLE: &str = "May make looks and effects for me";
/// The copy-the-endpoint button.
pub const COPY_ENDPOINT: &str = "Copy MCP endpoint";

/// What the copy buttons are called for `client`.
#[must_use]
pub fn copy_label(client: McpClient) -> String {
    format!("Copy {} set-up", client.label())
}

/// The Connect AI tab.
pub fn connect_tab(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let open_key = ui.make_persistent_id("lumap-companion-wizard-open");
    let state_key = ui.make_persistent_id("lumap-companion-wizard-state");
    let mut open: bool = ui.data(|d| d.get_temp(open_key)).unwrap_or(false);
    if ui
        .button(companion_wizard::WIZARD_TITLE)
        .on_hover_text("Open the optional six-step guided companion setup")
        .clicked()
    {
        open = true;
    }
    ui.data_mut(|d| d.insert_temp(open_key, open));
    if open {
        let mut wizard: companion_wizard::CompanionWizardState =
            ui.data(|d| d.get_temp(state_key)).unwrap_or_default();
        let mut still_open = open;
        egui::Window::new(companion_wizard::WIZARD_TITLE)
            .id(ui.make_persistent_id("lumap-companion-wizard-window"))
            .open(&mut still_open)
            .resizable(true)
            .show(ui.ctx(), |ui| {
                companion_wizard::show(ui, editor, state, actions, &mut wizard);
            });
        ui.data_mut(|d| {
            d.insert_temp(open_key, still_open);
            d.insert_temp(state_key, wizard);
        });
    }
    ui.add_space(4.0);
    developer_kit_body(ui, editor, state, actions);
}

/// The API and MCP server switch, endpoint copy buttons, tool list, and SDK export.
pub(super) fn developer_kit_body(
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
    let mut may_make = editor.project.companion.allow_make_things;
    if ui
        .checkbox(&mut may_make, MAKE_THINGS_TOGGLE)
        .on_hover_text(
            "Off by default. Lets the companion show a look, effect, or mask as a try and ask \
             'Keep it?' before anything is saved. During a live show it only suggests. Uses the \
             built-in AI's normal run cost when you ask lumap's own companion.",
        )
        .changed()
    {
        editor.edit_named("Toggle companion make things", |p| {
            p.companion.allow_make_things = may_make;
        });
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
             with your own AI, and copy it again after you change the choice.",
        )
        .weak()
        .small(),
    );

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
        for (p, label, says) in [
            (
                McpProfile::Companion,
                "Companion only",
                "Move, speak, show cards and set up the companion",
            ),
            (
                McpProfile::Show,
                "Companion and show",
                "Also read the show and run the commands that are safe while it runs",
            ),
            (
                McpProfile::Studio,
                "Everything",
                "Every command an AI may run, editing included",
            ),
        ] {
            if crate::theme::choice(ui, profile == p, label)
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
