//! Speakers setup card (Settings -> Speakers): honest channel capability notice, top-down room
//! diagram, guided three-knock speaker placement ("Where did that come from?"), surround wall
//! orientation, per-speaker level/omit controls, and per-computer device profile persistence.

use super::{Actions, PanelState};
use crate::settings::Settings;
use eframe::egui::{self, Color32, Pos2, RichText, Stroke};
use lumap_core::room_sound::{
    canonical_devices, nearest_clock_place, Place, RoomWall, SpeakerSetup, SpeakerTopology,
    CLOCK_PLACES,
};
use lumap_sources::audio::mixer::{MixedAudioOut, PcmClip, SAMPLE_RATE};
use lumap_sources::audio::sink::synthesize_bell_mono;
use lumap_sources::live_input::os::{audio_output_formats, AudioOutputFormat};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex, PoisonError};

/// Per-computer saved speaker setups keyed by output device set.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeakerProfiles {
    /// Saved configurations.
    pub profiles: Vec<SpeakerSetup>,
}

impl SpeakerProfiles {
    /// Path to `speakers.toml` inside `LUMAP_CONFIG_DIR` or the platform config dir (a
    /// temporary folder in a test build).
    #[must_use]
    pub fn path() -> Option<PathBuf> {
        let dir = lumap_session::folders::config_dir_in(std::env::var_os("LUMAP_CONFIG_DIR"))?;
        Some(dir.join("speakers.toml"))
    }

    /// Loads saved profiles from disk (falls back to empty on missing/invalid file).
    #[must_use]
    pub fn load() -> Self {
        Self::path()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Best-effort save to `speakers.toml`.
    pub fn save(&self) {
        if let Some(p) = Self::path() {
            let _ = self.save_to(&p);
        }
    }

    /// Saves atomically to `path`.
    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(path, &text)
    }

    /// Resolves the active setup for `present_devices` and `detected` topology, falling back calmly
    /// when an auxiliary output is unplugged and restoring it when it returns.
    #[must_use]
    pub fn resolve(
        &self,
        present_devices: &[String],
        detected: SpeakerTopology,
    ) -> (SpeakerSetup, Option<String>) {
        let clean = canonical_devices(present_devices);
        let sig = clean.join(" | ");
        if let Some(exact) = self.profiles.iter().find(|p| {
            canonical_devices(&p.device_names).join(" | ") == sig && p.topology == detected
        }) {
            return (exact.clone(), None);
        }
        if !clean.is_empty() {
            if let Some(sup) = self.profiles.iter().find(|p| {
                let saved = canonical_devices(&p.device_names);
                saved.len() > clean.len() && clean.iter().all(|d| saved.contains(d))
            }) {
                let saved = canonical_devices(&sup.device_names);
                let missing: Vec<&str> = saved
                    .iter()
                    .filter(|d| !clean.contains(d))
                    .map(String::as_str)
                    .collect();
                let mut adapted = sup.clone();
                adapted.topology = detected;
                adapted.device_names = clean;
                // A speaker on a channel this output does not have would only swallow its sounds.
                adapted.speakers.retain(|s| {
                    s.channel_index < detected.pcm_channels()
                        && (s.device_name.is_empty() || present_devices.contains(&s.device_name))
                });
                if adapted.speakers.iter().all(|s| s.omitted || s.is_lfe) {
                    adapted = SpeakerSetup::from_topology_and_devices(detected, present_devices);
                }
                return (
                    adapted,
                    Some(format!(
                        "Output unplugged ({}) -- continuing with remaining speakers.",
                        missing.join(", ")
                    )),
                );
            }
        }
        if let Some(by_topo) = self
            .profiles
            .iter()
            .find(|p| p.device_names.is_empty() && p.topology == detected)
        {
            let mut copy = by_topo.clone();
            copy.device_names = clean;
            return (copy, None);
        }
        let note = if clean.is_empty() {
            None
        } else {
            self.not_found_note(detected)
        };
        (
            SpeakerSetup::from_topology_and_devices(detected, present_devices),
            note,
        )
    }

