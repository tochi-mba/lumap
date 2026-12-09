//! The lab's part of the ambient scene, and the two actions that put content into a show
//! without reopening it. All of these work on a show that is live.

use super::super::state::ambient::{Content, Put};
use super::super::Editor;
use lumap_control::lab::Action;
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{day_part, Hours, Source};
use serde_json::{json, Value};

/// Sets a parameter. While editing it is an edit, with undo; while live it arrives as a
/// controller's value would, because edits are locked then and a fader is not.
pub fn param(e: &mut Editor, address: &str, value: ParamValue) -> Result<(), String> {
    if e.show_mode {
        let address: ParamAddress = address
            .parse()
            .map_err(|_| format!("{address} is no address."))?;
        let now = e.sources.time();
        if !e.handle_control(
            &ParamPatch {
                address: address.clone(),
                value,
            },
            now,
        ) {
            return Err(format!("{address} cannot be set."));
        }
        return Ok(());
    }
    if !e.set_param(address, value) {
        return Err(format!("{address} cannot be set."));
    }
    e.commit();
    Ok(())
}

/// Runs one of the ambient and content actions.
pub fn act(e: &mut Editor, action: &Action) -> Result<Option<Value>, String> {
    match action {
        Action::Ambient {
            enabled,
            on,
            hold,
            after,
            fade,
            level,
            hour,
            sound,
            sound_level,
        } => {
            if let Some(hour) = hour {
                // A held hour shows that part of the day now; `null` follows the clock again.
                e.ambient_hour = hour.map(|h| h.rem_euclid(24.0));
            }
            let settings = [after, fade, level, sound_level];
            if enabled.is_some() || sound.is_some() || settings.iter().any(|v| v.is_some()) {
                e.ambient_settings(|a| {
                    a.enabled = enabled.unwrap_or(a.enabled);
                    a.after_seconds = after.unwrap_or(a.after_seconds);
                    a.fade_seconds = fade.unwrap_or(a.fade_seconds);
                    a.level = level.unwrap_or(a.level);
                    a.sound = sound.unwrap_or(a.sound);
                    a.sound_level = sound_level.map_or(a.sound_level, |v| v.clamp(0.0, 1.0));
                });
            }
            let now = e.sources.time();
            if let Some(hold) = hold {
                e.ambient.hold(*hold, now);
            }
            if let Some(on) = on {
                if *on && !e.project.ambient_drawable_at(e.ambient_time) {
                    return Err(
                        "The ambient scene has nothing to show: put a piece on a surface first."
                            .into(),
                    );
                }
                e.ambient_show(*on);
            }
            Ok(Some(state(e)))
        }
        Action::AmbientPut {
            id,
            surface,
            source,
            look,
            content,
            opacity,
            blend,
            when,
            from,
            until,
            sound,
        } => {
            let hours = match (when.as_deref(), from, until) {
                (None, None, None) => None,
                (Some("always"), None, None) => Some(None),
                (Some(name), None, None) => Some(Some(
                    day_part(name)
                        .ok_or_else(|| format!("No part of the day is called {name}."))?
                        .hours,
                )),
                (None, Some(from), Some(until)) => Some(Some(Hours {
                    from: *from,
                    until: *until,
                })),
                _ => return Err("Give when, or from and until together.".into()),
            };
            let content = match (source, look, content) {
                (Some(s), None, None) => Content::Source(s.clone()),
                (None, Some(l), None) => Content::Look(l.clone()),
                (None, None, Some(k)) => Content::Kind(k.clone()),
                _ => return Err("Give exactly one of source, look and content.".into()),
            };
            let piece = e.ambient_put(Put {
                id: id.clone().unwrap_or_default(),
                surface: surface.clone(),
                content,
                opacity: *opacity,
                blend: *blend,
                hours,
                sound: sound.clone().map(|s| s.map(|b| *b)),
            })?;
            Ok(Some(json!({ "piece": piece })))
        }
        Action::AmbientRemove { id } => {
            if !e.ambient_remove(id) {
                return Err(format!("The ambient scene has no piece {id}."));
            }
            Ok(None)
        }
        Action::AmbientClear => Ok(Some(json!({ "pieces": e.ambient_clear() }))),
        Action::Notice {
            app,
            title,
            body,
            image,
        } => {
            let (app, body) = (
                app.as_deref().unwrap_or("lumap"),
                body.as_deref().unwrap_or(""),
            );
            match image.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
                Some(path) => {
                    let path = std::path::PathBuf::from(path);
                    if !path.is_file() {
                        return Err(format!("No picture file at {}.", path.display()));
                    }
                    lumap_sources::live_input::notices::push_with_image(app, title, body, path);
                    Ok(Some(json!({ "image": "reading" })))
                }
                None => {
                    lumap_sources::live_input::notices::push(app, title, body);
                    Ok(None)
                }
            }
        }
        Action::AmbientKeepWall => match e.ambient_keep_wall() {
            0 => Err("Nothing is lit on the wall to keep.".into()),
            n => Ok(Some(json!({ "pieces": n }))),
        },
        Action::AddSource { id, content } => {
            if e.show_mode {
                return Err(
                    "Leave show mode to add content to the show (ambient_put works while live)."
                        .into(),
                );
            }
            let id = match id {
                Some(id) if !lumap_core::project::is_valid_id(id) => {
                    return Err(format!(
                        "An id is letters, digits, - and _ only, not {id:?}."
                    ));
                }
                Some(id) if e.project.source(id).is_some() => {
                    return Err(format!("There is content called {id} already."));
                }
                Some(id) => id.clone(),
                None => e.fresh_id(content.label()),
            };
            let source = Source {
                id: id.clone(),
                kind: content.clone(),
            };
            e.edit(|p| p.sources.push(source));
            e.open_new_sources();
            Ok(Some(json!({ "source": id })))
        }
        Action::SetContent { surface, source } => {
            if e.project.surface(surface).is_none() {
                return Err(format!("No surface {surface}."));
            }
            if e.project.source(source).is_none() {
                return Err(format!("No content {source}."));
            }
            if !e.edit(|p| {
                if let Some(s) = p.surface_mut(surface) {
                    s.source.clone_from(source);
                }
            }) {
                return Err("Leave show mode to change what a surface shows.".into());
            }
            Ok(None)
        }
        _ => Err("Not an ambient action.".into()),
    }
}

