//! Phone Cast & Surface Drop Rules inspector card for the Ambient workspace.
//!
//! Integration hook for coordinator (`ambient.rs`):
//! - `mod cast_rules;`
//! - `cast_rules::section(ui, editor);`

use crate::editor::panels::missing::{self, Step};
use crate::editor::Editor;
use crate::theme::{self, PillTone};
use eframe::egui::{self, RichText};
use lumap_core::cast_rules::{
    CastKind, CastRuleOverride, CastRulesConfig, ConflictPolicy, TargetWidgetFilter,
};

/// Ambient card section **"Phone Cast & drop rules"** for customizing how phone-cast
/// photos, videos, links, and notes interact with already-occupied walls.
pub(super) fn section(ui: &mut egui::Ui, editor: &mut Editor) {
    theme::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        if editor.project.surfaces.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(false, theme::Switch::toggle(false, "Phone Cast & drop rules"))
                    .on_disabled_hover_text(
                        "Map at least one wall in Design to configure Phone Cast drop rules.",
                    );
            });
            let step = Step::for_surface(editor);
            missing::row(ui, editor, step, "set drop rules", Vec::new());
            return;
        }

        let cfg = editor.cast_rules();
        header_row(ui, editor, &cfg);
        ui.add_space(4.0);
        defaults_grid(ui, editor, &cfg);

        if cfg.rules.is_empty() {
            ui.label(
                RichText::new(
                    "No per-wall or per-widget rules yet -- add one to keep clocks or games unobstructed.",
                )
                .weak()
                .small(),
            );
            return;
        }

        ui.add_space(4.0);
        rules_list(ui, editor, &cfg);
    });
}

fn header_row(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CastRulesConfig) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new("Phone Cast & drop rules").strong());
        let pill_txt = if cfg.rules.is_empty() {
            format!("Default: {}", cfg.default_policy.label())
        } else {
            format!("{} custom rules", cfg.rules.len())
        };
        let tone = if cfg.rules.is_empty() {
            PillTone::Neutral
        } else {
            PillTone::Signal
        };
        theme::pill_tone(ui, &pill_txt, tone).on_hover_text(
            "Active Phone Cast conflict policy when casting onto an occupied surface.",
        );

        let add_btn = theme::named(
            ui.add(
                egui::Button::new("Add drop rule")
                    .small()
                    .min_size(egui::vec2(18.0, 20.0)),
            )
            .on_hover_text("Add a conditional rule by wall, payload type, or existing widget."),
            "Add Phone Cast drop rule",
        );
        if add_btn.clicked() {
            editor.edit_cast_rules("Add Phone Cast drop rule", |c| {
                let id = c.fresh_rule_id("rule");
                c.rules.push(CastRuleOverride {
                    id,
                    existing_filter: TargetWidgetFilter::Clock,
                    policy: ConflictPolicy::SideBySideSplit,
                    ..Default::default()
                });
            });
        }

        let reset_btn = theme::named(
            ui.add_enabled(
                !cfg.is_empty(),
                egui::Button::new("Reset drop rules")
                    .small()
                    .min_size(egui::vec2(18.0, 20.0)),
            )
            .on_hover_text("Restore default Phone Cast policy and clear custom rules.")
            .on_disabled_hover_text("Drop rules are already at their defaults."),
            "Reset Phone Cast drop rules",
        );
        if reset_btn.clicked() {
            editor.edit_cast_rules("Reset Phone Cast drop rules", |c| {
                *c = CastRulesConfig::default();
            });
        }
    });
}

fn defaults_grid(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CastRulesConfig) {
    egui::Grid::new("lumap-cast-defaults-grid")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let lbl = ui.label("Default drop policy");
            let mut next_policy = cfg.default_policy;
            let cur_txt = next_policy.label();
            let combo = egui::ComboBox::from_id_salt("lumap-cast-default-policy")
                .selected_text(cur_txt)
                .show_ui(ui, |ui| {
                    for &policy in &ConflictPolicy::ALL {
                        ui.selectable_value(&mut next_policy, policy, policy.label())
                            .on_hover_text(policy.summary());
                    }
                });
            combo.response.widget_info({
                let val = cur_txt.to_string();
                move || {
                    let mut info = egui::WidgetInfo::labeled(
                        egui::Role::ComboBox,
                        true,
                        "Default drop policy",
                    );
                    info.current_text_value = Some(val.clone());
                    info
                }
            });
            combo.response.labelled_by(lbl.id).on_hover_text(
                "What happens when casting onto an occupied wall without a more specific rule.",
            );
            ui.end_row();
            if next_policy != cfg.default_policy {
                editor.edit_cast_rules("Change default drop policy", |c| {
                    c.default_policy = next_policy;
                });
            }

            let dur_lbl = ui.label("Temporary overlay duration");
            let mut secs = cfg.temporary_overlay_secs;
            let dur_resp = ui
                .add(egui::DragValue::new(&mut secs).range(5..=300).suffix(" s"))
                .labelled_by(dur_lbl.id)
                .on_hover_text("How long a Temporary overlay cast stays before fading back.");
            ui.end_row();
            if dur_resp.changed() {
                editor.edit_cast_rules("Change cast overlay duration", |c| {
                    c.temporary_overlay_secs = secs;
                });
            }
        });
}