    /// Inserts or replaces the profile matching `setup.device_names` and `setup.topology`.
    pub fn upsert(&mut self, mut setup: SpeakerSetup) {
        setup.device_names = canonical_devices(&setup.device_names);
        let sig = setup.device_names.join(" | ");
        if let Some(slot) = self.profiles.iter_mut().find(|p| {
            canonical_devices(&p.device_names).join(" | ") == sig && p.topology == setup.topology
        }) {
            *slot = setup;
        } else {
            self.profiles.push(setup);
        }
    }
}

/// Playback seam for speaker knock tests and the end-of-calibration bell walk.
pub trait SpeakerTestPlayer: Send + Sync {
    /// Plays a three-knock test tone directly on hardware `pcm_channel` through the mixer.
    fn play_knock(&self, pcm_channel: usize, gain: f32, setup: &SpeakerSetup);
    /// Walks a soft chime bell once around the active directional speakers.
    fn play_bell_walk(&self, setup: &SpeakerSetup, gain: f32);
    /// Applies updated speaker configuration to the active player.
    fn apply_setup(&self, setup: &SpeakerSetup);
}

struct MixedSpeakerPlayer {
    out: Mutex<Option<MixedAudioOut>>,
}

impl MixedSpeakerPlayer {
    fn new() -> Self {
        Self {
            out: Mutex::new(None),
        }
    }

    fn with_out(&self, setup: &SpeakerSetup, f: impl FnOnce(&MixedAudioOut)) {
        let mut guard = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        let out = guard.get_or_insert_with(MixedAudioOut::open_system);
        out.set_speaker_setup(Some(setup.clone()));
        f(out);
    }
}

impl SpeakerTestPlayer for MixedSpeakerPlayer {
    fn play_knock(&self, pcm_channel: usize, gain: f32, setup: &SpeakerSetup) {
        self.with_out(setup, |out| {
            out.play_channel_knock(pcm_channel, gain);
        });
    }

    fn play_bell_walk(&self, setup: &SpeakerSetup, gain: f32) {
        self.with_out(setup, |out| {
            let bell = PcmClip::from_mono(&synthesize_bell_mono(SAMPLE_RATE, gain));
            for &deg in &[-30.0, 0.0, 30.0, 110.0, -110.0] {
                out.play_placed_clip(&bell, Place::at(deg, 0.0), gain);
            }
        });
    }

    fn apply_setup(&self, setup: &SpeakerSetup) {
        let guard = self.out.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(out) = guard.as_ref() {
            out.set_speaker_setup(Some(setup.clone()));
        }
    }
}

/// Recording test player for headless unit and UI calibration tests.
#[cfg(test)]
#[derive(Debug, Default)]
pub struct FakeSpeakerPlayer {
    /// Recorded `(pcm_channel, gain)` knocks.
    pub knocks: Mutex<Vec<(usize, f32)>>,
    /// Recorded bell walk angles.
    pub bell_walks: Mutex<Vec<Vec<f64>>>,
    /// Recorded setup updates.
    pub setups: Mutex<Vec<SpeakerSetup>>,
}

#[cfg(test)]
impl SpeakerTestPlayer for FakeSpeakerPlayer {
    fn play_knock(&self, pcm_channel: usize, gain: f32, setup: &SpeakerSetup) {
        self.knocks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((pcm_channel, gain));
        self.apply_setup(setup);
    }

    fn play_bell_walk(&self, setup: &SpeakerSetup, _gain: f32) {
        let angles: Vec<f64> = setup
            .speakers
            .iter()
            .filter(|s| !s.omitted && !s.is_lfe)
            .map(|s| setup.effective_angle(s))
            .collect();
        self.bell_walks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(angles);
    }

    fn apply_setup(&self, setup: &SpeakerSetup) {
        self.setups
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(setup.clone());
    }
}

/// Current step of the guided knock calibration wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CalibrationPhase {
    /// Normal card view.
    #[default]
    Idle,
    /// Playing three knocks on `speakers[step]` and asking where it came from.
    Knocking {
        /// Index into `setup.speakers`.
        step: usize,
    },
    /// Bell walked around the room: asking for confirmation.
    BellCheck,
}

