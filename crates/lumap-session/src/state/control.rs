//! Controllers: OSC, cues, MIDI and the phone remote, routed through [`Editor`].

use super::Editor;
use lumap_control::feedback::OscFeedback;
use lumap_control::midi::MidiListener;
use lumap_control::web::{
    RemoteAmbient, RemoteCommand, RemoteCue, RemoteGame, RemoteServer, RemoteState, RemoteTransport,
};
use lumap_core::cues::capture;
use lumap_core::midimap::{MidiEvent, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};

/// A value as the console says it: `0.50`, `true`, or the text itself.
fn plain(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(on) => on.to_string(),
        ParamValue::Number(n) => format!("{n:.2}"),
        ParamValue::Text(text) => text.clone(),
    }
}

impl Editor {
    /// Applies a patch from a controller (OSC, MIDI, the phone remote). Cue addresses
    /// (`/cue/go`, `/cue/<id>/go`, `/cue/stop`, `/cue/back`, `/cue/pause`, `/cue/resume` and
    /// `/cue/seek <seconds>`) are handled here; everything else goes to the
    /// project directly, without undo, and is echoed to OSC feedback.
    pub fn handle_control(&mut self, patch: &ParamPatch, now: f64) -> bool {
        let segs: Vec<&str> = patch
            .address
            .segments()
            .iter()
            .map(String::as_str)
            .collect();
        // A controller on the Master fader stops a timed Master fade where it is.
        if segs.as_slice() == ["show", "master"] {
            self.cancel_master_fade();
        }
        // Asked before the patch lands: it reaches a whole-room effect on every projector.
        let kin = self.kin_patches(patch);
        let ok = self.dispatch_control(&segs, patch, now, &kin);
        if ok {
            // Leaves no step in Undo, so a try running now must not put the show back over it.
            self.note_live_touch();
            if super::ambient_presence::takes_over(&patch.address.to_string()) {
                self.take_over("changed from a controller");
            }
            self.ambient_on_since = None;
            self.last_patch = Some(format!("{} = {}", patch.address, plain(&patch.value)));
            self.invalidate_frame_scenes();
        }
        ok
    }

