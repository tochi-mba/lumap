//! Machine-checked UI audit (same name, no state, too small, stale KNOWN) plus PR regression checks.

use super::a11y_tests::INTERACTIVE;
use super::{app, demo_project, full_show, settings_guard, settle, workspace, LumapApp};
use crate::settings::TextSize;
use eframe::egui::{self, accesskit::Role};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::Harness;
use std::collections::{BTreeMap, BTreeSet};

const KNOWN: &[&str] = &[];
const MIN_HIT_SIDE: f32 = 16.0;

#[derive(Debug, Clone)]
pub(super) struct AuditControl {
    pub role: Role,
    pub name: String,
    pub has_state: bool,
    pub rect: egui::Rect,
}

fn role_needs_state(role: Role) -> bool {
    matches!(
        role,
        Role::CheckBox
            | Role::Switch
            | Role::RadioButton
            | Role::Slider
            | Role::SpinButton
            | Role::ComboBox
    )
}

pub(super) fn collect_controls(h: &Harness<'static, LumapApp>) -> Vec<AuditControl> {
    let zoom = h.ctx.zoom_factor();
    h.query_all(egui_kittest::kittest::by())
        .filter(|node| INTERACTIVE.contains(&node.accesskit_node().role()))
        .map(|node| {
            let ak = node.accesskit_node();
            let role = ak.role();
            let name = ak.label().unwrap_or_default().trim().to_string();
            let value = node.value();
            let has_state = match role {
                Role::CheckBox | Role::Switch | Role::RadioButton => ak.toggled().is_some(),
                Role::Slider | Role::SpinButton => ak.numeric_value().is_some() || value.is_some(),
                Role::ComboBox => value.is_some() || ak.value().is_some(),
                _ => true,
            };
            let r = node.rect();
            let rect = egui::Rect::from_min_max(r.min * zoom, r.max * zoom);
            AuditControl {
                role,
                name,
                has_state,
                rect,
            }
        })
        .collect()
}

pub(super) fn audit_screen(screen: &str, controls: &[AuditControl], known: &[&str]) -> Vec<String> {
    let mut raw_findings: Vec<(String, String)> = Vec::new();
    let mut by_name: BTreeMap<&str, Vec<Role>> = BTreeMap::new();

    for c in controls {
        if c.name.is_empty() {
            raw_findings.push((
                format!("{screen}: unnamed: {:?}", c.role),
                format!(
                    "{screen}: control {:?} at {:?} has no accessible name",
                    c.role, c.rect
                ),
            ));
        } else {
            by_name.entry(c.name.as_str()).or_default().push(c.role);
        }
        if role_needs_state(c.role) && !c.has_state {
            raw_findings.push((
                format!("{screen}: no state: {}", c.name),
                format!(
                    "{screen}: {:?} {:?} exposes no AccessKit value/state",
                    c.role, c.name
                ),
            ));
        }
        if c.rect.width() < MIN_HIT_SIDE || c.rect.height() < MIN_HIT_SIDE {
            raw_findings.push((
                format!("{screen}: too small: {}", c.name),
                format!(
                    "{screen}: {:?} {:?} is {}x{} px (minimum {MIN_HIT_SIDE}x{MIN_HIT_SIDE})",
                    c.role,
                    c.name,
                    c.rect.width(),
                    c.rect.height()
                ),
            ));
        }
    }

    for (name, roles) in by_name {
        let is_slider_pair =
            roles.len() == 2 && roles.contains(&Role::Slider) && roles.contains(&Role::SpinButton);
        if roles.len() > 1 && !is_slider_pair {
            raw_findings.push((
                format!("{screen}: same name: {name}"),
                format!(
                    "{screen}: {} interactive controls ({roles:?}) share accessible name {name:?}",
                    roles.len()
                ),
            ));
        }
    }

    let known_set: BTreeSet<&str> = known.iter().copied().collect();
    let mut matched_known = BTreeSet::new();
    let mut errors = Vec::new();
    for (key, detail) in raw_findings {
        if known_set.contains(key.as_str()) {
            matched_known.insert(key);
        } else {
            errors.push(detail);
        }
    }
    for entry in known {
        if !matched_known.contains(*entry) {
            errors.push(format!(
                "{screen}: stale KNOWN entry {entry:?} did not trigger"
            ));
        }
    }
    errors
}

fn harness_sized(
    editor: lumap_session::Editor,
    width: f32,
    height: f32,
    home: bool,
) -> Harness<'static, LumapApp> {
    let mut state = app(editor);
    state.panels.home = home;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(width, height))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), state);
    crate::theme::apply(&h.ctx);
    h.run_steps(2);
    h
}