/// Interactive state for the Speakers settings card.
pub struct SpeakersCardState {
    /// Per-computer saved profiles.
    pub profiles: SpeakerProfiles,
    /// Active speaker setup shown in the card.
    pub setup: SpeakerSetup,
    /// OS-detected topology for the active output.
    pub detected_topology: SpeakerTopology,
    /// Active OS output formats detected on the background probe.
    pub outputs: Vec<AudioOutputFormat>,
    /// One-line status note (e.g., when a Bluetooth speaker is unplugged).
    pub status_line: Option<String>,
    /// Guided calibration step.
    pub phase: CalibrationPhase,
    /// Live show gate (knocks never start while a show runs).
    pub live_show_active: bool,
    /// Quiet-hours gate (knocks wait for quiet hours).
    pub quiet_hours_active: bool,
    /// Ambient sound level ceiling for safe knock volume (`0..=1`).
    pub ambient_sound_level: f32,
    probe_rx: Option<Receiver<Vec<AudioOutputFormat>>>,
    probe_started: bool,
    player: Arc<dyn SpeakerTestPlayer>,
}

impl Default for SpeakersCardState {
    fn default() -> Self {
        let mut st =
            Self::with_player(Arc::new(MixedSpeakerPlayer::new()), SpeakerProfiles::load());
        // Until the outputs are read, show what is playing: opening Settings changes no sound.
        if let Some(active) = lumap_core::room_sound::active_speaker_setup() {
            st.setup = active;
        }
        st
    }
}

impl SpeakersCardState {
    /// Creates a card state backed by a custom [`SpeakerTestPlayer`] (used in tests).
    #[must_use]
    pub fn with_player(player: Arc<dyn SpeakerTestPlayer>, profiles: SpeakerProfiles) -> Self {
        let outputs = vec![AudioOutputFormat::stereo_default()];
        let (setup, status_line) = profiles.resolve(&[], SpeakerTopology::Stereo);
        Self {
            profiles,
            setup,
            detected_topology: SpeakerTopology::Stereo,
            outputs,
            status_line,
            phase: CalibrationPhase::Idle,
            live_show_active: false,
            quiet_hours_active: false,
            ambient_sound_level: 0.55,
            probe_rx: None,
            probe_started: false,
            player,
        }
    }

    /// Starts a background OS audio endpoint probe (safe to call every frame; runs once unless refreshed).
    pub fn ensure_probed(&mut self, ctx: &egui::Context) {
        if !self.probe_started {
            self.refresh_async(ctx);
        }
    }

    /// Triggers a fresh background OS audio output probe.
    pub fn refresh_async(&mut self, ctx: &egui::Context) {
        self.probe_started = true;
        let (tx, rx) = mpsc::channel();
        self.probe_rx = Some(rx);
        let wake = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("lumap-audio-probe".into())
            .spawn(move || {
                let list = audio_output_formats();
                let _ = tx.send(list);
                wake.request_repaint();
            });
    }

    /// Polls any completed background probe and applies detected outputs.
    pub fn poll_probe(&mut self) {
        let Ok(list) = self
            .probe_rx
            .as_ref()
            .map_or(Err(mpsc::TryRecvError::Empty), Receiver::try_recv)
        else {
            return;
        };
        self.probe_rx = None;
        self.apply_detected_outputs(list);
    }

    /// Applies a new list of detected OS audio outputs (also used in tests for hot-plugging).
    pub fn apply_detected_outputs(&mut self, list: Vec<AudioOutputFormat>) {
        if list.is_empty() {
            return;
        }
        let (detected, resolved, note) = self.profiles.resolve_outputs(&list);
        self.outputs = list;
        self.detected_topology = detected;
        self.setup = resolved;
        self.status_line = note;
        self.player.apply_setup(&self.setup);
        self.profiles.play_through(&self.setup);
    }

    /// Safe knock amplitude capped at ambient sound level.
    #[must_use]
    pub fn knock_gain(&self) -> f32 {
        self.ambient_sound_level.clamp(0.05, 0.65)
    }

