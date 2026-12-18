//! Local companion intent execution helpers split out of `companion_tell.rs`.

use super::{alert_reply, ok_reply, unix_now};
use crate::state::Editor;
use lumap_core::companion::ambient::AmbientOp;
use lumap_core::companion::understand::{BrightnessChange, CompanionMoveTarget};
use lumap_core::companion::{CompanionCommand, CompanionMood, FollowCameraMode};
use std::time::{Duration, Instant};

impl Editor {
    pub(super) fn run_focus(&mut self, enabled: bool) -> (String, bool, Option<CompanionMood>) {
        self.companion.tell.focus_mode = enabled;
        if !enabled {
            return ("Focus mode off.".into(), true, Some(CompanionMood::Neutral));
        }
        self.companion.voice.stop();
        self.ambient_settings(|a| a.sound = false);
        (
            "Focus mode on. Keeping quiet.".into(),
            false,
            Some(CompanionMood::Neutral),
        )
    }

    pub(super) fn run_undo(&mut self, all: bool) -> (String, bool, Option<CompanionMood>) {
        let msg = if all {
            match self.undo_all_companion_turns() {
                0 => "Nothing to undo.".into(),
                n => format!("Undid {n} changes."),
            }
        } else if self.undo_latest_companion_turn() {
            self.companion.tell.varied("undo_one", "")
        } else {
            "Nothing to undo.".into()
        };
        ok_reply(msg)
    }

    pub(super) fn run_local_ambient(
        &mut self,
        op: &AmbientOp,
        near_pin: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        if let (
            AmbientOp::Put {
                choice,
                surface,
                zone: None,
            },
            Some(pin),
        ) = (op, near_pin)
        {
            if let Some(why) = self.ambient_change_blocked() {
                return alert_reply(why);
            }
            return match self.ambient_put_near_pin(choice, surface, pin) {
                Ok(()) => {
                    self.history
                        .name_top(format!("Companion: put {} by {pin}", choice.name));
                    let summary = format!("{} is on {surface} by the {pin}", choice.name);
                    ok_reply(self.companion.tell.varied("ambient", &summary))
                }
                Err(why) => alert_reply(why),
            };
        }
        match self.ambient_apply(op, "Companion") {
            Ok(says) => ok_reply(self.companion.tell.varied("ambient", &says)),
            Err(why) => alert_reply(why),
        }
    }

    pub(super) fn run_swap_pieces(
        &mut self,
        a_id: &str,
        b_id: &str,
    ) -> (String, bool, Option<CompanionMood>) {
        if let Some(why) = self.ambient_change_blocked() {
            return alert_reply(why);
        }
        let (a_id, b_id) = (a_id.to_string(), b_id.to_string());
        let ok = self.edit_ambient_named(&format!("Companion: swap {a_id} and {b_id}"), |p| {
            let Some(ia) = p.ambient.pieces.iter().position(|x| x.id == a_id) else {
                return;
            };
            let Some(ib) = p.ambient.pieces.iter().position(|x| x.id == b_id) else {
                return;
            };
            if ia != ib {
                let (lo, hi) = if ia < ib { (ia, ib) } else { (ib, ia) };
                let (left, right) = p.ambient.pieces.split_at_mut(hi);
                std::mem::swap(&mut left[lo].surface, &mut right[0].surface);
                std::mem::swap(&mut left[lo].zone, &mut right[0].zone);
            }
        });
        if ok {
            ok_reply(format!("Swapped {a_id} and {b_id}."))
        } else {
            alert_reply("Could not swap those pieces.")
        }
    }

    pub(super) fn run_add_pin(
        &mut self,
        surface: &str,
        text: &str,
        near_pin: Option<&str>,
        timer_minutes: Option<u32>,
    ) -> (String, bool, Option<CompanionMood>) {
        let anchor = near_pin
            .and_then(|pin| {
                self.project
                    .surface(surface)?
                    .pins
                    .iter()
                    .find(|p| p.name.eq_ignore_ascii_case(pin))
            })
            .map_or([0.5_f32, 0.5_f32], |p| {
                let x = if p.at.x < 0.5 {
                    (p.at.x as f32 + 0.16).min(0.9)
                } else {
                    (p.at.x as f32 - 0.16).max(0.1)
                };
                [x, (p.at.y as f32).clamp(0.12, 0.88)]
            });
        let due = timer_minutes.map(|m| unix_now().saturating_add(u64::from(m) * 60));
        match self.add_memory_pin(surface, anchor, text, None, due, None) {
            Ok(p) => ok_reply(format!(
                "Pinned \"{}\" on {}.",
                p.pin.text, p.pin.surface_id
            )),
            Err(why) => alert_reply(why),
        }
    }

    pub(super) fn run_remove_pin(&mut self, query: &str) -> (String, bool, Option<CompanionMood>) {
        let q = query.trim().to_ascii_lowercase();
        let found = self
            .project
            .memory_pins
            .pins
            .iter()
            .find(|p| {
                !p.dismissed
                    && (p.id.eq_ignore_ascii_case(&q) || p.text.to_ascii_lowercase().contains(&q))
            })
            .map(|p| (p.id.clone(), p.text.clone()));
        match found {
            Some((id, text)) if self.dismiss_memory_pin(&id) => {
                ok_reply(format!("Unpinned \"{text}\"."))
            }
            _ => alert_reply(format!("No pinned note matching \"{query}\".")),
        }
    }

