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
        let enabled = self
            .project
            .camera
            .views
            .iter()
            .any(|v| v.role == lumap_core::project::CameraRole::SecondView && v.beam_dimming);
        if !enabled {
            return None;
        }
        // D1: before the first judgement or when the camera stopped/turned/waits, report lost.
        let lost = self.beam_notes.is_empty()
            || self.beam_notes.values().flatten().any(|n| {
                n.contains("The camera stopped")
                    || n.contains("camera was turned")
                    || n.contains("until the camera's picture arrives")
            });
        Some(if lost {
            "Dimming on people: camera lost".into()
        } else {
            "Dimming on people: on".into()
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
            tool_on_wall: super::wall_says::tool_on_wall(self).map(|t| t.line),
            // The server says where its https door is.
            secure_port: None,
            ..RemoteState::default()
        };
        self.populate_batch6_remote_state(&mut state, now);
        self.populate_batch7_remote_state(&mut state);
        state
    }
}