/// The ambient scene for `GET /lab/state`: its settings, where it stands, and every piece in
/// full, so a script can change one piece and see that the others did not move.
pub fn state(e: &Editor) -> Value {
    let a = &e.project.ambient;
    let s = e.ambient_standing();
    let drawable: Vec<&str> = e
        .project
        .ambient_pieces_at(e.ambient_time)
        .into_iter()
        .map(|(p, _)| p.id.as_str())
        .collect();
    let pieces: Vec<Value> = a
        .pieces
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "surface": p.surface,
                "content": p.source,
                "kind": e.project.source(&p.source).map(|s| s.kind.label()),
                "opacity": p.opacity,
                "blend": p.blend_mode,
                "visible": p.visible,
                "when": p.hours.map_or(Some("always"), |h| h.part().map(|p| p.name)),
                "from": p.hours.map(|h| h.from),
                "until": p.hours.map(|h| h.until),
                "drawn": drawable.contains(&p.id.as_str()),
                "sound": p.sound.as_ref().map(super::super::ambient_sound::describe),
            })
        })
        .collect();
    json!({
        "enabled": a.enabled,
        "after": a.after_seconds,
        "fade": a.fade_seconds,
        "level": a.level,
        "hour": e.ambient_time,
        "held_hour": e.ambient_hour,
        "state": s.phase.name(),
        "mix": s.mix,
        "next_in": s.next_in,
        "held": s.held,
        "sound": a.sound,
        "sound_level": a.sound_level,
        "sounding": e.ambient_sound.sounding(),
        "sounds_making_ready": e.ambient_sound.making(),
        "pieces": pieces,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    fn one(e: &mut Editor, action: Value) -> Result<Option<Value>, String> {
        act(e, &serde_json::from_value(action).unwrap())
    }

    #[test]
    fn a_script_builds_the_scene_piece_by_piece_on_a_live_show() {
        let mut e = Editor::new(demo_project(), None);
        e.enter_show_mode();
        let made = one(
            &mut e,
            json!({"do": "ambient_put", "surface": "logo", "content": {"kind": "clock"}}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(made["piece"], "logo");
        one(
            &mut e,
            json!({"do": "ambient_put", "id": "bars", "surface": "wall-left", "source": "bars", "opacity": 0.5}),
        )
        .unwrap();
        let s = state(&e);
        assert_eq!(s["pieces"].as_array().unwrap().len(), 2);
        assert_eq!(s["pieces"][0]["kind"], "clock");
        assert_eq!(s["pieces"][1]["opacity"], 0.5);
        assert_eq!(s["pieces"][1]["drawn"], true);
        let s = one(
            &mut e,
            json!({"do": "ambient", "enabled": true, "level": 0.6, "on": true}),
        )
        .unwrap()
        .unwrap();
        assert_eq!(s["enabled"], true);
        assert_eq!(s["level"], 0.6);
        assert!(e.ambient.asked_for());
        one(&mut e, json!({"do": "ambient", "on": false, "hold": true})).unwrap();
        assert!(!e.ambient.asked_for());
        one(&mut e, json!({"do": "ambient_remove", "id": "bars"})).unwrap();
        assert!(one(&mut e, json!({"do": "ambient_remove", "id": "bars"})).is_err());
        assert!(one(
            &mut e,
            json!({"do": "ambient_put", "surface": "ghost", "look": "Aurora"})
        )
        .is_err());
        assert_eq!(
            one(&mut e, json!({"do": "ambient_keep_wall"}))
                .unwrap()
                .unwrap()["pieces"],
            3
        );
        assert_eq!(
            one(&mut e, json!({"do": "ambient_clear"}))
                .unwrap()
                .unwrap()["pieces"],
            3
        );
        assert!(
            one(&mut e, json!({"do": "ambient", "on": true})).is_err(),
            "nothing to show"
        );
        assert!(one(&mut e, json!({"do": "ambient_keep_wall"})).is_ok());
        // parameters arrive live, as a controller's would
        param(&mut e, "/ambient/level", ParamValue::Number(0.3)).unwrap();
        assert_eq!(e.project.ambient.level, 0.3);
        param(&mut e, "/show/master", ParamValue::Number(0.5)).unwrap();
        assert_eq!(e.project.master, 0.5);
        assert!(param(&mut e, "/no/such", ParamValue::Number(1.0)).is_err());
        assert!(
            one(&mut e, json!({"do": "go"})).is_err(),
            "not an ambient action"
        );
    }

    #[test]
    fn content_is_added_and_chosen_without_reopening_the_show() {
        let mut e = Editor::new(demo_project(), None);
        let epoch = e.sources_epoch;
        let made = one(
            &mut e,
            json!({"do": "add_source", "content": {"kind": "clock", "face": "digital"}}),
        )
        .unwrap()
        .unwrap();
        let id = made["source"].as_str().unwrap().to_string();
        assert!(e.sources.contains(&id));
        assert_eq!(e.sources_epoch, epoch + 1);
        one(
            &mut e,
            json!({"do": "set_content", "surface": "logo", "source": id}),
        )
        .unwrap();
        assert_eq!(e.project.surface("logo").unwrap().source, id);
        assert!(one(
            &mut e,
            json!({"do": "add_source", "id": id, "content": {"kind": "clock"}})
        )
        .is_err());
        assert!(one(
            &mut e,
            json!({"do": "add_source", "id": "a b", "content": {"kind": "clock"}})
        )
        .is_err());
        assert!(one(
            &mut e,
            json!({"do": "set_content", "surface": "ghost", "source": id})
        )
        .is_err());
        assert!(one(
            &mut e,
            json!({"do": "set_content", "surface": "logo", "source": "ghost"})
        )
        .is_err());
        param(&mut e, "/show/master", ParamValue::Number(0.25)).unwrap();
        assert!(e.undo(), "while editing a parameter is an edit");
        e.enter_show_mode();
        assert!(one(
            &mut e,
            json!({"do": "add_source", "content": {"kind": "clock"}})
        )
        .is_err());
        assert!(one(
            &mut e,
            json!({"do": "set_content", "surface": "logo", "source": "bars"})
        )
        .is_err());
    }

    #[test]
    fn a_device_status_panel_goes_on_the_wall_in_the_style_asked_for() {
        use lumap_core::project::{DeviceStatus, SourceKind, StatusStyle};
        let mut e = Editor::new(demo_project(), None);
        e.enter_show_mode();
        one(
            &mut e,
            json!({"do": "ambient_put", "id": "status", "surface": "wall-left",
                   "content": {"kind": "device_status", "style": "neon", "show_phone": false}}),
        )
        .unwrap();
        let piece = e.project.ambient.piece("status").unwrap().clone();
        let SourceKind::DeviceStatus(d) = &e.project.source(&piece.source).unwrap().kind else {
            panic!("a device status panel")
        };
        assert_eq!(d.style, StatusStyle::Neon);
        assert!(!d.show_phone && d.show_laptop && !d.show_ssid);
        // Its shape is the surface's, measured as it went on.
        assert!(d.wide > 0.0, "{}", d.wide);
        assert!(e.sources.contains(&piece.source));
        assert_eq!(state(&e)["pieces"][0]["kind"], "device-status");
        // Its style is a live address.
        let at = format!("/source/{}/style", piece.source);
        param(&mut e, &at, ParamValue::Text("retro".into())).unwrap();
        let SourceKind::DeviceStatus(d) = &e.project.source(&piece.source).unwrap().kind else {
            panic!("still a panel")
        };
        assert_eq!(
            d,
            &DeviceStatus {
                style: StatusStyle::Retro,
                show_phone: false,
                wide: d.wide,
                ..DeviceStatus::default()
            }
        );
    }

    #[test]
    fn a_now_playing_panel_goes_on_the_wall_and_accepts_live_style_patches() {
        use lumap_core::project::{NowPlaying, NowPlayingStyle, SourceKind};
        let mut e = Editor::new(demo_project(), None);
        e.enter_show_mode();
        one(
            &mut e,
            json!({"do": "ambient_put", "id": "music", "surface": "wall-left",
                   "content": {"kind": "now_playing", "style": "atelier", "show_art": false}}),
        )
        .unwrap();
        let piece = e.project.ambient.piece("music").unwrap().clone();
        let SourceKind::NowPlaying(np) = &e.project.source(&piece.source).unwrap().kind else {
            panic!("expected NowPlaying panel")
        };
        assert_eq!(np.style, NowPlayingStyle::Atelier);
        assert!(!np.show_art && np.show_visualizer && np.show_volume);
        assert!(np.wide > 0.0, "{}", np.wide);
        assert!(e.sources.contains(&piece.source));
        assert_eq!(state(&e)["pieces"][0]["kind"], "now-playing");
        let at = format!("/source/{}/style", piece.source);
        param(&mut e, &at, ParamValue::Text("neon".into())).unwrap();
        let SourceKind::NowPlaying(np) = &e.project.source(&piece.source).unwrap().kind else {
            panic!("still NowPlaying")
        };
        assert_eq!(
            np,
            &NowPlaying {
                style: NowPlayingStyle::Neon,
                show_art: false,
                wide: np.wide,
                ..NowPlaying::default()
            }
        );
    }
}
