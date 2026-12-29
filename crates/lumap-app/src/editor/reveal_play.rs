//! The reveal after a scan, played: what starts it, what skips it, and what the lamps and the
//! speakers do in time with it. Its frames come from [`lumap_session::scan::reveal`].

use super::LumapApp;
use eframe::egui;
use lumap_core::game::RumblePulse;
use lumap_session::scan::reveal::{LampSeat, Plan, Projector, Reveal};
use lumap_session::state::lamps::Lighting;
use lumap_sources::audio::spatial_sfx::synthesize_timer_tick;
use lumap_vision::reveal::Kind;
use std::time::{Duration, Instant};

/// What a lamp feels when the pulse meets it.
const TAP: RumblePulse = RumblePulse {
    left: 0.15,
    right: 0.5,
    duration_ms: 60,
    rate_hz: 0.0,
};
/// How loud a surface locks on.
const TICK_GAIN: f32 = 0.5;
/// A click this soon after the reveal was asked for is the end of a double click on its button.
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

/// True when `input` holds a new key press (or, with `clicks`, a mouse press): it skips the
/// reveal, and does nothing else. Keys with something of their own to do while the reveal
/// plays still reach it: blackout, the F keys (Go live), key combinations, and everything when
/// somebody is `typing`.
pub(super) fn skips(input: &mut egui::InputState, typing: bool, clicks: bool) -> bool {
    let mut skip = false;
    input.events.retain(|event| match event {
        egui::Event::Key {
            key,
            pressed: true,
            repeat,
            modifiers,
            ..
        } => {
            skip |= !repeat;
            let f_key = key.name().len() > 1
                && key.name().starts_with('F')
                && key.name()[1..].bytes().all(|b| b.is_ascii_digit());
            let combined = modifiers.command || modifiers.ctrl || modifiers.alt;
            typing || combined || f_key || *key == egui::Key::B
        }
        egui::Event::Text(_) => typing,
        egui::Event::PointerButton { pressed: true, .. } => {
            skip |= clicks;
            true
        }
        _ => true,
    });
    skip
}

impl LumapApp {
    /// Plays the reveal on the wall: every scanned projector of the scan on the sheet (or,
    /// with no scan there, of the show) plays the room its scan found, on one clock, and the
    /// lamps join in. A projector whose window is closed gets it opened for as long as the
    /// reveal plays.
    pub(crate) fn start_reveal(&mut self, now: Instant) {
        if self.editor.show_mode || self.editor.project.blackout {
            return;
        }
        self.editor.exit_tool_stage();
        self.editor.stop_reveal();
        let of_scan: Option<Vec<String>> = self
            .scan
            .as_ref()
            .map(|s| s.projectors().map(str::to_string).collect());
        let scans = &self.editor.scans;
        let projectors: Vec<Projector> = self
            .editor
            .project
            .outputs
            .iter()
            .map(|o| &o.id)
            .filter(|id| of_scan.as_ref().is_none_or(|ids| ids.contains(id)))
            .filter_map(|id| {
                let scan = scans.get(id)?;
                Some(Projector {
                    id: id.clone(),
                    names: (0..scan.found.len())
                        .map(|i| scans.found_name(id, i).map(str::to_string))
                        .collect(),
                    scan,
                })
            })
            .collect();
        if projectors.is_empty() {
            return;
        }
        let opened: Vec<String> = projectors
            .iter()
            .map(|p| &p.id)
            .filter(|id| !self.editor.open_outputs.contains(id))
            .cloned()
            .collect();
        self.editor.open_outputs.extend(opened.iter().cloned());
        let lamps = self
            .editor
            .room_lamps()
            .into_iter()
            .map(|lamp| LampSeat {
                id: lamp.id,
                number: lamp.number,
                here: lamp.here,
                place: lamp.place,
            })
            .collect();
        let plan = Plan {
            kind: Kind::Pulse,
            projectors,
            lamps,
            calm: self.settings.reduce_motion,
        };
        self.live.reveal_urgent = false;
        self.panels.scan_ui.reveal_played = true;
        self.editor.reveal = Some(Reveal::play(plan, opened, now));
    }

    /// The reveal's moments between two frames: a tap in each lamp the pulse met, and a soft
    /// tick for each surface that locked on, when the room's sounds are on.
    pub(super) fn tick_reveal(&mut self, now: Instant) {
        let Some(reveal) = &mut self.editor.reveal else {
            return;
        };
        let told = reveal.tell(now);
        if self.settings.reduce_motion {
            self.live.reveal_urgent = false;
        } else {
            self.live.reveal_urgent |= told.urgent;
            let bit = |n: &usize| n.checked_sub(1).filter(|n| *n < 32).map(|n| 1u32 << n);
            let struck = told.struck.iter().filter_map(bit).fold(0, |a, b| a | b);
            if struck != 0 {
                self.editor.feel_strikes(struck, TAP);
            }
        }
        if self.editor.project.ambient.sound {
            for _ in &told.locked {
                self.editor.play_surface_clip(
                    None,
                    None,
                    &synthesize_timer_tick(),
                    TICK_GAIN,
                    0.0,
                    true,
                );
            }
        }
    }

    /// What the light bars show while the reveal plays, and whether they are told at once.
    pub(super) fn reveal_lighting(&mut self, now: Instant) -> Option<(Lighting, bool)> {
        let (lights, left) = self.editor.reveal.as_ref()?.lights(now);
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let lamps: Vec<(String, [u8; 3])> = lights
            .into_iter()
            .map(|(id, rgb)| (id, rgb.map(byte)))
            .collect();
        let first = lamps.first()?.1;
        // They are lit again: nothing puts them out once this is over.
        self.live.beacon_dark_hold = false;
        let urgent = std::mem::take(&mut self.live.reveal_urgent);
        let room = if left < 1.0 {
            self.editor.eval_lamp(self.editor.sources.time())
        } else {
            self.hold_lamp(first, "Scan reveal");
            self.editor.game.pending_lightbar = None;
            super::state::lamps::DARK
        };
        let lamps = lamps.into_iter().collect();
        Some((Lighting::Reveal { lamps, room, left }, urgent))
    }

    /// Any key skips the reveal. Returns when the one still playing was asked for.
    pub(super) fn skip_reveal_by_key(&mut self, ctx: &egui::Context) -> Option<Instant> {
        let asked = self.editor.reveal.as_ref()?.asked();
        let typing = ctx.egui_wants_keyboard_input();
        if ctx.input_mut(|i| skips(i, typing, false)) {
            self.editor.stop_reveal();
            return None;
        }
        Some(asked)
    }

    /// Any click in lumap's window skips the reveal that was playing when the frame began
    /// (`revealed`), once what was clicked has done its work: the button that stops the reveal
    /// has not become the one that plays it again under the same click.
    pub(super) fn skip_reveal_by_click(
        &mut self,
        ctx: &egui::Context,
        revealed: Option<Instant>,
        now: Instant,
    ) {
        let playing = self.editor.reveal.as_ref().map(Reveal::asked);
        let Some(asked) = playing.filter(|_| playing == revealed) else {
            return;
        };
        if now.saturating_duration_since(asked) >= DOUBLE_CLICK
            && ctx.input(|i| i.pointer.any_click())
        {
            self.editor.stop_reveal();
        }
    }
}

#[cfg(test)]
#[path = "reveal_play_tests.rs"]
pub(super) mod tests;