    /// Whether acoustic knocks are allowed right now (`Err(reason)` when blocked).
    pub fn can_knock(&self) -> Result<(), &'static str> {
        if self.live_show_active {
            return Err("Audio calibration pauses while a live show is running.");
        }
        if self.quiet_hours_active {
            return Err("Quiet hours are active: speaker knocks wait until morning.");
        }
        if self.setup.speakers.is_empty() {
            return Err("No speakers detected on this output.");
        }
        Ok(())
    }

    /// Starts guided knock calibration from the first speaker.
    pub fn start_calibration(&mut self) {
        if self.can_knock().is_err() {
            return;
        }
        self.phase = CalibrationPhase::Knocking { step: 0 };
        self.knock_step(0);
    }

    fn knock_step(&self, step: usize) {
        if let Some(sp) = self.setup.speakers.get(step) {
            self.player
                .play_knock(sp.channel_index, self.knock_gain(), &self.setup);
        }
    }

    /// Assigns the currently knocking speaker to `(label, angle_deg)` and advances.
    pub fn assign_current_place(&mut self, angle_deg: f64) {
        let CalibrationPhase::Knocking { step } = self.phase else {
            return;
        };
        if let Some(sp) = self.setup.speakers.get_mut(step) {
            sp.angle_deg = angle_deg;
            sp.omitted = false;
            sp.heard = Some(true);
        }
        self.advance_after(step);
    }

    /// Marks the currently knocking speaker as unheard ("I heard nothing") and omits it.
    pub fn mark_current_unheard(&mut self) {
        let CalibrationPhase::Knocking { step } = self.phase else {
            return;
        };
        if let Some(sp) = self.setup.speakers.get_mut(step) {
            sp.omitted = true;
            sp.heard = Some(false);
        }
        self.advance_after(step);
    }

    fn advance_after(&mut self, step: usize) {
        let next = step + 1;
        if next < self.setup.speakers.len() {
            self.phase = CalibrationPhase::Knocking { step: next };
            self.knock_step(next);
        } else {
            self.phase = CalibrationPhase::BellCheck;
            self.player.play_bell_walk(&self.setup, self.knock_gain());
        }
    }

    /// Confirms (`true`) or repeats (`false`) after the room bell walk.
    pub fn finish_bell_check(&mut self, confirmed: bool) {
        if confirmed {
            self.setup.calibrated = true;
            self.phase = CalibrationPhase::Idle;
            self.save_setup();
        } else {
            self.start_calibration();
        }
    }

    /// Saves current speaker configuration to per-computer profiles.
    pub fn save_setup(&mut self) {
        self.player.apply_setup(&self.setup);
        lumap_core::room_sound::set_active_speaker_setup(Some(self.setup.clone()));
        self.profiles.upsert(self.setup.clone());
        self.profiles.save();
    }
}

/// Renders the Speakers setup section inside Settings.
pub fn speakers_section(
    ui: &mut egui::Ui,
    state: &PanelState,
    _settings: &Settings,
    _actions: &mut Actions,
) {
    let key = egui::Id::NULL.with("lumap-speakers-card-state");
    let handle: Arc<Mutex<SpeakersCardState>> = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(key, || Arc::new(Mutex::new(SpeakersCardState::default())))
            .clone()
    });
    let mut guard = handle.lock().unwrap_or_else(PoisonError::into_inner);
    guard.live_show_active = state.live_show_active;
    guard.quiet_hours_active = state.quiet_hours_active;
    guard.ambient_sound_level = state.ambient_sound_level;
    guard.ensure_probed(ui.ctx());
    // Sync once if Walk the Room (or Undo) changed the active speaker setup outside Settings.
    if let Some(active) = lumap_core::room_sound::active_speaker_setup() {
        if active != guard.setup {
            guard.profiles = SpeakerProfiles::load();
            guard.setup = active;
        }
    }
    guard.poll_probe();
    speakers_card_ui(ui, &mut guard);
}