    fn dispatch_control(
        &mut self,
        segs: &[&str],
        patch: &ParamPatch,
        now: f64,
        kin: &[ParamPatch],
    ) -> bool {
        // A button that sends 1 when pressed and 0 when let go: the letting go is heard and
        // does nothing, so it neither fires GO again nor undoes its own press.
        let released = patch.value.as_bool() == Some(false);
        match segs {
            ["cue", "go"] => released || self.cue_go_with_countdown(None, now),
            ["cue", "back"] => released || self.cue_back(now),
            ["cue", "stop"] => {
                self.cue_stop();
                true
            }
            ["cue", "pause"] => released || self.pause_show(now),
            ["cue", "resume"] => released || self.resume_show(now),
            ["cue", "seek"] => match patch.value {
                ParamValue::Number(at) => self.seek_show(at, now),
                _ => false,
            },
            ["cue", id, "go"] => released || self.cue_go_id(id, now),
            ["paint", id, "clear"] => super::super::room::clear_paint(id),
            ["record", verb] => self.record_control(verb, &patch.value),
            ["ambient", verb @ ("on" | "toggle" | "hold" | "resume" | "override")] => {
                self.ambient_control(verb, &patch.value, now)
            }
            ["ambient", "night"] => self.night_osc_control(&patch.value, now),
            ["ambient", "focus"] => {
                if let Some(on) = patch.value.as_bool() {
                    self.set_focus_enabled(on)
                } else {
                    let _ = self.toggle_focus();
                    true
                }
            }
            ["ambient", "grab"] => self.grab_osc_control(&patch.value),
            ["ambient" | "lumap", "follower", rest @ ..] => {
                self.follower_osc_control(rest, &patch.value, now)
            }
            // A game's answer to lumap's hello: hearing it was all.
            ["game", "hello"] => true,
            ["game", "rumble"] => self.game_rumble_control(&patch.value),
            ["game", "lightbar"] => self.game_lightbar_control(&patch.value),
            ["game", "sound", "place"] => self.game_sound_place_control(&patch.value),
            ["lumap", "stage", "audio", "sfx_at"] => self.stage_audio_sfx_at_control(&patch.value),
            ["lumap", "stage", "audio", "emitter_pos"] => {
                self.stage_audio_emitter_pos_control(&patch.value)
            }
            ["companion", rest @ ..] => self.companion_osc_control(rest, &patch.value),
            ["notify"] | ["notify", _] => {
                let topic = segs.get(1).copied().unwrap_or("notice");
                let text = match &patch.value {
                    ParamValue::Text(s) => s.clone(),
                    ParamValue::Bool(true) => topic.to_string(),
                    ParamValue::Bool(false) => String::new(),
                    ParamValue::Number(v) => format!("{v}"),
                };
                if !text.is_empty() || segs.len() > 1 {
                    let notice = lumap_core::rules::Notification::new(topic, &text, "");
                    // A rule's own /notify patch is marked as such, so it cannot set rules off.
                    let origin = if self.rule_is_acting() {
                        super::notify::NoticeOrigin::Rule
                    } else {
                        super::notify::NoticeOrigin::Osc
                    };
                    self.receive_notice(origin, notice, None, now);
                }
                true
            }
            _ => {
                if let Some(handled) = self.dispatch_batch6_control(segs, &patch.value, now) {
                    return handled;
                }
                match self.project.apply_patch(patch) {
                    Ok(()) => {
                        self.dirty = true;
                        for other in kin {
                            if self.project.apply_patch(other).is_ok() {
                                if let Some(fb) = &self.feedback {
                                    fb.send(other);
                                }
                            }
                        }
                        if self.project.blackout {
                            self.trigger_rumble(lumap_core::game::RumblePulse::STOP);
                        }
                        // The music goes down with a blackout and comes back up with its end.
                        self.sync_music_mute();
                        // A hand on a fader keeps the ambient scene waiting; its own values do not.
                        if segs.first() != Some(&"ambient") && !self.ambient.showing() {
                            self.ambient.activity(now, false);
                        }
                        if let Some(fb) = &self.feedback {
                            fb.send(patch);
                        }
                        self.keep_live(patch, now);
                        true
                    }
                    Err(e) => self.control_refused(&e),
                }
            }
        }
    }

    /// Where a running or paused show is, for the phone remote's Pause and position bar.
    #[must_use]
    pub fn remote_transport(&self, now: f64) -> Option<RemoteTransport> {
        let t = self.transport(now)?;
        Some(RemoteTransport {
            paused: self.show_paused(),
            position: t.elapsed,
            length: t.total,
        })
    }

    fn grab_osc_control(&mut self, value: &ParamValue) -> bool {
        let on = match value {
            ParamValue::Bool(b) => *b,
            ParamValue::Number(n) => *n >= 0.5,
            ParamValue::Text(_) => !self.grab_config().enabled,
        };
        self.set_grab_enabled(on)
    }

    /// The ambient scene and Room Mode state as the phone remote's Room tab sees it; `None`
    /// when the show has no ambient pieces, followers, wind-down, or grab-and-snap configured.
    #[must_use]
    pub fn remote_ambient(&self) -> Option<RemoteAmbient> {
        let a = &self.project.ambient;
        let has_followers = !self.project.followers.slots.is_empty();
        let has_night = self.project.night_mode.enabled || self.project.night_mode.schedule_enabled;
        let grab = self.active_grab_summary();
        let any_room = !a.pieces.is_empty() || has_followers || has_night || grab.enabled;
        any_room.then(|| {
            let night = self.night_status();
            RemoteAmbient {
                showing: self.ambient.showing(),
                held: self.ambient.held(),
                enabled: a.enabled,
                level: a.level,
                next_in: self.ambient.next_in(),
                has_sound: a.pieces.iter().any(|p| p.sound.is_some()),
                sound: a.sound,
                sound_level: a.sound_level,
                room_light_luma: self.room_light.map(|rl| rl.luma),
                style_pack: a.style_pack,
                presence_state: a
                    .presence
                    .enabled
                    .then(|| self.presence_state().name().to_string()),
                cannot_see: a.presence.enabled && self.presence.cannot_see,
                seeing_someone: a.presence.enabled && self.presence.seeing_someone,
                override_on: self.presence.takeover.is_some(),
                override_line: self.takeover_line(),
                night_active: night.active || night.asleep,
                night_phase: Some(night.phase.label().to_string()),
                has_followers,
                followers_pinned: self.any_follower_pinned(),
                grab_enabled: grab.enabled,
                grab_status: grab.enabled.then_some(grab.pill_text),
                focus_active: self.is_focus_active(),
                custom_atmospheres: self
                    .custom_atmospheres()
                    .into_iter()
                    .map(|snap| (snap.id, snap.name))
                    .collect(),
            }
        })
    }

