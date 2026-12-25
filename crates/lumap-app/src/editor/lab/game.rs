//! The lab's Game Mode, Room Lamp, Controller, and Light Bridge controls.

use super::super::scan::beacon::BeaconView;
use super::super::state::game::GamePhase;
use super::super::{Editor, LumapApp};
use super::act::ask;
use lumap_control::lab::{Action, BuiltinGame};
use lumap_core::command::Command;
use lumap_core::game::{eval_light_bridge, AmbientLampMode, LampEffect, LampMode};
use lumap_core::params::ParamValue;
use lumap_core::rules::{Notification, Rule};
use serde_json::{json, Value};
use std::path::Path;

/// Runs a `game` or `lamp` lab action and returns the updated `game` state block.
#[allow(clippy::too_many_lines)]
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
        } => {
            if let Some(sender) = sender {
                let name = sender.clone();
                e.game_settings(|g| g.spout_sender = name);
            }
            match (builtin, enabled) {
                // Nothing runs: there is nothing to stop.
                (Some(BuiltinGame::On(false)), _) if !e.builtin_game_active() => {}
                (Some(game), _) => {
                    ask(e, game.command())?;
                }
                (None, Some(enabled)) => {
                    ask(e, Command::ToggleGameMode { enabled: *enabled })?;
                }
                (None, None) => {}
            }
            if *restart == Some(true) {
                if !e.builtin_game_active() {
                    return Err("Start a built-in game before restarting it.".into());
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
                // Fitted to this show: its surface, cue and zone names, like the card's button.
                e.add_starter_rule(p)
                    .ok_or_else(|| format!("Unknown rule preset {p:?}."))?;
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
                if !e.project.rules.iter().any(|r| r.id == *id) {
                    return Err(format!("No automation rule {id}."));
                }
                e.try_rule(id, t, std::time::Instant::now())?;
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
                "actions": r.actions.iter().map(lumap_core::rules::RuleAction::summary).collect::<Vec<_>>(),
                "cooldown": r.cooldown_seconds,
                "trace": lumap_core::rules::trace::line(e.rules.engine.trace(&r.id), e.sources.time()),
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

/// Every controller here, for `GET /lab/state`.
fn controllers_json(e: &Editor) -> Value {
    let now = std::time::Instant::now();
    let pads = e.game.pads.pads.iter().map(|p| {
        let live = e.game.pads.live.get(&p.id);
        json!({
            "id": p.id,
            "name": p.label,
            "role": p.role.slug(),
            "chosen": !p.auto,
            "source": p.state.source.label(),
            "battery": p.state.battery,
            "colour": e.place_in_game(&p.id).or(p.role.player()).map(lumap_core::arcade::player_rgb),
            "pressed": live.is_some_and(|l| l.is_pressed(now)),
            "light": live.and_then(|l| l.light).map(|(rgb, _, _)| rgb),
            "has_light": e.light_link(&p.id).is_some(),
            "has_rumble": p.rumble_slot.is_some(),
            "in_doubt": e.pad_in_doubt(&p.id),
        })
    });
    Value::Array(pads.collect())
}

/// Every lamp, here or away, with where it stands.
pub(super) fn lamps_json(e: &Editor) -> Value {
    let lamps = e.room_lamps().into_iter().map(|l| {
        json!({
            "moved": e.lamp_moved(&l.id),
            "trouble": e.game.pads.live.get(&l.id).and_then(|p| p.trouble.clone()),
            "number": l.number,
            "id": l.id,
            "name": l.name,
            "here": l.here,
            "rgb": l.rgb,
            "location": l.place,
            "stands": l.stands.words(),
        })
    });
    Value::Array(lamps.collect())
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
            "game": h.game.name(),
            "line": h.line(),
            "notice": e.builtin_game_notice(),
            "seconds_left": h.seconds_left,
            "rival_score": h.rival_score,
            "scores": h.scores,
            "against_computer": h.against_computer,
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
            .first_place()
            .and_then(|l| l.projector_pos)
            .map_or([0.5, 0.5], |[x, y]| [x as f32, y as f32]);
        let eval = eval_light_bridge(e.sources.time(), pad_pos, &[]);
        let readiness = e.light_bridge_readiness();
        json!({
            "ready": readiness.is_ready(),
            "readiness": readiness.banner(),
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
        "enabled": e.project.game.enabled || e.builtin_game_active(),
        "phase": phase,
        "sender": standing.sender,
        "spout_available": standing.spout_available,
        "builtin": standing.builtin_active,
        "name": e.builtin_game_kind().map(lumap_core::arcade::GameKind::title),
        "waiting_for": e.waiting_for_players().map(|away| away.name.clone()),
        "hud": hud,
        "last_export": standing.last_export.map(|p| p.display().to_string()),
        "controller": {
            "connected": pad.connected,
            "source": pad.source.label(),
            "hid_connected": pad.hid_connected,
            "battery": pad.battery,
            "location": e.project.game.first_place(),
        },
        "controllers": controllers_json(e),
        "lamps": lamps_json(e),
        "beacon": beacon,
        "lamp": {
            "mode": lb.lamp_mode.label(),
            "tile": lumap_core::haptics::LampChoice::from_config(lb).tile.label(),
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
                builtin: Some(BuiltinGame::On(true)),
                restart: None,
                sender: None,
                export: Some(dir.path().display().to_string()),
                rumble: Some("portal".into()),
            },
        )
        .unwrap()
        .unwrap();

        assert_eq!(started["enabled"], true);
        assert_eq!(started["builtin"], true);
        assert_eq!(started["phase"], "live");
        assert!(started["hud"]["waiting_launch"].as_bool().unwrap());
        assert!(dir.path().join("stage.json").is_file());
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
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(restarted["hud"]["wave"], 1);

        let stopped = act(
            &mut a,
            &Action::Game {
                enabled: Some(false),
                builtin: Some(BuiltinGame::On(false)),
                restart: None,
                sender: Some("unity-stage".into()),
                export: None,
                rumble: None,
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(stopped["enabled"], false);
        assert_eq!(stopped["builtin"], false);
        assert_eq!(stopped["sender"], "unity-stage");
    }

    #[test]
    fn game_action_starts_any_built_in_game_by_its_name() {
        let mut a = app();
        let game = |builtin: &str| Action::Game {
            enabled: None,
            builtin: Some(BuiltinGame::Named(builtin.into())),
            restart: None,
            sender: None,
            export: None,
            rumble: None,
        };
        let started = act(&mut a, &game("light_chase")).unwrap().unwrap();
        assert_eq!(started["builtin"], true);
        assert_eq!(started["name"], "Light Chase");
        // Another one takes its place, and a name that is no game changes nothing.
        let next = act(&mut a, &game("Cool Wall")).unwrap().unwrap();
        assert_eq!(next["name"], "Cool Wall");
        assert!(act(&mut a, &game("pong")).unwrap_err().contains("pong"));
        assert_eq!(state(&a)["name"], "Cool Wall");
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
        assert_eq!(res["lamp"]["tile"], "Light Bridge");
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