/// Draws the complete Speakers card UI against `st`.
pub fn speakers_card_ui(ui: &mut egui::Ui, st: &mut SpeakersCardState) {
    crate::theme::section_header(ui, "Speakers");

    let tone = match st.setup.topology {
        SpeakerTopology::Mono => crate::theme::WARNING,
        SpeakerTopology::Stereo => crate::theme::INFO,
        _ => crate::theme::SIGNAL,
    };
    crate::theme::notice(ui, st.setup.topology.honesty_notice(), tone);

    if st.setup.is_plain_stereo() {
        ui.label(
            RichText::new("Two speakers found -- set as left and right of the wall.")
                .weak()
                .small(),
        );
    }
    if let Some(status) = &st.status_line {
        ui.label(RichText::new(status).color(crate::theme::WARNING).small());
    }

    ui.add_space(4.0);
    paint_room_diagram(ui, &st.setup, st.phase);
    ui.add_space(4.0);

    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        let mut topo = st.setup.topology;
        egui::ComboBox::from_label("Speaker layout")
            .selected_text(topo.label())
            .show_ui(ui, |ui| {
                for cand in SpeakerTopology::ALL {
                    ui.selectable_value(&mut topo, cand, cand.label());
                }
            })
            .response
            .on_hover_text("Choose Mono, Stereo, or 4.0 / 5.1 / 7.1 surround channel layout");
        if topo != st.setup.topology {
            let devices: Vec<String> = st.outputs.iter().map(|o| o.name.clone()).collect();
            let (resolved, _) = st.profiles.resolve(&devices, topo);
            st.setup = resolved;
            st.status_line = None;
            st.phase = CalibrationPhase::Idle;
            changed = true;
        }
        if ui
            .add(egui::Button::new("Refresh outputs").min_size(egui::vec2(104.0, 24.0)))
            .on_hover_text("Check connected Windows audio outputs again")
            .clicked()
        {
            st.refresh_async(ui.ctx());
        }
    });

    ui.horizontal_wrapped(|ui| {
        let mut wall = st.setup.wall_anchor;
        egui::ComboBox::from_label("Speakers face")
            .selected_text(wall.label())
            .show_ui(ui, |ui| {
                for w in RoomWall::ALL {
                    ui.selectable_value(&mut wall, w, w.label());
                }
            })
            .response
            .on_hover_text("Rotate speaker panning when speakers sit beside a side or back wall");
        if wall != st.setup.wall_anchor {
            st.setup.wall_anchor = wall;
            changed = true;
        }
        if crate::theme::toggle(ui, &mut st.setup.flip_lr, "Swap left and right")
            .on_hover_text("Flip left and right channels if speakers sit opposite the screen")
            .changed()
        {
            changed = true;
        }
    });

    let is_surround = st.setup.topology.pcm_channels() > 2;
    let songs_r = ui
        .add_enabled(
            is_surround,
            crate::theme::Switch::toggle(st.setup.songs_all_round, "Songs all round"),
        )
        .on_hover_text("Send front-stereo songs to surround speakers 6 dB down and 15 ms later")
        .on_disabled_hover_text(
            "Connect a surround (4.0, 5.1, or 7.1) system to spread stereo songs around the room.",
        );
    if songs_r.clicked() {
        st.setup.songs_all_round = !st.setup.songs_all_round;
        changed = true;
    }

    ui.add_space(4.0);
    calibration_controls(ui, st, &mut changed);
    ui.add_space(4.0);
    per_speaker_rows(ui, st, &mut changed);

    if changed {
        st.save_setup();
    }
}

