//! The lab's Game Mode, Room Lamp, Controller, and Light Bridge controls.

use super::super::scan::beacon::BeaconView;
use super::super::state::game::GamePhase;
use super::super::LumapApp;
use lumap_control::lab::Action;
use lumap_core::game::{eval_light_bridge, AmbientLampMode, LampEffect, LampMode};
use lumap_core::params::ParamValue;
use lumap_core::rules::{Notification, Rule};
use serde_json::{json, Value};
use std::path::Path;

/// Runs a `game` or `lamp` lab action and returns the updated `game` state block.
pub fn act(app: &mut LumapApp, action: &Action) -> Result<Option<Value>, String> {
    let e = &mut app.editor;
    match action {
        Action::Game {
            enabled,
            builtin,
            restart,
            sender,
            export,
            rumble,
            clip_to_surfaces,
            show_surface_guides,
            stage_sync_dir,
        } => {
            if let Some(sender) = sender {
                let name = sender.clone();
                e.game_settings(|g| g.spout_sender = name);
            }
            if let Some(clip) = *clip_to_surfaces {
                e.game_settings(|g| g.clip_to_surfaces = clip);
            }
            if let Some(guides) = *show_surface_guides {
                e.game_settings(|g| g.show_surface_guides = guides);
            }
            if let Some(sync_dir) = stage_sync_dir {
                let trimmed = sync_dir.trim();
                if trimmed.is_empty() {
                    e.set_stage_sync_dir(None);
                } else {
                    e.set_stage_sync_dir(Some(Path::new(trimmed).to_path_buf()));
                }
            }
            match builtin {
                Some(true) => e.start_builtin_game(),
                Some(false) => {
                    if e.builtin_game_active() {
                        e.stop_builtin_game();
                    }
                }
                None => {
                    if let Some(on) = enabled {
                        e.toggle_game_mode(*on);
                    }
                }
            }
            if *restart == Some(true) {
                if !e.builtin_game_active() {
                    return Err("Start the built-in Room Breaker game before restarting it.".into());
                }
                e.restart_builtin_game();
            }
            if let Some(dir) = export {
                e.export_stage_kit(Path::new(dir))
                    .map_err(|err| err.to_string())?;
            }
            if let Some(spec) = rumble {
                if !e.game_rumble_control(&ParamValue::Text(spec.clone())) {
                    return Err(format!("Unknown rumble spec {spec:?}."));
                }
            }
            Ok(Some(state(app)))
        }
        Action::Lamp {
            mode,
            effect,
            ambient,
            brightness,
            rgb,
            ambient_rgb,
            flash,
            reactive,
        } => {
            let parsed_mode = mode
                .as_deref()
                .map(|m| LampMode::parse(m).ok_or_else(|| format!("Unknown lamp mode {m:?}.")))
                .transpose()?;
            let parsed_effect = effect
                .as_deref()
                .map(|f| LampEffect::parse(f).ok_or_else(|| format!("Unknown lamp effect {f:?}.")))
                .transpose()?;
            let parsed_ambient = ambient
                .as_deref()
                .map(|a| {
                    AmbientLampMode::parse(a)
                        .ok_or_else(|| format!("Unknown ambient lamp mode {a:?}."))
                })
                .transpose()?;
            if let Some(b) = brightness.filter(|&b| b > 100) {
                return Err(format!("Lamp brightness must be 0 to 100, not {b}."));
            }
            e.game_settings(|g| {
                if let Some(m) = parsed_mode {
                    g.lightbar.lamp_mode = m;
                }
                if let Some(f) = parsed_effect {
                    g.lightbar.effect = f;
                }
                if let Some(a) = parsed_ambient {
                    g.lightbar.ambient_lamp = a;
                }
                if let Some(b) = *brightness {
                    g.lightbar.brightness = b;
                }
                if let Some(c) = *rgb {
                    g.lightbar.rgb = c;
                }
                if let Some(c) = *ambient_rgb {
                    g.lightbar.ambient_rgb = c;
                }
                if let Some([on, off]) = *flash {
                    g.lightbar.flash_on = on;
                    g.lightbar.flash_off = off;
                }
                if let Some(r) = *reactive {
                    g.lightbar.reactive = r;
                }
            });
            let (out_rgb, out_on, out_off) = e.eval_lamp(e.sources.time());
            e.set_lightbar(out_rgb, out_on, out_off);
            Ok(Some(state(app)))
        }
        Action::Notify {
            topic,
            title,
            body,
            color,
        } => {
            let mut n = Notification::new(
                topic.as_deref().unwrap_or("notice"),
                title.as_deref().unwrap_or(""),
                body.as_deref().unwrap_or(""),
            );
            n.color = *color;
            let t = e.sources.time();
            let matched = e.dispatch_notification(n, t);
            Ok(Some(json!({
                "matched": matched,
                "automations": automations_state(app),
            })))
        }
        Action::Rule {
            preset,
            rule,
            remove,
            enable,
            disable,
            test,
        } => {
            if let Some(p) = preset {
                let r = Rule::preset(p).ok_or_else(|| format!("Unknown rule preset {p:?}."))?;
                e.add_rule(r);
            }
            if let Some(r) = rule {
                e.add_rule(r.clone());
            }
            if let Some(id) = remove {
                if !e.remove_rule(id) {
                    return Err(format!("No automation rule {id}."));
                }
            }
            if let Some(id) = enable {
                if !e.set_rule_enabled(id, true) {
                    return Err(format!("No automation rule {id}."));
                }
            }
            if let Some(id) = disable {
                if !e.set_rule_enabled(id, false) {
                    return Err(format!("No automation rule {id}."));
                }
            }
            if let Some(id) = test {
                let t = e.sources.time();
                if !e.test_rule(id, t) {
                    return Err(format!("No automation rule {id}."));
                }
            }
            Ok(Some(automations_state(app)))
        }
        _ => Err("Not a game or lamp action.".into()),
    }
}