    /// `/record/start`, `/record/stop`, `/record/toggle`, and `/record/active` with a value. A
    /// button that sends 1 when pressed and 0 when let go would start and at once stop a
    /// recording, so the three commands ignore a zero.
    fn record_control(&mut self, verb: &str, value: &ParamValue) -> bool {
        use super::super::record::Ask;
        let on = value.as_bool().unwrap_or(true);
        let ask = match verb {
            "active" => Some(if on { Ask::Start } else { Ask::Stop }),
            "start" if on => Some(Ask::Start),
            "stop" if on => Some(Ask::Stop),
            "toggle" if on => Some(Ask::Toggle),
            "start" | "stop" | "toggle" => None,
            _ => return false,
        };
        if ask.is_some() {
            self.record_ask = ask;
        }
        true
    }

    /// Takes over the running controllers and session preferences of the editor this one
    /// replaces (New, Open). They keep their sockets and ports: rebinding would fail while the
    /// old editor still holds them, and the operator's OSC, remote and MIDI would silently stop.
    /// The file the room's ambient scene is kept in comes along too, whichever show is next.
    pub fn adopt_services(&mut self, old: &mut Editor) {
        self.osc = old.osc.take();
        // The last show's companion picture and room sound never stay for the next one.
        old.withdraw_companion_view();
        old.end_room_audio();
        self.remote = old.remote.take();
        self.midi = old.midi.take();
        self.feedback = old.feedback.take();
        self.edit_on_wall = old.edit_on_wall;
        if self.room_file.is_none() {
            self.room_file.clone_from(&old.room_file);
        }
        // The controllers are the same ones whatever show is open: their names, where their
        // sticks rest and what their lights show are theirs.
        self.game.sticks.rests = std::mem::take(&mut old.game.sticks.rests);
        self.game.pads.adopt(&mut old.game.pads);
        self.rules.adopt_webhook(&mut old.rules);
        self.autosave = old.autosave.clone();
        self.autosave.mark_saved(std::time::Instant::now());
    }

    /// Blackout on or off (B, the Blackout button). In the editor it is one undo step; in
    /// show mode, where edits are locked, it goes live like a controller would.
    pub fn toggle_blackout(&mut self, now: f64) -> bool {
        let value = ParamValue::Bool(!self.project.blackout);
        if self.show_mode {
            let Ok(address) = ParamAddress::parse("/show/blackout") else {
                return false;
            };
            return self.handle_control(&ParamPatch { address, value }, now);
        }
        let ok = self.set_param("/show/blackout", value);
        if self.project.blackout {
            self.trigger_rumble(lumap_core::game::RumblePulse::STOP);
        }
        self.sync_music_mute();
        self.commit();
        ok
    }

    /// Opens (or closes, with an empty name) the MIDI input port.
    pub fn set_midi_port(&mut self, name: Option<&str>) -> Result<(), String> {
        self.midi = None;
        self.midi_error = None;
        let Some(name) = name else { return Ok(()) };
        match MidiListener::open(name) {
            Ok(l) => {
                self.status = format!("MIDI: {}", l.name());
                self.midi = Some(l);
                Ok(())
            }
            Err(e) => {
                self.status = e.to_string();
                self.midi_error = Some(e.to_string());
                Err(e.to_string())
            }
        }
    }

    /// Arms learn mode: the next MIDI message maps to `address`, a fader over 0 to 1.
    pub fn arm_midi_learn(&mut self, address: &str, mode: MidiMode) {
        self.midi_learn = Some((address.to_string(), mode));
        self.midi_learn_range = None;
        self.status = format!(
            "Move a slider or press a button on your controller: it will do {}.",
            crate::plain_words::address(address)
        );
    }

