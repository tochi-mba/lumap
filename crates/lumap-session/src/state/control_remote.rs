//! Phone remote state builder split from `state/control.rs`.

use super::Editor;
use lumap_control::web::{RemoteCue, RemoteGame, RemoteState};
use lumap_core::cues::capture;
use lumap_core::params::ParamValue;

impl Editor {
    fn remote_game_state(&self) -> Option<RemoteGame> {
        self.build_remote_game_state()
    }

    fn remote_params(&self, now: f64) -> std::collections::BTreeMap<String, ParamValue> {
        let mut params = capture(&self.project);
        // What each Message board says, so the page can show and change it; and the
        // badges and check-ins the widget routes find their widget by.
        for s in &self.project.sources {
            if let lumap_core::project::SourceKind::Widget(w) = &s.kind {
                params.extend(super::super::widget_publish::widget_params(&s.id, w));
            }
        }
        // Not in a cue's snapshot, but the page draws them: without the blackout
        // the phone could turn it on and never see it to turn it off.
        params.insert(
            "/show/master".into(),
            ParamValue::Number(self.project.master),
        );
        params.insert(
            "/show/blackout".into(),
            ParamValue::Bool(self.project.blackout),
        );
        params.insert(
            "/camera/hands".into(),
            ParamValue::Bool(!self.project.camera.hands_off),
        );
        if let Some(rgb) = self.project.game.lightbar.param(&["rgb"]) {
            params.insert("/lightbar/rgb".into(), rgb);
        }
        params.insert(
            "/ambient/enabled".into(),
            ParamValue::Bool(self.project.ambient.enabled),
        );
        params.insert(
            "/ambient/level".into(),
            ParamValue::Number(self.project.ambient.level),
        );
        params.insert(
            "/lightbar/mode".into(),
            ParamValue::Text(self.project.game.lightbar.lamp_mode.slug().to_string()),
        );
        params.insert(
            "/lightbar/effect".into(),
            ParamValue::Text(self.project.game.lightbar.effect.slug().to_string()),
        );
        // When the show is stopped (neither running nor paused), publish the stopped clock and
        // any remaining *Take it back* countdown for Full and Show phone remotes.
        if !self.show_running() && !self.show_paused() {
            if let Some(stopped) = self.stopped_transport() {
                params.insert(
                    lumap_control::web::wire::STOPPED_AT_PARAM.into(),
                    ParamValue::Number(stopped.elapsed),
                );
            }
            if let Some(left) = self.take_stop_back_remaining(now) {
                params.insert(
                    lumap_control::web::wire::TAKE_BACK_REMAINING_PARAM.into(),
                    ParamValue::Number(left),
                );
            }
        }
        // A made show's layers are driven by its own cues: no faders for them.
        params.retain(|address, _| !lumap_core::autoshow::is_made_address(address));
        params
    }

    fn remote_beam_dimming(&self) -> Option<String> {
        let enabled_ids: Vec<String> = self
            .project
            .camera
            .all_slots()
            .into_iter()
            .filter(|v| {
                matches!(
                    v.role,
                    lumap_core::project::CameraRole::Main
                        | lumap_core::project::CameraRole::SecondView
                        | lumap_core::project::CameraRole::AudienceView
                ) && v.beam_dimming
            })
            .map(|v| v.id)
            .collect();
        if enabled_ids.is_empty() {
            return None;
        }
        // D1: before the first judgement or when a watching camera stopped, turned, or waits,
        // report lost.
        let lost = enabled_ids.iter().any(|id| {
            let Some(notes) = self.beam_notes.get(id) else {
                return true;
            };
            notes.is_empty()
                || notes.iter().any(|n| {
                    n.contains("The camera stopped")
                        || n.contains("camera was turned")
                        || n.contains("until the camera's picture arrives")
                })
        });
        Some(if lost {
            "Dimming on people: camera lost".into()
        } else {
            "Dimming on people: on".into()
        })
    }