fn calibration_controls(ui: &mut egui::Ui, st: &mut SpeakersCardState, changed: &mut bool) {
    let knock_check = st.can_knock();
    let knock_reason = knock_check.err().unwrap_or("");
    match st.phase {
        CalibrationPhase::Idle => {
            if ui
                .add_enabled(
                    knock_check.is_ok(),
                    egui::Button::new("Find my speakers").min_size(egui::vec2(130.0, 24.0)),
                )
                .on_hover_text("Play three gentle knocks per speaker and pick where each sits")
                .on_disabled_hover_text(knock_reason)
                .clicked()
            {
                st.start_calibration();
            }
        }
        CalibrationPhase::Knocking { step } => {
            let total = st.setup.speakers.len();
            let sp_name = st
                .setup
                .speakers
                .get(step)
                .map_or("Speaker", |s| s.label.as_str())
                .to_string();
            ui.label(
                RichText::new(format!(
                    "Where did that come from? (Speaker {} of {}: {})",
                    step + 1,
                    total,
                    sp_name
                ))
                .strong(),
            );
            egui::Grid::new("lumap-speaker-clock-grid")
                .num_columns(3)
                .spacing(egui::vec2(6.0, 4.0))
                .show(ui, |ui| {
                    for (idx, &(label, angle)) in CLOCK_PLACES.iter().enumerate() {
                        if ui
                            .add(egui::Button::new(label).min_size(egui::vec2(92.0, 24.0)))
                            .on_hover_text(format!("Place {sp_name} at {label}"))
                            .clicked()
                        {
                            st.assign_current_place(angle);
                            *changed = true;
                        }
                        if idx % 3 == 2 {
                            ui.end_row();
                        }
                    }
                });
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add(egui::Button::new("I heard nothing").min_size(egui::vec2(108.0, 24.0)))
                    .on_hover_text("Omit this speaker from room panning")
                    .clicked()
                {
                    st.mark_current_unheard();
                    *changed = true;
                }
                if ui
                    .add_enabled(
                        knock_check.is_ok(),
                        egui::Button::new("Replay knock").min_size(egui::vec2(96.0, 24.0)),
                    )
                    .on_hover_text("Play the three gentle knocks again")
                    .on_disabled_hover_text(knock_reason)
                    .clicked()
                {
                    st.knock_step(step);
                }
                if ui
                    .add(egui::Button::new("Cancel setup").min_size(egui::vec2(96.0, 24.0)))
                    .on_hover_text("Stop speaker setup and keep current assignments")
                    .clicked()
                {
                    st.phase = CalibrationPhase::Idle;
                }
            });
        }
        CalibrationPhase::BellCheck => {
            ui.label(RichText::new("Did it go round you?").strong());
            ui.horizontal_wrapped(|ui| {
                if crate::theme::primary_button_wide(ui, "Yes, sounds right", 120.0)
                    .on_hover_text("Confirm the speakers swept around you cleanly and save")
                    .clicked()
                {
                    st.finish_bell_check(true);
                }
                if ui
                    .add(egui::Button::new("Do it again").min_size(egui::vec2(96.0, 24.0)))
                    .on_hover_text("Restart the three-knock calibration walk")
                    .clicked()
                {
                    st.finish_bell_check(false);
                }
            });
        }
    }
}

fn per_speaker_rows(ui: &mut egui::Ui, st: &mut SpeakersCardState, changed: &mut bool) {
    let can_knock = st.can_knock();
    let knock_reason = can_knock.err().unwrap_or("");
    let knock_gain = st.knock_gain();
    let setup_snapshot = st.setup.clone();
    for sp in &mut st.setup.speakers {
        let angle = setup_snapshot.effective_angle(sp);
        let place_text = if sp.omitted {
            "Left out"
        } else if sp.is_lfe {
            "Subwoofer (<80 Hz)"
        } else {
            nearest_clock_place(angle).0
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{} ({})", sp.label, place_text)).small());
            let knock_btn = ui
                .add_enabled(
                    can_knock.is_ok() && !sp.omitted,
                    egui::Button::new("Knock again").min_size(egui::vec2(88.0, 24.0)),
                )
                .on_hover_text(format!("Play three gentle knocks on {}", sp.label))
                .on_disabled_hover_text(if sp.omitted {
                    "Speaker is left out; turn Leave it out off to test it."
                } else {
                    knock_reason
                });
            let knock_r = crate::theme::named(knock_btn, &format!("Knock again {}", sp.label));
            if knock_r.clicked() {
                st.player
                    .play_knock(sp.channel_index, knock_gain, &setup_snapshot);
            }

            let slider = ui
                .add(
                    egui::Slider::new(&mut sp.level, 0.0..=1.5)
                        .fixed_decimals(2)
                        .show_value(false),
                )
                .on_hover_text(format!("Trim level for {}", sp.label));
            let slider_r = crate::theme::named(slider, &format!("Level {}", sp.label));
            if slider_r.changed() {
                *changed = true;
            }

            let omit_sw = ui
                .add(crate::theme::Switch::toggle(sp.omitted, "Leave it out"))
                .on_hover_text(format!("Exclude {} from room audio", sp.label));
            let omit_r = crate::theme::named(omit_sw, &format!("Leave out {}", sp.label));
            if omit_r.clicked() {
                sp.omitted = !sp.omitted;
                *changed = true;
            }
        });
    }
}

