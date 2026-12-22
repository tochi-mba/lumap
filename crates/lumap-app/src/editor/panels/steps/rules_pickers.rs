//! Project-aware `ComboBox` pickers for the Automations lane editors.

use eframe::egui;
use lumap_core::cammap::Gesture;
use lumap_core::project::{Project, SourceKind};

/// Known weekday names matching `RuleTrigger::Schedule::weekday`.
pub use lumap_core::rules::watch::WEEKDAYS;

/// Snapshot of project IDs used to populate Automation pickers without holding `&Project`.
pub struct RulePickContext {
    pub cues: Vec<(String, String)>,
    pub surfaces: Vec<String>,
    pub zones: Vec<String>,
    pub songs: Vec<String>,
    pub params: Vec<String>,
    /// Ambient piece ids.
    pub pieces: Vec<String>,
    /// Pet source ids.
    pub pets: Vec<String>,
    /// Room effects that have a big moment, as `(id, display_label)`.
    pub moments: Vec<(String, String)>,
    /// Configured smart home targets as `(id, display_label, is_home_assistant)`.
    pub smart_home_targets: Vec<(String, String, bool)>,
    /// Configured inbound webhooks as `(id, display_label)`.
    pub inbound_hooks: Vec<(String, String)>,
}

impl RulePickContext {
    /// Collects cues, surfaces, camera zones, songs, and common numeric OSC params from `project`.
    #[must_use]
    pub fn from_project(project: &Project) -> Self {
        let cues = project
            .cues
            .iter()
            .map(|c| {
                let label = if c.name.trim().is_empty() {
                    c.id.clone()
                } else {
                    format!("{} ({})", c.name, c.id)
                };
                (c.id.clone(), label)
            })
            .collect();
        let surfaces: Vec<String> = project.surfaces.iter().map(|s| s.id.clone()).collect();
        let zones = project.camera.zones.iter().map(|z| z.id.clone()).collect();
        let songs = project
            .soundtrack
            .tracks
            .iter()
            .map(lumap_core::soundtrack::Track::label)
            .collect();
        let mut params = vec![
            "/show/master".to_string(),
            "/ambient/level".to_string(),
            "/ambient/sound_level".to_string(),
            "/lightbar/brightness".to_string(),
        ];
        for s in &surfaces {
            params.push(format!("/surface/{s}/opacity"));
        }
        for o in &project.outputs {
            params.push(format!("/output/{}/brightness", o.id));
        }
        params.push("/show/blackout".to_string());
        params.push("/ambient/enabled".to_string());
        let pieces = project
            .ambient
            .pieces
            .iter()
            .map(|p| p.id.clone())
            .collect();
        let pets = project
            .sources
            .iter()
            .filter(|s| matches!(s.kind, SourceKind::Pet(_)))
            .map(|s| s.id.clone())
            .collect();
        let moments = project
            .sources
            .iter()
            .filter_map(|s| match &s.kind {
                SourceKind::Room { effect, .. } if effect.moment().is_some() => {
                    Some((s.id.clone(), format!("{} ({})", effect.label(), s.id)))
                }
                SourceKind::Generator { pattern, .. } if pattern.moment().is_some() => {
                    Some((s.id.clone(), format!("{} ({})", pattern.label(), s.id)))
                }
                _ => None,
            })
            .collect();
        let smart_home_targets = project
            .smart_home
            .targets
            .iter()
            .map(|t| {
                let label = if t.name.trim().is_empty() {
                    t.id.clone()
                } else {
                    format!("{} ({})", t.display_name(), t.id)
                };
                (t.id.clone(), label, t.is_home_assistant)
            })
            .collect();
        let inbound_hooks = project
            .smart_home
            .inbound_hooks
            .iter()
            .map(|h| {
                let label = if h.name.trim().is_empty() {
                    h.id.clone()
                } else {
                    format!("{} ({})", h.display_name(), h.id)
                };
                (h.id.clone(), label)
            })
            .collect();
        Self {
            cues,
            surfaces,
            zones,
            songs,
            params,
            pieces,
            pets,
            moments,
            smart_home_targets,
            inbound_hooks,
        }
    }