fn rules_list(ui: &mut egui::Ui, editor: &mut Editor, cfg: &CastRulesConfig) {
    let surfaces: Vec<String> = editor
        .project
        .surfaces
        .iter()
        .map(|s| s.id.clone())
        .collect();
    let mut remove_idx: Option<usize> = None;

    for (idx, rule) in cfg.rules.iter().enumerate() {
        ui.horizontal_wrapped(|ui| {
            rule_surface_combo(ui, editor, idx, rule, &surfaces);
            rule_kind_combo(ui, editor, idx, rule);
            rule_filter_combo(ui, editor, idx, rule);
            rule_policy_combo(ui, editor, idx, rule);

            if rule.policy == ConflictPolicy::TemporaryOverlay {
                let mut ov_secs = rule.overlay_secs;
                let ov_resp = theme::named(
                    ui.add(
                        egui::DragValue::new(&mut ov_secs)
                            .range(5..=300)
                            .suffix(" s"),
                    )
                    .on_hover_text("Overlay duration in seconds for this rule."),
                    &format!("Overlay seconds for cast rule {}", idx + 1),
                );
                if ov_resp.changed() {
                    editor.edit_cast_rules("Edit cast rule duration", |c| {
                        if let Some(r) = c.rules.get_mut(idx) {
                            r.overlay_secs = ov_secs;
                        }
                    });
                }
            }

            let del = theme::named(
                ui.add(
                    crate::theme::danger("Remove rule")
                        .small()
                        .min_size(egui::vec2(18.0, 20.0)),
                )
                .on_hover_text("Delete this Phone Cast drop rule."),
                &format!("Remove cast rule {}", idx + 1),
            );
            if del.clicked() {
                remove_idx = Some(idx);
            }
        });
    }

    if let Some(idx) = remove_idx {
        editor.edit_cast_rules("Remove cast rule", |c| {
            if idx < c.rules.len() {
                c.rules.remove(idx);
            }
        });
    }
}

fn rule_surface_combo(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    idx: usize,
    rule: &CastRuleOverride,
    surfaces: &[String],
) {
    let cur = rule.surface_id.clone();
    let label = cur.as_deref().unwrap_or("Any wall");
    let mut next = cur.clone();
    let combo = egui::ComboBox::from_id_salt(("cast-rule-surface", idx))
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut next, None, "Any wall");
            for sid in surfaces {
                ui.selectable_value(&mut next, Some(sid.clone()), sid.as_str());
            }
        });
    let a11y = format!("Target wall for rule {}", idx + 1);
    let val = label.to_string();
    combo.response.widget_info(move || {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, a11y.clone());
        info.current_text_value = Some(val.clone());
        info
    });
    combo
        .response
        .on_hover_text("Limit this rule to one wall, or apply across all mapped walls.");
    if next != cur {
        editor.edit_cast_rules("Edit cast rule wall", |c| {
            if let Some(r) = c.rules.get_mut(idx) {
                r.surface_id = next;
            }
        });
    }
}

fn rule_kind_combo(ui: &mut egui::Ui, editor: &mut Editor, idx: usize, rule: &CastRuleOverride) {
    let cur = rule.cast_kind;
    let label = cur.map_or("Any payload", CastKind::label);
    let mut next = cur;
    let combo = egui::ComboBox::from_id_salt(("cast-rule-kind", idx))
        .selected_text(label)
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut next, None, "Any payload");
            for &k in &CastKind::ALL {
                ui.selectable_value(&mut next, Some(k), k.label());
            }
        });
    let a11y = format!("Cast payload type for rule {}", idx + 1);
    let val = label.to_string();
    combo.response.widget_info(move || {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, a11y.clone());
        info.current_text_value = Some(val.clone());
        info
    });
    combo.response.on_hover_text(
        "Filter by cast payload kind (Web link, Image, Video clip, Text note, or Preset).",
    );
    if next != cur {
        editor.edit_cast_rules("Edit cast rule payload kind", |c| {
            if let Some(r) = c.rules.get_mut(idx) {
                r.cast_kind = next;
            }
        });
    }
}

fn rule_filter_combo(ui: &mut egui::Ui, editor: &mut Editor, idx: usize, rule: &CastRuleOverride) {
    let cur = rule.existing_filter;
    let label = cur.label();
    let mut next = cur;
    let combo = egui::ComboBox::from_id_salt(("cast-rule-filter", idx))
        .selected_text(label)
        .show_ui(ui, |ui| {
            for &f in &TargetWidgetFilter::ALL {
                ui.selectable_value(&mut next, f, f.label());
            }
        });
    let a11y = format!("Existing widget filter for rule {}", idx + 1);
    let val = label.to_string();
    combo.response.widget_info(move || {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, a11y.clone());
        info.current_text_value = Some(val.clone());
        info
    });
    combo
        .response
        .on_hover_text("Match when the target wall currently holds this widget or piece.");
    if next != cur {
        editor.edit_cast_rules("Edit cast rule widget filter", |c| {
            if let Some(r) = c.rules.get_mut(idx) {
                r.existing_filter = next;
            }
        });
    }
}

fn rule_policy_combo(ui: &mut egui::Ui, editor: &mut Editor, idx: usize, rule: &CastRuleOverride) {
    let cur = rule.policy;
    let label = cur.label();
    let mut next = cur;
    let combo = egui::ComboBox::from_id_salt(("cast-rule-policy", idx))
        .selected_text(label)
        .show_ui(ui, |ui| {
            for &p in &ConflictPolicy::ALL {
                ui.selectable_value(&mut next, p, p.label())
                    .on_hover_text(p.summary());
            }
        });
    let a11y = format!("Drop policy for rule {}", idx + 1);
    let val = label.to_string();
    combo.response.widget_info(move || {
        let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, a11y.clone());
        info.current_text_value = Some(val.clone());
        info
    });
    combo.response.on_hover_text(cur.summary());
    if next != cur {
        editor.edit_cast_rules("Edit cast rule policy", |c| {
            if let Some(r) = c.rules.get_mut(idx) {
                r.policy = next;
            }
        });
    }
}