/// IFTTT automations & recent notifications snapshot for `GET /lab/state`.
#[must_use]
pub fn automations_state(app: &LumapApp) -> Value {
    let e = &app.editor;
    let rules: Vec<Value> = e
        .project
        .rules
        .iter()
        .map(|r| {
            json!({
                "id": r.id,
                "name": r.name,
                "enabled": r.enabled,
                "trigger": r.trigger.summary(),
                "actions": r.actions.iter().map(|a| a.summary()).collect::<Vec<_>>(),
                "cooldown": r.cooldown_seconds,
            })
        })
        .collect();
    let recent: Vec<Value> = e
        .rules
        .recent
        .iter()
        .map(|n| {
            json!({
                "topic": n.topic,
                "title": n.title,
                "body": n.body,
                "fired_rules": n.fired_rules,
            })
        })
        .collect();
    let enabled = e.project.rules.iter().filter(|r| r.enabled).count();
    json!({
        "enabled_count": enabled,
        "rules": rules,
        "recent": recent,
        "presets": Rule::presets().into_iter().map(|r| json!({ "id": r.id, "name": r.name })).collect::<Vec<_>>(),
    })
}

/// Game Mode, controller, Room Lamp, and Light Bridge snapshot for `GET /lab/state`.
#[must_use]
pub fn state(app: &LumapApp) -> Value {
    let e = &app.editor;
    let standing = e.game_standing();
    let phase = match standing.phase {
        GamePhase::Off => "off",
        GamePhase::Waiting => "waiting",
        GamePhase::Live => "live",
        GamePhase::Fallback => "fallback",
    };
    let hud = e.builtin_game_hud().map(|h| {
        json!({
            "score": h.score,
            "high_score": h.high_score,
            "wave": h.wave,
            "lives": h.lives,
            "combo": h.combo,
            "bricks_left": h.bricks_left,
            "door_unlocked": h.door_unlocked,
            "game_over": h.game_over,
            "waiting_launch": h.waiting_launch,
        })
    });
    let pad = &e.game.gamepad_state;
    let beacon = match &e.game.beacon_view {
        Some(BeaconView::Running(msg)) => json!({ "state": "running", "say": msg }),
        Some(BeaconView::Failed(err)) => json!({ "state": "failed", "error": err }),
        None if app.live.beacon.is_some() => json!({ "state": "running", "say": "Locating…" }),
        None => Value::Null,
    };
    let lb = &e.project.game.lightbar;
    let bridge = if lb.ambient_lamp == AmbientLampMode::LightBridge {
        let pad_pos = e
            .project
            .game
            .controller_location
            .as_ref()
            .and_then(|l| l.projector_pos)
            .map_or([0.5, 0.5], |[x, y]| [x as f32, y as f32]);
        let eval = eval_light_bridge(e.sources.time(), pad_pos, &[]);
        json!({
            "phase": eval.phase.name(),
            "label": eval.phase.label(),
            "lamp_rgb": eval.lamp_rgb,
            "orb_pos": eval.orb_pos,
            "orb_rgb": eval.orb_rgb,
        })
    } else {
        Value::Null
    };

    json!({
        "enabled": e.project.game.enabled,
        "phase": phase,
        "sender": standing.sender,
        "spout_available": standing.spout_available,
        "builtin": standing.builtin_active,
        "clip_to_surfaces": e.project.game.clip_to_surfaces,
        "show_surface_guides": e.project.game.show_surface_guides,
        "stage_sync_dir": e.project.game.stage_sync_dir,
        "diagnostics": e.game.diagnostics.map(|d| json!({
            "width": d.width,
            "height": d.height,
            "expected_width": d.expected_width,
            "expected_height": d.expected_height,
            "resolution_matches": d.resolution_matches,
            "non_black_border_pct": d.non_black_border_pct,
            "edge_bleed_warning": d.edge_bleed_warning,
            "fps": d.fps,
        })),
        "hud": hud,
        "last_export": standing.last_export.map(|p| p.display().to_string()),
        "controller": {
            "connected": pad.connected,
            "source": pad.source.label(),
            "hid_connected": pad.hid_connected,
            "hid_count": pad.hid_count,
            "battery": pad.battery,
            "location": e.project.game.controller_location,
            "locations": e.project.game.located_controllers(),
            "out_of_view_hids": e.game.beacon_summary.as_ref().map(|s| &s.out_of_view_hids),
        },
        "beacon": beacon,
        "lamp": {
            "mode": lb.lamp_mode.label(),
            "target": lb.target.label(),
            "effect": lb.effect.label(),
            "ambient": lb.ambient_lamp.label(),
            "brightness": lb.brightness,
            "rgb": lb.rgb,
            "ambient_rgb": lb.ambient_rgb,
            "flash": [lb.flash_on, lb.flash_off],
            "reactive": lb.reactive,
            "active_rgb": e.game.active_lightbar,
            "owner": e.game.lamp_owner,
            "bridge": bridge,
        },
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use lumap_core::project::demo_project;

    fn app() -> LumapApp {
        crate::editor::ui_tests::app(Editor::new(demo_project(), None))
    }

    #[test]
    fn game_action_starts_restarts_exports_rumbles_and_stops() {
        let mut a = app();
        let dir = tempfile::tempdir().unwrap();

        let started = act(
            &mut a,
            &Action::Game {
                enabled: None,
                builtin: Some(true),
                restart: None,
                sender: None,
                export: Some(dir.path().display().to_string()),
                rumble: Some("portal".into()),
                clip_to_surfaces: Some(true),
                show_surface_guides: Some(true),
                stage_sync_dir: Some(dir.path().display().to_string()),
            },
        )
        .unwrap()
        .unwrap();

        assert_eq!(started["enabled"], true);
        assert_eq!(started["builtin"], true);
        assert_eq!(started["phase"], "live");
        assert_eq!(started["clip_to_surfaces"], true);
        assert_eq!(started["show_surface_guides"], true);
        assert!(started["stage_sync_dir"].is_string());
        assert!(started["hud"]["waiting_launch"].as_bool().unwrap());
        assert!(dir.path().join("stage.json").is_file());
        assert!(dir.path().join("stage_mask.png").is_file());
        assert!(a.editor.game.pending_rumble.is_some());

        let restarted = act(
            &mut a,
            &Action::Game {
                enabled: None,
                builtin: None,
                restart: Some(true),
                sender: None,
                export: None,
                rumble: None,
                clip_to_surfaces: None,
                show_surface_guides: None,
                stage_sync_dir: None,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(restarted["hud"]["wave"], 1);

        let stopped = act(
            &mut a,
            &Action::Game {
                enabled: Some(false),
                builtin: Some(false),
                restart: None,
                sender: Some("unity-stage".into()),
                export: None,
                rumble: None,
                clip_to_surfaces: Some(false),
                show_surface_guides: Some(false),
                stage_sync_dir: Some(String::new()),
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(stopped["enabled"], false);
        assert_eq!(stopped["builtin"], false);
        assert_eq!(stopped["clip_to_surfaces"], false);
        assert_eq!(stopped["show_surface_guides"], false);
        assert!(stopped["stage_sync_dir"].is_null());
        assert_eq!(stopped["sender"], "unity-stage");
    }

    #[test]
    fn lamp_action_configures_light_bridge_and_updates_active_lamp() {
        let mut a = app();
        let res = act(
            &mut a,
            &Action::Lamp {
                mode: Some("ambient".into()),
                effect: Some("solid".into()),
                ambient: Some("light_bridge".into()),
                brightness: Some(90),
                rgb: Some([12, 34, 56]),
                ambient_rgb: None,
                flash: Some([0, 0]),
                reactive: Some(true),
            },
        )
        .unwrap()
        .unwrap();

        assert_eq!(res["lamp"]["mode"], "Ambient lamp");
        assert_eq!(res["lamp"]["ambient"], "Light Bridge (projector <-> pad)");
        assert_eq!(res["lamp"]["brightness"], 90);
        assert_eq!(res["lamp"]["owner"], "Ambient");
        assert!(res["lamp"]["bridge"]["phase"].is_string());
    }

    #[test]
    fn rule_and_notify_actions_fire_controller_rumble_and_log_activity() {
        let mut a = app();
        let added = act(
            &mut a,
            &Action::Rule {
                preset: Some("notification_rumble".into()),
                rule: None,
                remove: None,
                enable: None,
                disable: None,
                test: None,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(added["enabled_count"], 1);

        let sent = act(
            &mut a,
            &Action::Notify {
                topic: Some("alert".into()),
                title: Some("Laundry Done".into()),
                body: Some("Dryer finished".into()),
                color: Some([250, 204, 21]),
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(sent["matched"], 1);
        assert!(a.editor.game.pending_rumble.is_some());
        assert_eq!(sent["automations"]["recent"][0]["title"], "Laundry Done");
    }
}