    /// Arms learn mode with a fader range: the control at its lowest gives `min`, at its
    /// highest `max` (`min` above `max` turns it upside down).
    pub fn arm_midi_learn_ranged(&mut self, address: &str, mode: MidiMode, min: f64, max: f64) {
        self.arm_midi_learn(address, mode);
        self.midi_learn_range = Some((min, max));
    }

    /// Stops waiting for a control to learn.
    pub fn cancel_midi_learn(&mut self) {
        self.midi_learn = None;
        self.midi_learn_range = None;
    }

    /// Forgets the MIDI mapping at `index` in the list, and only that one: another control
    /// on the same address stays mapped.
    pub fn forget_midi(&mut self, index: usize) -> bool {
        let Some(mapping) = self.project.midi.mappings.get(index).cloned() else {
            return false;
        };
        let done = self.edit_named("Forget MIDI control", move |p| {
            p.midi.forget_index(index);
        });
        if done {
            self.status = format!(
                "{} is no longer on that control. Undo brings it back.",
                crate::plain_words::address(&mapping.address)
            );
        }
        done
    }

    /// Sets the fader range of the MIDI mapping at `index` in the list.
    pub fn set_midi_range(&mut self, index: usize, min: f64, max: f64) -> bool {
        if index >= self.project.midi.mappings.len() || !(min.is_finite() && max.is_finite()) {
            return false;
        }
        self.edit_named("Change MIDI range", move |p| {
            p.midi.set_range(index, min, max);
        })
    }