#[test]
fn audit_rules_catch_same_name_no_state_too_small_and_stale_known() {
    let normal = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(80.0, 24.0));
    let tiny = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(10.0, 10.0));
    let controls = vec![
        AuditControl {
            role: Role::Button,
            name: "Save".into(),
            has_state: true,
            rect: normal,
        },
        AuditControl {
            role: Role::Button,
            name: "Save".into(),
            has_state: true,
            rect: normal,
        },
        AuditControl {
            role: Role::CheckBox,
            name: "Ambient".into(),
            has_state: false,
            rect: normal,
        },
        AuditControl {
            role: Role::Button,
            name: "Pin".into(),
            has_state: true,
            rect: tiny,
        },
    ];
    let issues = audit_screen("Unit", &controls, &["Unit: same name: Nonexistent"]);
    assert!(
        issues
            .iter()
            .any(|m| m.contains("share accessible name \"Save\"")),
        "{issues:?}"
    );
    assert!(
        issues
            .iter()
            .any(|m| m.contains("\"Ambient\" exposes no AccessKit")),
        "{issues:?}"
    );
    assert!(
        issues.iter().any(|m| m.contains("\"Pin\" is 10x10 px")),
        "{issues:?}"
    );
    assert!(
        issues.iter().any(|m| m.contains("stale KNOWN entry")),
        "{issues:?}"
    );
}

#[test]
fn escape_closes_game_kit_delete_room_and_respects_copilot_precedence() {
    let _settings = settings_guard();
    let mut h = harness_sized(
        lumap_session::Editor::new(demo_project(), None),
        1200.0,
        800.0,
        false,
    );
    h.state_mut().panels.game_kit = Some(lumap_session::stage_kit::KitPacks::ALL);
    h.state_mut().live.assistant.open = true;
    settle(&mut h);

    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().panels.game_kit.is_none());
    assert!(
        h.state().live.assistant.open,
        "Escape closes active modal before Co-Pilot"
    );

    h.state_mut().panels.ask_delete_room = Some(crate::mappings::SavedMapping {
        slug: "room".into(),
        path: std::path::PathBuf::from("room.lumap-map.toml"),
        name: "Room".into(),
        note: String::new(),
        saved_at: 0,
        outputs: 1,
        surfaces: 1,
        has_scan: false,
    });
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().panels.ask_delete_room.is_none());
    assert!(h.state().live.assistant.open);

    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(!h.state().live.assistant.open);
}

#[test]
fn compact_design_panel_toggle_restores_inspector_when_widened() {
    let _settings = settings_guard();
    let mut h = harness_sized(
        lumap_session::Editor::new(demo_project(), None),
        820.0,
        640.0,
        false,
    );
    workspace(&mut h, "Design");
    assert!(!h.state().panels.compact_inspector);

    h.get_by_label("Layout").click();
    settle(&mut h);
    h.get_by_label("Show inspector").click();
    settle(&mut h);
    assert!(h.state().panels.compact_inspector);

    h.get_by_label("Layout").click();
    settle(&mut h);
    h.get_by_label("Show browser").click();
    settle(&mut h);
    assert!(!h.state().panels.compact_inspector);
}

#[test]
fn full_show_workspaces_pass_machine_audit() {
    let _settings = settings_guard();
    let mut problems = Vec::new();
    let configs = [
        ("1400x900", 1400.0, 900.0, TextSize::Normal),
        ("1024x680", 1024.0, 680.0, TextSize::Normal),
        ("800x500", 800.0, 500.0, TextSize::Normal),
        ("1400x900-larger", 1400.0, 900.0, TextSize::Larger),
    ];

    for (size_tag, w, h_px, text_size) in configs {
        // Welcome screen.
        let mut h = harness_sized(full_show(), w, h_px, true);
        h.state_mut().settings.text_size = text_size;
        h.ctx.set_zoom_factor(text_size.zoom());
        settle(&mut h);
        let welcome_controls = collect_controls(&h);
        problems.extend(audit_screen(
            &format!("{size_tag}/Welcome"),
            &welcome_controls,
            &[],
        ));

        // Editor workspaces.
        h.state_mut().panels.home = false;
        settle(&mut h);
        for tab in ["Rig", "Design", "Ambient", "Interactive", "Perform"] {
            workspace(&mut h, tab);
            let controls = collect_controls(&h);
            problems.extend(audit_screen(&format!("{size_tag}/{tab}"), &controls, &[]));
        }

        // Show mode.
        h.state_mut().editor.enter_show_mode();
        settle(&mut h);
        let show_controls = collect_controls(&h);
        problems.extend(audit_screen(
            &format!("{size_tag}/ShowMode"),
            &show_controls,
            &[],
        ));
    }

    assert!(
        KNOWN.is_empty() || !problems.is_empty(),
        "stale KNOWN list should be empty when zero failures exist"
    );
    assert!(
        problems.is_empty(),
        "machine UI audit found issues:\n{}",
        problems.join("\n")
    );
}