fn paint_room_diagram(ui: &mut egui::Ui, setup: &SpeakerSetup, phase: CalibrationPhase) {
    let w = ui.available_width().clamp(220.0, 380.0);
    let (resp, p) = ui.allocate_painter(egui::vec2(w, 150.0), egui::Sense::hover());
    let rect = resp.rect;
    p.rect_filled(rect, 8.0, crate::theme::INK);
    p.rect_stroke(
        rect,
        8.0,
        Stroke::new(1.0, crate::theme::LINE),
        egui::StrokeKind::Inside,
    );

    // Mapped wall bar at the top.
    let wall_l = Pos2::new(rect.left() + 36.0, rect.top() + 14.0);
    let wall_r = Pos2::new(rect.right() - 36.0, rect.top() + 14.0);
    p.line_segment([wall_l, wall_r], Stroke::new(3.0, crate::theme::SIGNAL));
    p.text(
        Pos2::new(rect.center().x, rect.top() + 24.0),
        egui::Align2::CENTER_TOP,
        "Wall",
        egui::FontId::proportional(10.0),
        crate::theme::MUTED,
    );

    // Seat in the middle facing the wall.
    let center = Pos2::new(rect.center().x, rect.center().y + 8.0);
    p.circle_stroke(center, 11.0, Stroke::new(1.5, crate::theme::MUTED));
    p.text(
        center,
        egui::Align2::CENTER_CENTER,
        "Seat",
        egui::FontId::proportional(9.5),
        crate::theme::TEXT,
    );

    let rx = (rect.width() * 0.36).max(40.0);
    let ry = (rect.height() * 0.34).max(32.0);
    for (idx, sp) in setup.speakers.iter().enumerate() {
        let active_knock = matches!(phase, CalibrationPhase::Knocking { step } if step == idx);
        let pos = if sp.is_lfe {
            Pos2::new(center.x + rx * 0.52, center.y - ry * 0.72)
        } else {
            let rad = setup.effective_angle(sp).to_radians() as f32;
            Pos2::new(center.x + rad.sin() * rx, center.y - rad.cos() * ry)
        };
        let fill = if active_knock {
            crate::theme::LIVE
        } else if sp.omitted {
            crate::theme::RAISED
        } else if sp.is_lfe {
            crate::theme::INFO
        } else {
            crate::theme::SIGNAL
        };
        let text_col = if sp.omitted {
            crate::theme::MUTED
        } else if active_knock {
            Color32::WHITE
        } else {
            crate::theme::INK
        };
        p.circle_filled(pos, 11.0, fill);
        p.text(
            pos,
            egui::Align2::CENTER_CENTER,
            &sp.id,
            egui::FontId::proportional(9.0),
            text_col,
        );
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::speakers_start::alone;
    use super::*;
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    use egui_kittest::Harness;

    fn audit_controls(h: &Harness<'static, Arc<Mutex<SpeakersCardState>>>) -> Vec<String> {
        let interactive = [
            Role::Button,
            Role::CheckBox,
            Role::ComboBox,
            Role::Slider,
            Role::Switch,
        ];
        let mut names = std::collections::BTreeSet::new();
        let mut issues = Vec::new();
        for node in h
            .query_all(egui_kittest::kittest::by())
            .filter(|n| interactive.contains(&n.accesskit_node().role()))
        {
            let ak = node.accesskit_node();
            let label = ak.label().unwrap_or_default().trim().to_string();
            if label.is_empty() {
                issues.push(format!("unnamed {:?}", ak.role()));
            } else if !names.insert(label.clone()) {
                issues.push(format!("duplicate name {label:?}"));
            }
            let r = node.rect();
            if r.width() < 18.0 || r.height() < 18.0 {
                issues.push(format!(
                    "small target {label:?}: {}x{}",
                    r.width(),
                    r.height()
                ));
            }
        }
        issues
    }

    fn stereo_pair_app(
        player: Arc<dyn SpeakerTestPlayer>,
    ) -> Harness<'static, Arc<Mutex<SpeakersCardState>>> {
        let st = Arc::new(Mutex::new(SpeakersCardState::with_player(
            player,
            SpeakerProfiles::default(),
        )));
        let mut applied = false;
        let mut h = Harness::builder()
            .with_size(egui::vec2(460.0, 620.0))
            .build_ui_state(
                move |ui, st: &mut Arc<Mutex<SpeakersCardState>>| {
                    if !applied {
                        crate::theme::apply(ui.ctx());
                        applied = true;
                    }
                    let mut guard = st.lock().unwrap();
                    egui::ScrollArea::vertical().show(ui, |ui| speakers_card_ui(ui, &mut guard));
                },
                st,
            );
        h.run_steps(2);
        h
    }

    #[test]
    fn speakers_card_passes_machine_audit_for_stereo_and_51_calibration() {
        let _alone = alone();
        let player = Arc::new(FakeSpeakerPlayer::default());
        let mut h = stereo_pair_app(player.clone());

        // Stereo default passes full control audit with no duplicate names or tiny targets.
        let issues = audit_controls(&h);
        assert!(issues.is_empty(), "{issues:?}");
        assert!(h
            .query_by_label("Two speakers found -- set as left and right of the wall.")
            .is_some());

        // Switch to 5.1 surround and run guided knock calibration with keyboard-named places.
        h.state()
            .lock()
            .unwrap()
            .apply_detected_outputs(vec![AudioOutputFormat {
                name: "AVR HDMI".into(),
                channels: 6,
                channel_mask: 0x003F,
                sample_rate: 48_000,
                is_default: true,
            }]);
        h.run_steps(2);
        let issues_51 = audit_controls(&h);
        assert!(issues_51.is_empty(), "{issues_51:?}");

        h.get_by_label("Find my speakers").click();
        h.run_steps(2);
        assert!(h.query_by_label("Front left").is_some());
        assert!(h.query_by_label("Behind").is_some());
        let issues_cal = audit_controls(&h);
        assert!(issues_cal.is_empty(), "{issues_cal:?}");

        // Place all 6 slots (FL, FR, C, LFE, BL, BR) and confirm the bell walk.
        for place in [
            "Front left",
            "Front right",
            "Front",
            "Front",
            "Back left",
            "Back right",
        ] {
            h.get_by_label(place).click();
            h.run_steps(2);
        }
        assert!(h.query_by_label("Did it go round you?").is_some());
        h.get_by_label("Yes, sounds right").click();
        h.run_steps(2);
        assert!(h.state().lock().unwrap().setup.calibrated);
        assert_eq!(player.knocks.lock().unwrap().len(), 6);
        assert_eq!(player.bell_walks.lock().unwrap().len(), 1);
    }

    #[test]
    fn unplugging_second_output_falls_back_and_restores_when_back() {
        let _alone = alone();
        let mut profiles = SpeakerProfiles::default();
        let mut combo = SpeakerSetup::from_topology_and_devices(
            SpeakerTopology::Surround51,
            &["HDMI AVR".into(), "Bluetooth Orb".into()],
        );
        combo.calibrated = true;
        profiles.upsert(combo.clone());

        let player = Arc::new(FakeSpeakerPlayer::default());
        let mut st = SpeakersCardState::with_player(player, profiles);
        st.apply_detected_outputs(vec![AudioOutputFormat {
            name: "HDMI AVR".into(),
            channels: 2,
            channel_mask: 0x0003,
            sample_rate: 48_000,
            is_default: true,
        }]);
        assert!(st
            .status_line
            .as_ref()
            .is_some_and(|s| s.contains("Bluetooth Orb")));
        assert_eq!(st.setup.topology, SpeakerTopology::Stereo);

        st.apply_detected_outputs(vec![
            AudioOutputFormat {
                name: "HDMI AVR".into(),
                channels: 6,
                channel_mask: 0x003F,
                sample_rate: 48_000,
                is_default: true,
            },
            AudioOutputFormat {
                name: "Bluetooth Orb".into(),
                channels: 1,
                channel_mask: 0x0004,
                sample_rate: 48_000,
                is_default: false,
            },
        ]);
        assert!(st.status_line.is_none());
        assert_eq!(st.setup, combo);
    }

    #[test]
    fn quiet_hours_and_live_show_block_knocks_and_cap_volume() {
        let player = Arc::new(FakeSpeakerPlayer::default());
        let mut st = SpeakersCardState::with_player(player.clone(), SpeakerProfiles::default());
        st.ambient_sound_level = 0.25;
        assert!((st.knock_gain() - 0.25).abs() < 1e-6);
        st.live_show_active = true;
        assert!(st.can_knock().is_err());
        st.live_show_active = false;
        st.quiet_hours_active = true;
        assert!(st.can_knock().is_err());
        st.quiet_hours_active = false;
        st.start_calibration();
        assert!((player.knocks.lock().unwrap()[0].1 - 0.25).abs() < 1e-6);
    }
}