    #[must_use]
    pub fn default_surface(&self) -> String {
        self.surfaces
            .first()
            .cloned()
            .unwrap_or_else(|| "surface".into())
    }

    #[must_use]
    pub fn default_zone(&self) -> String {
        self.zones.first().cloned().unwrap_or_else(|| "zone".into())
    }
}

pub fn cue_picker(
    ui: &mut egui::Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    cue: &mut String,
    ctx: &RulePickContext,
    empty_label: &str,
) {
    let selected = if cue.trim().is_empty() {
        empty_label.to_string()
    } else {
        ctx.cues
            .iter()
            .find(|(id, _)| id == cue)
            .map_or_else(|| cue.clone(), |(_, label)| label.clone())
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(120.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(cue, String::new(), empty_label);
            for (cid, label) in &ctx.cues {
                ui.selectable_value(cue, cid.clone(), label);
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Cue"));
}

pub fn surface_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    surface: &mut String,
    ctx: &RulePickContext,
) {
    let selected = if surface.trim().is_empty() {
        "Choose surface".to_string()
    } else {
        surface.clone()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(110.0)
        .show_ui(ui, |ui| {
            for sid in &ctx.surfaces {
                ui.selectable_value(surface, sid.clone(), sid.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Surface"));
}

pub fn zone_picker(ui: &mut egui::Ui, rule_id: &str, zone: &mut String, ctx: &RulePickContext) {
    let selected = if zone.trim().is_empty() {
        "zone".to_string()
    } else {
        zone.clone()
    };
    egui::ComboBox::from_id_salt(("rule-cam-zone", rule_id))
        .selected_text(selected)
        .width(105.0)
        .show_ui(ui, |ui| {
            if ctx.zones.is_empty() {
                ui.selectable_value(zone, "zone".to_string(), "zone");
            }
            for zid in &ctx.zones {
                ui.selectable_value(zone, zid.clone(), zid.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Camera zone"));
}

pub fn gesture_picker(ui: &mut egui::Ui, rule_id: &str, gesture: &mut String) {
    let mut current_label = if gesture.trim().is_empty() || gesture.trim() == "*" {
        "Any gesture"
    } else {
        gesture.as_str()
    };
    for g in Gesture::ALL {
        if format!("{g:?}").eq_ignore_ascii_case(gesture.trim()) {
            current_label = g.label();
            break;
        }
    }
    egui::ComboBox::from_id_salt(("rule-gesture", rule_id))
        .selected_text(current_label)
        .width(115.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(gesture, String::new(), "Any gesture");
            for g in Gesture::ALL {
                let key = format!("{g:?}").to_ascii_lowercase();
                ui.selectable_value(gesture, key, g.label());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Hand gesture"));
    super::try_hand::small_door(ui);
}

pub fn weekday_picker(ui: &mut egui::Ui, rule_id: &str, weekday: &mut Option<String>) {
    let selected = weekday
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Every day");
    egui::ComboBox::from_id_salt(("rule-weekday", rule_id))
        .selected_text(selected)
        .width(100.0)
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(weekday.is_none(), "Every day")
                .clicked()
            {
                *weekday = None;
            }
            for day in WEEKDAYS {
                if ui
                    .selectable_label(weekday.as_deref() == Some(day), day)
                    .clicked()
                {
                    *weekday = Some(day.to_string());
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Weekday"));
}

pub fn song_picker(ui: &mut egui::Ui, rule_id: &str, song: &mut String, ctx: &RulePickContext) {
    let selected = if song.trim().is_empty() {
        "Any track"
    } else {
        song.as_str()
    };
    egui::ComboBox::from_id_salt(("rule-song", rule_id))
        .selected_text(selected)
        .width(115.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(song, String::new(), "Any track");
            for tr in &ctx.songs {
                ui.selectable_value(song, tr.clone(), tr.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Song"));
}

fn friendly_param_label(address: &str) -> String {
    match address.trim() {
        "" => "Choose setting".to_string(),
        "/show/master" => "Master brightness".to_string(),
        "/ambient/level" => "Ambient brightness".to_string(),
        "/ambient/sound_level" => "Ambient sound level".to_string(),
        "/lightbar/brightness" => "Controller light brightness".to_string(),
        "/show/blackout" => "Blackout".to_string(),
        "/ambient/enabled" => "Ambient scene enabled".to_string(),
        other => {
            if let Some(rest) = other.strip_prefix("/surface/") {
                if let Some(id) = rest.strip_suffix("/opacity") {
                    return format!("Surface {id} opacity");
                }
            }
            if let Some(rest) = other.strip_prefix("/output/") {
                if let Some(id) = rest.strip_suffix("/brightness") {
                    return format!("Projector {id} brightness");
                }
            }
            other.to_string()
        }
    }
}

pub fn param_picker(
    ui: &mut egui::Ui,
    rule_id: &str,
    i: usize,
    address: &mut String,
    ctx: &RulePickContext,
) {
    let selected = friendly_param_label(address);
    let shown = selected.clone();
    egui::ComboBox::from_id_salt(("rule-param-addr", rule_id, i))
        .selected_text(selected)
        .width(150.0)
        .show_ui(ui, |ui| {
            for p in &ctx.params {
                ui.selectable_value(address, p.clone(), friendly_param_label(p));
            }
        })
        .response
        .widget_info(move || {
            let mut info = egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Setting");
            info.current_text_value = Some(shown.clone());
            info
        });
}

/// Picks an Atmosphere by its name.
pub fn atmosphere_picker(ui: &mut egui::Ui, id_salt: (&str, &str, usize), preset: &mut String) {
    use crate::editor::state::ambient::AmbientPreset;
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(preset.as_str())
        .width(110.0)
        .show_ui(ui, |ui| {
            for p in AmbientPreset::ALL {
                let on = preset.eq_ignore_ascii_case(p.label());
                if ui.selectable_label(on, p.label()).clicked() {
                    *preset = p.label().to_string();
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Atmosphere"));
}

/// Picks a style pack.
pub fn style_pack_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    pack: &mut lumap_core::style_pack::StylePack,
) {
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(pack.label())
        .width(110.0)
        .show_ui(ui, |ui| {
            for p in lumap_core::style_pack::StylePack::ALL {
                ui.selectable_value(pack, p, p.label());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Style pack"));
}

/// Picks an ambient piece.
pub fn piece_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    piece: &mut String,
    ctx: &RulePickContext,
) {
    let selected = if piece.trim().is_empty() {
        "Choose piece".to_string()
    } else {
        piece.clone()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(110.0)
        .show_ui(ui, |ui| {
            if ctx.pieces.is_empty() {
                ui.label("No ambient pieces yet: add one in Ambient.");
            }
            for pid in &ctx.pieces {
                ui.selectable_value(piece, pid.clone(), pid.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Ambient piece"));
}

/// Picks which pet acts (`""` = every pet).
pub fn pet_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    creature: &mut String,
    ctx: &RulePickContext,
) {
    let selected = if creature.trim().is_empty() {
        "Every pet".to_string()
    } else {
        creature.clone()
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(100.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(creature, String::new(), "Every pet");
            for pid in &ctx.pets {
                ui.selectable_value(creature, pid.clone(), pid.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Pet"));
}

/// Picks which room effect does its big moment (`""` = every one on the wall).
pub fn moment_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    effect: &mut String,
    ctx: &RulePickContext,
) {
    const EVERY: &str = "Every effect on the wall";
    let known = ctx.moments.iter().find(|(id, _)| id == effect.trim());
    let selected = match known {
        Some((_, label)) => label.clone(),
        None if effect.trim().is_empty() => EVERY.to_string(),
        None => effect.clone(),
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(150.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(effect, String::new(), EVERY);
            for (id, label) in &ctx.moments {
                ui.selectable_value(effect, id.clone(), label.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Room effect"));
}

/// Picks the pet's pose.
pub fn pose_picker(ui: &mut egui::Ui, id_salt: (&str, &str, usize), pose: &mut String) {
    use lumap_core::pet::PetPose;
    let current = PetPose::parse(pose).map_or("Choose pose", PetPose::label);
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(current)
        .width(80.0)
        .show_ui(ui, |ui| {
            for p in PetPose::ALL {
                let on = PetPose::parse(pose) == Some(p);
                if ui.selectable_label(on, p.label()).clicked() {
                    *pose = p.label().to_ascii_lowercase();
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Pet pose"));
}

pub fn rumble_picker(ui: &mut egui::Ui, rule_id: &str, i: usize, spec: &mut String) {
    let extra = [
        ("Doorbell / Double", "door"),
        ("Loud Buzz (12 Hz)", "1.0,1.0,900,12"),
    ];
    let chosen = super::lamp_ui::RUMBLE_CHOICES
        .iter()
        .find(|(_, k, _)| *k == spec)
        .map(|(l, _, _)| *l)
        .or_else(|| extra.iter().find(|(_, k)| *k == spec).map(|(l, _)| *l))
        .unwrap_or("Custom");
    egui::ComboBox::from_id_salt(("rule-rumble", rule_id, i))
        .selected_text(chosen)
        .show_ui(ui, |ui| {
            for &(lbl, key, _) in super::lamp_ui::RUMBLE_CHOICES {
                if ui.selectable_label(spec == key, lbl).clicked() {
                    *spec = key.to_string();
                }
            }
            for &(lbl, key) in &extra {
                if ui.selectable_label(spec == key, lbl).clicked() {
                    *spec = key.to_string();
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Rumble preset"));
}

/// Picks a configured smart home target (`SmartHomeTarget`) by id.
pub fn smart_home_target_picker(
    ui: &mut egui::Ui,
    id_salt: (&str, &str, usize),
    target_id: &mut String,
    ctx: &RulePickContext,
) {
    let selected = if target_id.trim().is_empty() {
        "Choose target".to_string()
    } else {
        ctx.smart_home_targets
            .iter()
            .find(|(id, _, _)| id == target_id.trim())
            .map_or_else(|| target_id.clone(), |(_, label, _)| label.clone())
    };
    egui::ComboBox::from_id_salt(id_salt)
        .selected_text(selected)
        .width(140.0)
        .show_ui(ui, |ui| {
            if ctx.smart_home_targets.is_empty() {
                ui.label("No smart home targets yet: add one in Perform > Control.");
            }
            for (tid, label, _) in &ctx.smart_home_targets {
                ui.selectable_value(target_id, tid.clone(), label.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Smart home target"));
}

/// Picks an inbound webhook endpoint (`InboundHookConfig`) or blank for any hook.
pub fn inbound_hook_picker(
    ui: &mut egui::Ui,
    rule_id: &str,
    hook_id: &mut String,
    ctx: &RulePickContext,
) {
    let selected = if hook_id.trim().is_empty() || hook_id.trim() == "*" {
        "Any inbound webhook".to_string()
    } else {
        ctx.inbound_hooks
            .iter()
            .find(|(id, _)| id == hook_id.trim())
            .map_or_else(|| hook_id.clone(), |(_, label)| label.clone())
    };
    egui::ComboBox::from_id_salt(("rule-inbound-hook", rule_id))
        .selected_text(selected)
        .width(135.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(hook_id, String::new(), "Any inbound webhook");
            for (hid, label) in &ctx.inbound_hooks {
                ui.selectable_value(hook_id, hid.clone(), label.as_str());
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Inbound webhook"));
}