    fn remote_aim_guide(&self) -> Option<lumap_control::web::RemoteAimGuide> {
        let primary = &self.sightings.aim_status()?.primary;
        let squares = primary
            .squares
            .map(|all| {
                all.iter()
                    .map(|sq| match sq {
                        lumap_vision::sighting::Square::Seen => "seen",
                        lumap_vision::sighting::Square::OutOfView => "out_of_view",
                        lumap_vision::sighting::Square::Dark => "dark",
                    })
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let arrow = match primary.arrow {
            lumap_vision::sighting::AimArrow::None => "none",
            lumap_vision::sighting::AimArrow::Left => "left",
            lumap_vision::sighting::AimArrow::Right => "right",
            lumap_vision::sighting::AimArrow::Up => "up",
            lumap_vision::sighting::AimArrow::Down => "down",
            lumap_vision::sighting::AimArrow::Back => "back",
        }
        .to_string();
        Some(lumap_control::web::RemoteAimGuide {
            squares,
            arrow,
            words: primary.words.clone(),
            border_signal: primary.border_signal,
        })
    }

    pub(in crate::state) fn build_remote_state(&mut self, now: f64) -> RemoteState {
        let (companion, companion_zones, companion_events) = if self.project.companion.enabled {
            (
                Some(self.companion_api_json()),
                Some(self.cached_companion_zones_json()),
                Some(self.cached_companion_events_json()),
            )
        } else {
            (None, None, None)
        };
        let companion_ambient = self
            .project
            .companion
            .enabled
            .then(|| self.ambient_listing_json(true));
        let output_names = std::collections::BTreeMap::new();
        let surface_names = self
            .project
            .surfaces
            .iter()
            .filter_map(|s| {
                s.nicknames
                    .first()
                    .map(|n| n.trim())
                    .filter(|n| !n.is_empty())
                    .map(|n| (s.id.clone(), n.to_string()))
            })
            .collect();
        let has_lamp = self.project.game.has_lamps()
            || !self.room_lamps().is_empty()
            || self.game.pads.lamps().next().is_some()
            || self.game.pads.spare_light.is_some();
        let mut state = RemoteState {
            name: self.project.name.clone(),
            output_names,
            surface_names,
            has_lamp,
            params: self.remote_params(now),
            cues: self
                .project
                .cues
                .iter()
                .map(|c| RemoteCue {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    fade: c.fade_seconds,
                })
                .collect(),
            current: self.cues.current,
            recording: self.recording,
            wall: self.stage.says.whole(),
            last_night: self
                .stage
                .last_night
                .as_ref()
                .map_or_else(String::new, crate::resume_note::LastNightNote::line),
            transport: self.remote_transport(now),
            ambient: self.remote_ambient(),
            room_edges: self.remote_room_edges(),
            moments: self.remote_moments(),
            companion,
            companion_zones,
            companion_events,
            companion_ambient,
            game: self.remote_game_state(),
            assistant: self.remote_assistant.clone(),
            today: lumap_sources::widget::habit::today(&lumap_sources::widget::WidgetTime::now(
                0.0, 0.0,
            )),
            memory_pins: Some(self.memory_pins_json()),
            room_surfaces: self.remote_room_surfaces(),
            wall_items: self.remote_wall_items(),
            phone_pointers: self.remote_phone_pointers(),
            cast_rules: self.cast_rules(),
            beam_dimming: self.remote_beam_dimming(),
            tool_on_wall: crate::state::wall_says::tool_on_wall(self).map(|t| t.line),
            aim: self.remote_aim_guide(),
            // The server says where its https door is.
            secure_port: None,
            ..RemoteState::default()
        };
        self.populate_batch6_remote_state(&mut state, now);
        self.populate_batch7_remote_state(&mut state);
        state
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod aim_remote_tests {
    use super::Editor;
    use lumap_core::project::demo_project;
    use std::time::Instant;

    #[test]
    fn build_remote_state_publishes_aim_overlay_only_while_aiming() {
        let mut editor = Editor::new(demo_project(), None);
        assert!(editor.build_remote_state(0.0).aim.is_none());

        let proj = editor.project.outputs[0].id.clone();
        editor.start_wall_aim(
            vec!["test-cam".into()],
            std::slice::from_ref(&proj),
            Vec::new(),
            Instant::now(),
        );
        let aiming = editor.build_remote_state(0.0).aim.unwrap();
        assert_eq!(aiming.arrow, "none");
        assert!(!aiming.border_signal);
        assert!(aiming.squares.is_empty());

        editor.stop_wall_aim();
        assert!(editor.build_remote_state(0.0).aim.is_none());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::camview::CameraView;
    use lumap_core::project::{CameraKind, CameraRole, CameraSlot, NightVisionMode};

    fn slot(id: &str, role: CameraRole, beam_dimming: bool) -> CameraSlot {
        CameraSlot {
            id: id.into(),
            name: id.into(),
            kind: CameraKind::Device { device: id.into() },
            role,
            view: CameraView::default(),
            beam_dimming,
            looks_at: None,
            night_vision: NightVisionMode::default(),
        }
    }

    #[test]
    fn remote_beam_dimming_tracks_main_second_and_audience_cameras() {
        let mut editor = Editor::new(lumap_core::project::demo_project(), None);
        assert_eq!(editor.remote_beam_dimming(), None);

        // Synthesized main camera via camera.device + camera.beam_dimming.
        editor.project.camera.device = "Built-in".into();
        editor.project.camera.beam_dimming = true;
        assert_eq!(
            editor.remote_beam_dimming().as_deref(),
            Some("Dimming on people: camera lost")
        );
        editor.beam_notes.insert(
            "main".into(),
            vec!["wall is clear: 80 % of its picture is watched.".into()],
        );
        assert_eq!(
            editor.remote_beam_dimming().as_deref(),
            Some("Dimming on people: on")
        );

        // Adding an AudienceView beam-dimming camera with no notes yet reports lost.
        editor
            .project
            .camera
            .views
            .push(slot("audience", CameraRole::AudienceView, true));
        assert_eq!(
            editor.remote_beam_dimming().as_deref(),
            Some("Dimming on people: camera lost")
        );
        editor.beam_notes.insert(
            "audience".into(),
            vec!["wall is dimmed: 70 % of its picture is watched.".into()],
        );
        assert_eq!(
            editor.remote_beam_dimming().as_deref(),
            Some("Dimming on people: on")
        );

        // A stopped camera on SecondView flips the host status to lost.
        editor
            .project
            .camera
            .views
            .push(slot("side", CameraRole::SecondView, true));
        editor.beam_notes.insert(
            "side".into(),
            vec!["wall: The camera stopped, so lumap cannot see people.".into()],
        );
        assert_eq!(
            editor.remote_beam_dimming().as_deref(),
            Some("Dimming on people: camera lost")
        );
    }
}