    /// Handles one MIDI event: completes learn mode, or applies the mapped patches.
    pub fn handle_midi_event(&mut self, event: MidiEvent, now: f64) -> usize {
        self.last_midi = Some(event);
        // Learning left armed when the show went live: the show is locked, so nothing can be
        // learned, and the press does what it is mapped to instead of being eaten.
        if self.show_mode && self.midi_learn.take().is_some() {
            self.midi_learn_range = None;
            self.status = "not mapped: the show is locked while it is live".into();
        }
        if let Some((address, mode)) = self.midi_learn.take() {
            let key = event.key;
            let (min, max) = self.midi_learn_range.take().unwrap_or((0.0, 1.0));
            let learned = self.edit(move |p| p.midi.learn_ranged(key, &address, mode, min, max));
            self.status = if learned {
                "mapped".into()
            } else {
                "not mapped: the show is locked while it is live".into()
            };
            return 0;
        }
        let patches = self.project.midi.translate(&event);
        patches
            .iter()
            .filter(|p| {
                let cmd = lumap_core::command::Command::SetParam {
                    address: p.address.to_string(),
                    value: p.value.clone(),
                };
                self.dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::Midi,
                        cmd,
                    ),
                    now,
                )
                .is_ok_and(|o| o.changed)
            })
            .count()
    }

    /// Drains the MIDI port.
    pub fn poll_midi(&mut self, now: f64) -> usize {
        let events = match &self.midi {
            Some(m) => m.drain(),
            None => return 0,
        };
        events
            .into_iter()
            .map(|e| self.handle_midi_event(e, now))
            .sum()
    }

    /// Sets (or restarts) the OSC server on `port` (`0` disables); binds `0.0.0.0` only when `lan` is true.
    pub fn set_osc_port_with_bind(&mut self, port: u16, lan: bool) -> Result<(), String> {
        self.osc = None;
        self.osc_error = None;
        if port == 0 {
            return Ok(());
        }
        let bind_host = if lan { "0.0.0.0" } else { "127.0.0.1" };
        match lumap_control::OscServer::bind((bind_host, port)) {
            Ok(s) => {
                self.status = format!("OSC on {bind_host}:{}", s.local_addr().port());
                self.osc = Some(s);
                Ok(())
            }
            Err(e) => {
                let in_use = matches!(
                    e,
                    lumap_control::ControlError::Bind(_, ref io)
                        if io.kind() == std::io::ErrorKind::AddrInUse
                );
                let msg = if in_use {
                    format!(
                        "OSC port {port} is already in use by another app. Change it in Perform > Control."
                    )
                } else {
                    e.to_string()
                };
                self.status.clone_from(&msg);
                self.osc_error = Some(msg.clone());
                Err(msg)
            }
        }
    }

    /// Sets (or clears) the OSC feedback destination, `host:port`.
    pub fn set_feedback(&mut self, target: &str) -> Result<(), String> {
        self.feedback = None;
        if target.trim().is_empty() {
            return Ok(());
        }
        let fb = OscFeedback::new(target.trim()).map_err(|e| format!("{target}: {e}"))?;
        self.feedback = Some(fb);
        Ok(())
    }

    /// Starts (or stops with `0`) the phone remote on `port`.
    pub fn set_remote_port(&mut self, port: u16) -> Result<(), String> {
        let certificates = crate::settings::settings_path()
            .and_then(|p| p.parent().map(std::path::Path::to_path_buf));
        self.set_remote_port_in(port, certificates)
    }

    /// [`Self::set_remote_port`], with the folder the https certificate is kept in (none: plain
    /// http only). The secure door opens on the next port up, or a free one when that is taken,
    /// a moment later ([`Self::poll_remote`]); until then, and if it cannot, links are http.
    pub fn set_remote_port_in(
        &mut self,
        port: u16,
        certificates: Option<std::path::PathBuf>,
    ) -> Result<(), String> {
        self.remote = None;
        if port == 0 {
            return Ok(());
        }
        let mut server = RemoteServer::bind_with_phones(port, self.phone_store())?;
        if let Some(dir) = certificates {
            server.keep_secure(dir, port.checked_add(1).unwrap_or(0));
        }
        self.remote = Some(server);
        self.remote_published_port = None;
        self.remote_dirty = true;
        Ok(())
    }

    /// Binds an ephemeral `RemoteServer` on `127.0.0.1:0` / `0.0.0.0:0` for E2E tests.
    #[doc(hidden)]
    #[allow(clippy::unwrap_used)]
    pub fn start_ephemeral_remote(&mut self) -> u16 {
        let server = RemoteServer::bind_with_phones(0, self.phone_store()).unwrap();
        let port = server.addr().port();
        self.remote = Some(server);
        self.remote_published_port = None;
        self.remote_dirty = true;
        port
    }

    /// Binds an ephemeral UDP `OscServer` on `127.0.0.1:0` for E2E tests.
    #[doc(hidden)]
    #[allow(clippy::unwrap_used)]
    pub fn start_ephemeral_osc(&mut self) -> u16 {
        let server = lumap_control::OscServer::bind(("127.0.0.1", 0)).unwrap();
        let port = server.local_addr().port();
        self.osc = Some(server);
        port
    }

    /// Base URL of the phone remote without query token: `https://<ip>:<port>` while the secure
    /// door is open, else [`Self::remote_plain_base_url`]. For a phone's browser.
    pub fn remote_base_url(&self) -> Option<String> {
        let r = self.remote.as_ref()?;
        Some(match r.secure_addr() {
            Some(door) => format!("https://{}", self.remote_link_addr(door.port())),
            None => format!("http://{}", self.remote_link_addr(r.addr().port())),
        })
    }

    /// The `http://<ip>:<port>` of the phone remote, which is always there. What a program is
    /// given (a webhook, the companion SDK, an AI's MCP client): those refuse a certificate
    /// nobody vouches for, and nobody is there to tap past the warning.
    pub fn remote_plain_base_url(&self) -> Option<String> {
        let r = self.remote.as_ref()?;
        Some(format!("http://{}", self.remote_link_addr(r.addr().port())))
    }

    /// Where a link to `port` on this machine points. The
    /// address is the one the person picked (`remote_host`), or else the one lumap picks: the
    /// default route's, unless that is a VPN's or a virtual switch's.
    fn remote_link_addr(&self, port: u16) -> std::net::SocketAddr {
        // A network picked at home is not there at the venue: then lumap picks again.
        let ip = self
            .remote_host
            .filter(|ip| {
                lumap_control::web::nics::still_present(*ip, &lumap_control::web::lan_interfaces())
            })
            .or_else(lumap_control::web::lan_ip)
            .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST));
        std::net::SocketAddr::new(ip, port)
    }

    /// URL a phone on the same network can open, including its one-tap session token.
    pub fn remote_url(&self) -> Option<String> {
        self.remote_role_url(lumap_control::web::RemoteRole::Full)
    }

    /// URL of the phone remote for one role: the full remote, or a link that can only run the
    /// show, only the room, only the lamp and the game, or only the game. The token in the
    /// link is that role's own, and the server holds whoever opens it to the role; the
    /// `role=` word only tells the page what to draw before it has asked.
    pub fn remote_role_url(&self, role: lumap_control::web::RemoteRole) -> Option<String> {
        self.role_url_on(&self.remote_base_url()?, role)
    }

    /// [`Self::remote_role_url`] over plain http, while the main link is https: for a phone that
    /// will not go past the certificate warning. `None` when the main link is the plain one.
    pub fn remote_plain_role_url(&self, role: lumap_control::web::RemoteRole) -> Option<String> {
        self.remote.as_ref()?.secure_addr()?;
        self.role_url_on(&self.remote_plain_base_url()?, role)
    }

    fn role_url_on(&self, base: &str, role: lumap_control::web::RemoteRole) -> Option<String> {
        let r = self.remote.as_ref()?;
        let token = r.role_token(role);
        Some(if role == lumap_control::web::RemoteRole::Full {
            format!("{base}/?token={token}")
        } else {
            format!("{base}/?token={token}&role={}", role.slug())
        })
    }

    /// 6-digit pairing PIN displayed beside the phone remote QR code.
    pub fn remote_pin(&self) -> Option<String> {
        self.remote.as_ref().map(RemoteServer::pin)
    }

    /// Answers an MCP client's `lumap_preview` on this (the editor's) thread: the command tried
    /// as the MCP actor without running it, with its diff and ghost. Changes nothing.
    pub fn answer_preview(&mut self, req: lumap_control::mcp_preview::PreviewRequest, now: f64) {
        let answer = crate::assistant_bus::dry_run_answer(
            self,
            lumap_core::command::Actor::Mcp,
            &req.command,
            now,
        );
        req.reply(answer);
    }

    /// Executes one queued [`RemoteCommand`] through the command bus and returns whether it
    /// changed live state (`Ok(true)`), succeeded without changing state (`Ok(false)`), or was
    /// refused with a plain-language reason (`Err(reason)`).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn run_remote_command(
        &mut self,
        command: RemoteCommand,
        now: f64,
    ) -> Result<bool, String> {
        self.note_phone(&command);
        match command {
            RemoteCommand::Tracked { command, reply } => {
                let res = self.run_remote_command(*command, now);
                let done = match &res {
                    Ok(_) => Ok(()),
                    Err(why) => Err(why.clone()),
                };
                reply.finish(done);
                res
            }
            RemoteCommand::OfParty { party, command } => self.run_of_party(party, *command, now),
            RemoteCommand::BusCall(req) => {
                let res = self.dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::Mcp,
                        req.command.clone(),
                    ),
                    now,
                );
                match res {
                    Ok(outcome) => {
                        let changed = outcome.changed;
                        let mut val = serde_json::json!({
                            "ok": true,
                            "command": outcome.command_id,
                            "says": outcome.says,
                            "changed": outcome.changed,
                        });
                        if let Some(msg) = outcome.message {
                            val["message"] = serde_json::Value::String(msg);
                        }
                        req.reply(Ok(val));
                        Ok(changed)
                    }
                    Err(why) => {
                        req.reply(Err(why.clone()));
                        Err(why)
                    }
                }
            }
            RemoteCommand::Param(p) => self
                .dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::PhoneRemote,
                        lumap_core::command::Command::SetParam {
                            address: p.address.to_string(),
                            value: p.value,
                        },
                    ),
                    now,
                )
                .map(|o| o.changed),
            RemoteCommand::Bus(command) => self
                .dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::Mcp,
                        command,
                    ),
                    now,
                )
                .map(|o| o.changed),
            RemoteCommand::Preview(req) => {
                self.answer_preview(req, now);
                Ok(false)
            }
            RemoteCommand::CueGo(id) => self
                .dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::PhoneRemote,
                        lumap_core::command::Command::GoCue { id },
                    ),
                    now,
                )
                .map(|o| o.changed),
            RemoteCommand::PutBack => {
                // The editor lights the dots and takes the photos (`put_back.rs`); it refuses
                // under Blackout and while a show runs, and says why.
                self.stage.put_back_asked = true;
                Ok(true)
            }
            RemoteCommand::CueStop => self
                .dispatch(
                    lumap_core::command::CommandEnvelope::new(
                        lumap_core::command::Actor::PhoneRemote,
                        lumap_core::command::Command::StopShow,
                    ),
                    now,
                )
                .map(|o| o.changed),
            RemoteCommand::Notify {
                topic,
                title,
                body,
                color,
            } => {
                if color.is_some() {
                    let mut n = lumap_core::rules::Notification::new(&topic, &title, &body);
                    n.color = color;
                    self.receive_notice(super::notify::NoticeOrigin::Web, n, None, now);
                    Ok(true)
                } else {
                    self.dispatch(
                        lumap_core::command::CommandEnvelope::new(
                            lumap_core::command::Actor::PhoneRemote,
                            lumap_core::command::Command::DispatchNotification {
                                topic,
                                title,
                                body,
                            },
                        ),
                        now,
                    )
                    .map(|o| o.changed)
                }
            }
            // The web remote wraps its companion requests in `Asked`; one without it is an
            // outside AI's (MCP, or a token with no paired phone).
            RemoteCommand::Asked {
                asker,
                who,
                command,
            } => self.run_asked_command(*command, asker, who, now),
            RemoteCommand::Companion(cmd) => {
                let asker = lumap_core::companion::rights::CompanionAsker::OutsideAi;
                self.companion_command_as(cmd, asker, None, now, false)
            }
            RemoteCommand::CompanionAmbient(op) => self.companion_ambient_from_api(&op),
            RemoteCommand::CompanionTell(text) => {
                // Who sent it is not known: a guest's phone, the least trusted.
                self.tell_companion(&text, super::companion_tell::TellFrom::Phone);
                self.remote_dirty = true;
                Ok(true)
            }
            RemoteCommand::CompanionHush => {
                self.hush_companion(
                    lumap_core::companion::manners::DEFAULT_HUSH_SECS,
                    lumap_core::companion::manners::HushSource::PhoneRemote,
                );
                self.remote_dirty = true;
                Ok(true)
            }
            RemoteCommand::SetFocus(enabled) => {
                let changed = self.set_focus_enabled(enabled);
                self.remote_dirty = true;
                Ok(changed)
            }
            RemoteCommand::RecallAtmosphere(id) => {
                let res = self.recall_custom_atmosphere(&id, self.sources.time());
                res.map(|()| true)
            }
            RemoteCommand::RoomLightLux(lux) => {
                self.room_light = Some(lumap_sources::room_light::RoomLightReading::from_lux(lux));
                Ok(true)
            }
            RemoteCommand::RoomEdge { projector, id, on } => {
                let did = self.switch_room_edge(&projector, &id, on);
                if let Err(why) = &did {
                    self.status.clone_from(why);
                }
                self.remote_dirty = true;
                did.map(|_| true)
            }
            RemoteCommand::AmbientStylePack(pack) => {
                self.ambient_settings(|a| a.style_pack = pack);
                Ok(true)
            }
            RemoteCommand::InboundHook {
                hook_id,
                secret,
                payload_json,
            } => self
                .dispatch_inbound_hook(&hook_id, secret.as_deref(), &payload_json, now)
                .map(|fired| fired > 0),
            RemoteCommand::MemoryPinAdd {
                surface,
                text,
                zone,
                timer_minutes,
            } => {
                let target = if surface.trim().is_empty() {
                    self.project
                        .surfaces
                        .first()
                        .map(|s| s.id.clone())
                        .unwrap_or_default()
                } else {
                    surface
                };
                let due = timer_minutes.and_then(|m| {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .ok()
                        .map(|d| d.as_secs().saturating_add(u64::from(m) * 60))
                });
                self.add_memory_pin(&target, [0.5, 0.5], &text, zone, due, None)
                    .map(|_| true)
            }
            RemoteCommand::MemoryPinDismiss { id } => {
                if self.dismiss_memory_pin(&id) {
                    Ok(true)
                } else {
                    Err(format!("No spatial note {id:?}."))
                }
            }
            RemoteCommand::PhonePointer(input) => self.apply_phone_pointer(&input, now),
            RemoteCommand::WallItemAction(action) => self.apply_wall_item_action(&action, now),
            RemoteCommand::SaveAtmosphere { name } => {
                let _ = self.save_room_as_atmosphere(&name);
                self.remote_dirty = true;
                Ok(true)
            }
            RemoteCommand::Cast(action) => self.apply_cast_route_action(action),
            other @ (RemoteCommand::Dock(_)
            | RemoteCommand::RoomPalette(_)
            | RemoteCommand::Sketch(_)
            | RemoteCommand::Soundboard(_)
            | RemoteCommand::Shortcut(_)
            | RemoteCommand::CueExpect { .. }
            | RemoteCommand::GameJoin { .. }
            | RemoteCommand::GameInput { .. }
            | RemoteCommand::SetKeepPersonalOnPhone(_)
            | RemoteCommand::ClearPrivateInbox) => self.run_batch6_remote_command(other, now),
            other @ (RemoteCommand::TrackpadKeyboard(_)
            | RemoteCommand::RoomWalk(_)
            | RemoteCommand::Crowd(_)) => self.run_batch7_remote_command(other, now),
            other @ (RemoteCommand::AssistantAsk(_)
            | RemoteCommand::AssistantApprove { .. }
            | RemoteCommand::AssistantStop
            | RemoteCommand::AssistantUndo) => {
                self.pending_phone_assistant.push(other);
                self.remote_dirty = true;
                Ok(true)
            }
        }
    }

    /// Drains remote commands and publishes the current state to the page.
    pub fn poll_remote(&mut self, now: f64) -> usize {
        let picked = self.remote_host;
        let port = match &mut self.remote {
            Some(r) => {
                r.poll_secure(picked);
                r.addr().port()
            }
            None => return 0,
        };
        let commands = match &self.remote {
            Some(r) => r.drain(),
            None => return 0,
        };
        let mut n = 0;
        for c in commands {
            if matches!(self.run_remote_command(c, now), Ok(true)) {
                n += 1;
            }
        }
        self.empty_seats_after_partys_over(); // A Party's over from the owner's phone, too.
        let should_publish = n > 0
            || self.remote_dirty
            || self.remote_published_port != Some(port)
            || self
                .remote_published_at
                .is_none_or(|t| now - t >= 0.25 || now < t);
        if should_publish {
            self.remote_dirty = false;
            self.remote_published_at = Some(now);
            self.remote_published_port = Some(port);
            if self.remote.is_some() {
                let state = self.build_remote_state(now);
                if let Some(r) = &self.remote {
                    r.publish(state);
                }
            }
        }
        n
    }

    fn remote_game_state(&self) -> Option<RemoteGame> {
        self.build_remote_game_state()
    }

    fn remote_params(&self) -> std::collections::BTreeMap<String, ParamValue> {
        let mut params = capture(&self.project);
        // What each Message board says, so the page can show and change it; and the
        // badges and check-ins the widget routes find their widget by.
        for s in &self.project.sources {
            if let lumap_core::project::SourceKind::Widget(w) = &s.kind {
                params.extend(super::widget_publish::widget_params(&s.id, w));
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
        // A made show's layers are driven by its own cues: no faders for them.
        params.retain(|address, _| !lumap_core::autoshow::is_made_address(address));
        params
    }

    fn build_remote_state(&mut self, now: f64) -> RemoteState {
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
            params: self.remote_params(),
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
            transport: self.remote_transport(now),
            ambient: self.remote_ambient(),
            room_edges: self.remote_room_edges(),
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
            // The server says where its https door is.
            secure_port: None,
            ..RemoteState::default()
        };
        self.populate_batch6_remote_state(&mut state, now);
        self.populate_batch7_remote_state(&mut state);
        state
    }
}