    pub(super) fn run_start_timer(
        &mut self,
        duration_secs: u64,
        label: &str,
        surface: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        let due = unix_now().saturating_add(duration_secs);
        let sid = surface
            .map(str::to_string)
            .or_else(|| self.project.surfaces.first().map(|s| s.id.clone()));
        if let Some(target) = sid {
            return match self.add_memory_pin(&target, [0.5, 0.5], label, None, Some(due), None) {
                Ok(_) => (format!("Started {label} on {target}."), true, None),
                Err(why) => (why, true, Some(CompanionMood::Alert)),
            };
        }
        self.apply_companion_command(CompanionCommand::Card {
            title: "Timer".into(),
            body: label.to_string(),
            bullets: Vec::new(),
            progress: Some(0.0),
            clear: false,
        });
        (format!("Started {label}."), true, None)
    }

    pub(super) fn run_brightness(
        &mut self,
        change: BrightnessChange,
    ) -> (String, bool, Option<CompanionMood>) {
        let cur = self.project.ambient.level;
        let next = match change {
            BrightnessChange::Brighter => (cur + 0.15).min(1.0),
            BrightnessChange::Dimmer => (cur - 0.15).max(0.1),
            BrightnessChange::Set(v) => v.clamp(0.05, 1.0),
        };
        self.ambient_settings(|a| a.level = next);
        let pct = format!("{:.0}", next * 100.0);
        (self.companion.tell.varied("brightness", &pct), true, None)
    }

    pub(super) fn run_quiet(
        &mut self,
        minutes: Option<u32>,
    ) -> (String, bool, Option<CompanionMood>) {
        self.companion.voice.stop();
        self.companion.speech = None;
        self.ambient_settings(|a| a.sound = false);
        self.companion.tell.quiet_until =
            minutes.map(|m| Instant::now() + Duration::from_secs(u64::from(m) * 60));
        let msg = match minutes {
            Some(60) => self.companion.tell.varied("quiet_hour", ""),
            Some(m) => format!("Quiet for {m} minutes."),
            None => self.companion.tell.varied("quiet_now", ""),
        };
        (msg, false, Some(CompanionMood::Sleepy))
    }

    fn move_companion_cmd(&mut self, x: Option<f32>, y: Option<f32>, surface: Option<String>) {
        self.apply_companion_command(CompanionCommand::Move {
            x,
            y,
            surface,
            size: None,
            instant: false,
        });
    }

    pub(super) fn run_companion_move(
        &mut self,
        target: &CompanionMoveTarget,
    ) -> (String, bool, Option<CompanionMood>) {
        match target {
            CompanionMoveTarget::Home => {
                let [hx, hy] = self.project.companion.home;
                self.move_companion_cmd(Some(hx), Some(hy), None);
                (self.companion.tell.varied("move_home", ""), true, None)
            }
            CompanionMoveTarget::BesideUser => {
                let [px, py] = self.companion.camera_person.unwrap_or([0.5, 0.45]);
                self.move_companion_cmd(Some(px), Some(py), None);
                (self.companion.tell.varied("come_here", ""), true, None)
            }
            CompanionMoveTarget::Surface(sid) => {
                self.move_companion_cmd(None, None, Some(sid.clone()));
                (self.companion.tell.varied("move_surface", sid), true, None)
            }
        }
    }

    pub(super) fn run_pin_here(
        &mut self,
        pinned: bool,
        surface: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        if self.project.followers.slots.is_empty() {
            let mode = if pinned {
                FollowCameraMode::Off
            } else {
                FollowCameraMode::BesideUser
            };
            self.companion_settings(|c| c.follow_camera = mode);
            let msg = if pinned {
                "Staying put here."
            } else {
                "Following again."
            };
            return (msg.into(), true, None);
        }
        if !pinned {
            self.unpin_all_followers();
            return ("Following again.".into(), true, None);
        }
        if let Some(sid) = surface {
            let ids: Vec<String> = self
                .project
                .followers
                .slots
                .iter()
                .map(|s| s.id.clone())
                .collect();
            for id in ids {
                self.pin_follower_slot(&id, Some(sid));
            }
        } else {
            self.pin_all_followers_here();
        }
        ("Pinned screens here.".into(), true, None)
    }

    pub(super) fn run_look_at(
        &mut self,
        target: Option<&str>,
    ) -> (String, bool, Option<CompanionMood>) {
        if let Some(phrase) = target {
            return match self.point_companion_at(phrase) {
                Ok(ray) => (format!("Looking at {}.", ray.target_label), true, None),
                Err(u) => (u.message, true, Some(CompanionMood::Alert)),
            };
        }
        if let (Some(proj), Some(pos)) = (self.companion_projector(), self.companion.camera_person)
        {
            self.point_companion_to(&proj, pos, "you");
        }
        self.apply_companion_command(CompanionCommand::SetMood(CompanionMood::Listening));
        (self.companion.tell.varied("look_you", ""), true, None)
    }
}
