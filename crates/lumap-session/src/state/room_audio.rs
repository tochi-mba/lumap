//! Unified spatial room audio hub (`room_audio`): ensures every piece, clock, timer, widget,
//! memory pin, wall button, radial menu, grab-and-snap cue, notification, and gyro beam emits
//! sound from its physical wall position across stereo and surround outputs.

use super::ambient::NightPhase;
use super::Editor;
use lumap_core::geom::Vec2;
use lumap_core::piece_audio::{
    AudioGateState, PieceAudioConfig, PieceAudioScheduler, PieceSoundEvent,
};
use lumap_core::project::{Project, SourceKind, WidgetKind};
use lumap_core::quiet::RoomKind;
use lumap_core::room_clock::Reading;
use lumap_core::room_sound::{place_on_wall, Place};
use lumap_core::spatial_grab::SpatialSoundEvent;
use lumap_sources::audio::feed::{Fed, PcmFeed};
use lumap_sources::audio::mixer::{MixedAudioOut, PcmClip, BLOCK_FRAMES, CHANNELS, SAMPLE_RATE};
use lumap_sources::audio::player::Voice;
use lumap_sources::audio::spatial_sfx::{
    resolve_grab_event_clip, resolve_piece_event_clip, EffectiveAudioEnv, GyroAudioInput,
    GyroAudioSynth,
};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

const CHIME_PULSE_SECS: f64 = 0.55;
const CHIME_PULSE_RGB: [u8; 3] = [255, 214, 148];

/// Built-in soundboard one-shot storytelling/tabletop SFX (`id`, `label`).
pub const SOUNDBOARD_SFX: [(&str, &str); 5] = [
    ("door_knock", "Door Knock"),
    ("bell", "Bell"),
    ("thunder", "Thunder"),
    ("sparkle", "Sparkle"),
    ("chime", "Chime"),
];

/// Runtime parameters passed to [`Editor::sync_soundboard_voices`].
#[derive(Debug, Clone)]
pub struct SoundboardVoiceSpec {
    /// Unique wall loop instance id.
    pub id: String,
    /// Loop clip id (`"rain"`, `"fireplace"`, ..., or custom path).
    pub clip_id: String,
    /// Rendered 48 kHz stereo loop clip.
    pub clip: PcmClip,
    /// Target mapped surface id.
    pub surface_id: String,
    /// Normalized `[u, v]` coordinate inside the surface.
    pub uv: [f64; 2],
    /// Normalized room depth (`0.0` near .. `1.0` far).
    pub depth: f64,
    /// Per-loop linear volume (`0.0..=1.0`).
    pub volume: f32,
    /// Whether this loop is muted.
    pub muted: bool,
}

fn next_noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x.max(1);
    ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
}

/// Synthesizes a 48 kHz stereo one-shot [`PcmClip`] for a built-in SFX id.
#[must_use]
pub fn synthesize_soundboard_sfx(clip_id: &str) -> PcmClip {
    let key = clip_id.trim().to_ascii_lowercase();
    let sr = SAMPLE_RATE as f32;
    let dur = match key.as_str() {
        "door_knock" => 0.45,
        "bell" => 0.75,
        "thunder" => 1.1,
        "sparkle" => 0.55,
        _ => 0.65,
    };
    let frames = ((dur * sr).round() as usize).max(64);
    let mut samples = Vec::with_capacity(frames * CHANNELS);
    let (mut seed, mut lp) = (0x9e37_79b9_u32, 0.0_f32);
    for i in 0..frames {
        let t = i as f32 / sr;
        let edge = (i as f32 / 120.0).min(1.0) * ((frames - i) as f32 / 360.0).min(1.0);
        let s = match key.as_str() {
            "door_knock" => (TAU * 165.0 * (t % 0.14)).sin() * (-28.0 * (t % 0.14)).exp() * 0.45,
            "bell" => {
                ((TAU * 660.0 * t).sin() * 0.6 + (TAU * 1320.0 * t).sin() * 0.3)
                    * (-3.8 * t).exp()
                    * 0.42
            }
            "thunder" => {
                lp += 0.035 * (next_noise(&mut seed) - lp);
                lp * (-2.2 * t).exp() * 0.85
            }
            "sparkle" => (TAU * (784.0 + 784.0 * (t / dur)) * t).sin() * (-5.0 * t).exp() * 0.35,
            _ => (TAU * 523.25 * t).sin() * (-4.0 * t).exp() * 0.38,
        };
        let v = (s * edge).clamp(-0.95, 0.95);
        samples.push(v);
        samples.push(v);
    }
    PcmClip {
        samples: Arc::new(samples),
    }
}

/// The built-in one-shot for `clip_id`, or `None` when it is not one of [`SOUNDBOARD_SFX`]. A
/// phone names a sound by id, never by file, so nothing a phone sends is opened from disk.
fn resolve_soundboard_sfx_clip(clip_id: &str) -> Option<PcmClip> {
    let key = clip_id.trim().to_ascii_lowercase();
    SOUNDBOARD_SFX
        .iter()
        .any(|(id, _)| *id == key)
        .then(|| synthesize_soundboard_sfx(&key))
}

struct SoundboardVoiceHandle {
    clip_id: String,
    voice: Box<dyn Voice>,
}

/// Kind of editor preview sound requested for a piece's audio inspector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PiecePreviewKind {
    /// Preview a single second-hand tick.
    Tick,
    /// Preview a minute-hand detent.
    Minute,
    /// Preview a bell chime.
    Chime,
}

#[derive(Debug, Clone)]
struct ChimeFlash {
    surface_id: String,
    expires_at: f64,
}

struct GyroStreamFeed {
    pending: Arc<Mutex<Vec<f32>>>,
    ended: Arc<AtomicBool>,
}

impl PcmFeed for GyroStreamFeed {
    fn read(&mut self, out: &mut [f32]) -> Fed {
        let frames_cap = out.len() / CHANNELS;
        let Ok(mut guard) = self.pending.lock() else {
            return Fed {
                frames: 0,
                ended: self.ended.load(Ordering::Relaxed),
            };
        };
        if guard.is_empty() {
            if self.ended.load(Ordering::Relaxed) {
                return Fed {
                    frames: 0,
                    ended: true,
                };
            }
            out.fill(0.0);
            return Fed {
                frames: frames_cap,
                ended: false,
            };
        }
        let n = (frames_cap * CHANNELS).min(guard.len());
        out[..n].copy_from_slice(&guard[..n]);
        guard.drain(..n);
        if n < out.len() {
            out[n..].fill(0.0);
        }
        Fed {
            frames: frames_cap,
            ended: false,
        }
    }
}

impl Drop for GyroVoiceHandle {
    fn drop(&mut self) {
        self.ended.store(true, Ordering::Relaxed);
    }
}

struct GyroVoiceHandle {
    synth: GyroAudioSynth,
    pending: Arc<Mutex<Vec<f32>>>,
    ended: Arc<AtomicBool>,
    voice: Box<dyn Voice>,
}

struct RoomAudioRuntime {
    mixed: Option<Arc<MixedAudioOut>>,
    piece_schedulers: HashMap<String, PieceAudioScheduler>,
    timer_run_secs: HashMap<String, (u32, f64)>,
    fired_pins: HashMap<String, u64>,
    chime_flashes: Vec<ChimeFlash>,
    gyro_voice: Option<GyroVoiceHandle>,
    soundboard_voices: HashMap<String, SoundboardVoiceHandle>,
    /// What `soundboard_voices` were last set from (see `room_loops.rs`).
    loops_synced_to: Option<loops::WallLoopsKey>,
    /// The custom loop sounds decoding and decoded (see `room_loops.rs`).
    loop_decodes: loops::LoopDecodes,
    last_gyro_pos: Option<[f64; 2]>,
    last_gyro_wall: Option<String>,
    now_s: f64,
}

impl Default for RoomAudioRuntime {
    fn default() -> Self {
        Self {
            mixed: None,
            piece_schedulers: HashMap::new(),
            timer_run_secs: HashMap::new(),
            fired_pins: HashMap::new(),
            chime_flashes: Vec::new(),
            gyro_voice: None,
            soundboard_voices: HashMap::new(),
            loops_synced_to: None,
            loop_decodes: loops::LoopDecodes::default(),
            last_gyro_pos: None,
            last_gyro_wall: None,
            now_s: 0.0,
        }
    }
}

fn audio_store() -> &'static Mutex<HashMap<u64, RoomAudioRuntime>> {
    static STORE: OnceLock<Mutex<HashMap<u64, RoomAudioRuntime>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn with_audio_rt<R>(session_id: u64, f: impl FnOnce(&RoomAudioRuntime) -> R) -> R {
    let Ok(guard) = audio_store().lock() else {
        return f(&RoomAudioRuntime::default());
    };
    match guard.get(&session_id) {
        Some(rt) => f(rt),
        None => f(&RoomAudioRuntime::default()),
    }
}

fn with_audio_rt_mut<R>(session_id: u64, f: impl FnOnce(&mut RoomAudioRuntime) -> R) -> R {
    let Ok(mut guard) = audio_store().lock() else {
        let mut fallback = RoomAudioRuntime::default();
        return f(&mut fallback);
    };
    let rt = guard.entry(session_id).or_default();
    f(rt)
}

fn surface_bounds_x(project: &Project, surface_id: &str) -> Option<(String, [f64; 2])> {
    let surf = project.surface(surface_id)?;
    let pts: Vec<Vec2> = surf.warp.points();
    if pts.is_empty() {
        return Some((surf.output.clone(), [0.0, 1.0]));
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    for pt in pts {
        if pt.x.is_finite() {
            min_x = min_x.min(pt.x);
            max_x = max_x.max(pt.x);
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() {
        return Some((surf.output.clone(), [0.0, 1.0]));
    }
    Some((
        surf.output.clone(),
        [min_x.clamp(0.0, 1.0), max_x.clamp(0.0, 1.0)],
    ))
}

/// Maps local `[0..1]` x within `output_id` onto whole-room `[0..1]` horizontal span across enabled outputs.
#[must_use]
pub fn room_x_across_outputs(project: &Project, output_id: Option<&str>, x_in_output: f64) -> f64 {
    let x = if x_in_output.is_finite() {
        x_in_output.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let mut enabled: Vec<&lumap_core::project::Output> =
        project.outputs.iter().filter(|o| o.enabled).collect();
    if enabled.len() <= 1 {
        return x;
    }
    enabled.sort_by(|a, b| {
        a.placement
            .as_ref()
            .map_or(0, |p| p.x)
            .cmp(&b.placement.as_ref().map_or(0, |p| p.x))
            .then_with(|| a.id.cmp(&b.id))
    });
    let total = enabled.len() as f64;
    let Some(id) = output_id else {
        return x;
    };
    let Some(idx) = enabled.iter().position(|o| o.id == id) else {
        return x;
    };
    ((idx as f64) + x) / total
}

struct ActivePieceAudio {
    id: String,
    surface: String,
    uv: Option<[f64; 2]>,
    cfg: PieceAudioConfig,
    timer: Option<(bool, u32, u32, u32)>,
}

type QueuedAudioClip = (String, Option<[f64; 2]>, PcmClip, f32, bool);

fn step_pieces_into_rt(
    rt: &mut RoomAudioRuntime,
    pieces: &[ActivePieceAudio],
    now_s: f64,
    reading: &Reading,
    gate: AudioGateState,
    queued_clips: &mut Vec<QueuedAudioClip>,
) {
    let dt_s = if rt.now_s > 0.0 && now_s > rt.now_s {
        (now_s - rt.now_s).min(5.0)
    } else {
        0.0
    };
    rt.now_s = now_s;
    rt.chime_flashes.retain(|f| f.expires_at > now_s);
    for piece in pieces {
        let mut events = rt
            .piece_schedulers
            .entry(piece.id.clone())
            .or_default()
            .step_clock(now_s, reading, &piece.cfg, &gate);
        if let Some((paused, reset_seq, work_s, rest_s)) = piece.timer {
            let (prev_reset, run_s) = rt
                .timer_run_secs
                .entry(piece.id.clone())
                .or_insert((reset_seq, 0.0));
            if *prev_reset != reset_seq {
                *prev_reset = reset_seq;
                *run_s = 0.0;
            }
            if !paused {
                *run_s += dt_s;
            }
            let pomo =
                lumap_sources::widget::pomodoro(f64::from(work_s), f64::from(rest_s), *run_s);
            let block_total = if pomo.focus { work_s } else { rest_s };
            let rem = pomo.remaining.ceil().max(0.0) as u32;
            events.extend(
                rt.piece_schedulers
                    .entry(piece.id.clone())
                    .or_default()
                    .step_timer(
                        rem,
                        !paused,
                        !pomo.focus,
                        block_total,
                        &piece.cfg,
                        reading.hour,
                        &gate,
                    ),
            );
        }
        for ev in events {
            if let PieceSoundEvent::ChimeStrike {
                trigger_visual_pulse: true,
                ..
            } = ev
            {
                rt.chime_flashes.push(ChimeFlash {
                    surface_id: piece.surface.clone(),
                    expires_at: now_s + CHIME_PULSE_SECS,
                });
            }
            let clip = resolve_piece_event_clip(None, &piece.cfg, &ev);
            let vol = piece.cfg.effective_gain(reading.hour, &gate);
            if vol > 1e-4 {
                queued_clips.push((
                    piece.surface.clone(),
                    piece.uv,
                    clip,
                    vol,
                    piece.cfg.mute_in_focus,
                ));
            }
        }
    }
}

impl Editor {
    /// Computes room-wide horizontal coordinate (`0.0` left wall .. `1.0` right wall) for
    /// `output_id` and `x_in_output`.
    #[must_use]
    pub fn room_x_for_output_x(&self, output_id: Option<&str>, x_in_output: f64) -> f64 {
        room_x_across_outputs(&self.project, output_id, x_in_output)
    }

    /// Computes room-wide horizontal coordinate (`0.0..=1.0`) for `surface_id` (optionally a
    /// `local_uv` offset inside that surface).
    #[must_use]
    pub fn room_x_for_surface(&self, surface_id: &str, local_uv: Option<[f64; 2]>) -> f64 {
        let Some((output_id, [x0, x1])) = surface_bounds_x(&self.project, surface_id) else {
            return 0.5;
        };
        let u = local_uv
            .map(|uv| uv[0])
            .filter(|v| v.is_finite())
            .unwrap_or(0.5)
            .clamp(0.0, 1.0);
        let x_out = x0 + (x1 - x0) * u;
        room_x_across_outputs(&self.project, Some(&output_id), x_out)
    }

    /// Resolves `(Place, gain, lowpass_hz)` for a wall surface / item coordinate and `depth`.
    #[must_use]
    pub fn surface_place(
        &self,
        surface_id: Option<&str>,
        local_uv: Option<[f64; 2]>,
        depth: f64,
    ) -> (Place, f64, f64) {
        let room_x = surface_id
            .filter(|s| !s.is_empty())
            .map_or(0.5, |sid| self.room_x_for_surface(sid, local_uv));
        place_on_wall(room_x, depth, false)
    }

    /// Live room audio environment governing wind-down attenuation, sleep blackout, Focus, and
    /// live Cue-show muting.
    #[must_use]
    pub fn effective_audio_env(&self) -> EffectiveAudioEnv {
        let night = self.night_status();
        let show_running =
            !self.wall_can_be_borrowed() || self.project.game.enabled || self.builtin_game_active();
        EffectiveAudioEnv {
            wind_down_active: night.active,
            room_asleep: night.phase == NightPhase::Asleep || self.project.blackout,
            focus_active: self.focus_should_mute_chimes(),
            show_running,
        }
    }

    fn audio_gate_state(&self) -> AudioGateState {
        let env = self.effective_audio_env();
        AudioGateState {
            wind_down_active: env.wind_down_active,
            room_asleep: env.room_asleep,
            focus_active: env.focus_active,
            show_running: env.show_running,
        }
    }

    /// Plays `clip` through [`MixedAudioOut`] spatially placed at `surface_id` + `local_uv`,
    /// quiet hours or not ([`Self::play_surface_clip`] asks them first).
    pub(super) fn play_surface_clip_anyway(
        &mut self,
        surface_id: Option<&str>,
        local_uv: Option<[f64; 2]>,
        clip: &PcmClip,
        base_gain: f32,
        depth: f64,
        mute_in_focus: bool,
    ) -> bool {
        let env = self.effective_audio_env();
        let env_scale = env.room_gain_scale(mute_in_focus);
        let master = if self.project.ambient.sound {
            (self.project.ambient.sound_level as f32).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (place, dist_gain, lp_hz) = self.surface_place(surface_id, local_uv, depth);
        let total_gain =
            (base_gain.clamp(0.0, 1.0) * env_scale * master * dist_gain as f32).clamp(0.0, 1.0);
        if total_gain <= 1e-4 {
            return false;
        }
        with_audio_rt_mut(self.session_id, |rt| {
            let mixed = rt
                .mixed
                .get_or_insert_with(|| Arc::new(MixedAudioOut::open_system()));
            if !mixed.available() {
                return false;
            }
            mixed.play_placed_clip_filtered(clip, place, total_gain, lp_hz) > 0
        })
    }

    /// Plays a grab/menu/wall-button UI sound effect anchored at `surface_id` + `local_uv`.
    pub fn play_widget_event_sfx(
        &mut self,
        surface_id: Option<&str>,
        local_uv: Option<[f64; 2]>,
        event: SpatialSoundEvent,
    ) -> bool {
        if !self.spatial_menu_config().sound_cues
            && matches!(
                event,
                SpatialSoundEvent::MenuOpen
                    | SpatialSoundEvent::MenuHover
                    | SpatialSoundEvent::DwellTick
                    | SpatialSoundEvent::MenuSelect
            )
        {
            return false;
        }
        let grab_cfg = self.grab_config();
        let clip = resolve_grab_event_clip(None, &grab_cfg, event);
        self.play_surface_clip(
            surface_id,
            local_uv,
            &clip,
            grab_cfg.sound_volume,
            0.0,
            true,
        )
    }

    /// Previews one piece tick/minute/chime in the inspector from that piece's wall position.
    pub fn preview_piece_audio(
        &mut self,
        surface_id: Option<&str>,
        cfg: &PieceAudioConfig,
        preview: PiecePreviewKind,
    ) -> bool {
        let ev = match preview {
            PiecePreviewKind::Tick => PieceSoundEvent::SecondTick { tock: false },
            PiecePreviewKind::Minute => PieceSoundEvent::MinuteDetent,
            PiecePreviewKind::Chime => PieceSoundEvent::ChimeStrike {
                bell: cfg.bell_style,
                toll_index: 1,
                total_tolls: 1,
                trigger_visual_pulse: cfg.visual_pulse_on_chime,
            },
        };
        let clip = resolve_piece_event_clip(None, cfg, &ev);
        let (place, _, lp) = self.surface_place(surface_id, None, 0.0);
        with_audio_rt_mut(self.session_id, |rt| {
            let mixed = rt
                .mixed
                .get_or_insert_with(|| Arc::new(MixedAudioOut::open_system()));
            if !mixed.available() {
                return false;
            }
            mixed.play_placed_clip_filtered(&clip, place, cfg.volume.clamp(0.0, 1.0), lp) > 0
        })
    }

    /// Previews a grab sound or L -> R gyro spatial sweep immediately from the Room Mode editor.
    pub fn preview_spatial_sfx(&mut self, clip: &PcmClip, place: Option<Place>) -> bool {
        let target = place.unwrap_or_else(Place::center);
        with_audio_rt_mut(self.session_id, |rt| {
            let mixed = rt
                .mixed
                .get_or_insert_with(|| Arc::new(MixedAudioOut::open_system()));
            if !mixed.available() {
                return false;
            }
            mixed.play_placed_clip(clip, target, self.grab_config().sound_volume) > 0
        })
    }

    /// Advances all per-piece [`PieceAudioScheduler`] clocks, timer/Pomodoro widgets, and due
    /// countdown memory pins from `reading`, playing each event at its wall position.
    pub fn tick_piece_and_widget_audio(&mut self, now_s: f64, reading: &Reading) -> usize {
        let gate = self.audio_gate_state();
        let pieces: Vec<ActivePieceAudio> = self
            .project
            .ambient
            .pieces
            .iter()
            .filter(|p| p.visible && p.audio.enabled)
            .map(|p| ActivePieceAudio {
                id: p.id.clone(),
                surface: p.surface.clone(),
                uv: p.zone.map(|z| [z.x + z.w * 0.5, z.y + z.h * 0.5]),
                cfg: p.audio.clone(),
                timer: self.project.source(&p.source).and_then(|s| match &s.kind {
                    SourceKind::Widget(w) if w.kind == WidgetKind::TimerPomodoro => {
                        let (work, rest) = w.pomodoro_seconds();
                        Some((w.paused, w.reset, work.round() as u32, rest.round() as u32))
                    }
                    _ => None,
                }),
            })
            .collect();

        let mut queued_clips: Vec<QueuedAudioClip> = Vec::new();
        with_audio_rt_mut(self.session_id, |rt| {
            step_pieces_into_rt(rt, &pieces, now_s, reading, gate, &mut queued_clips);
        });

        let mut pin_clips: Vec<QueuedAudioClip> = Vec::new();
        self.collect_due_pin_clips(now_s, &mut pin_clips);
        self.remark_on_timers_done(pin_clips.len());

        let mut played = 0;
        for (surf, uv, clip, vol, mute_in_focus) in queued_clips {
            if self.play_surface_clip(Some(&surf), uv, &clip, vol, 0.0, mute_in_focus) {
                played += 1;
            }
        }
        // A countdown somebody set rings in the quiet hours too: it was asked for.
        for (surf, uv, clip, vol, mute) in pin_clips {
            if self.play_surface_clip_anyway(Some(&surf), uv, &clip, vol, 0.0, mute) {
                played += 1;
            }
        }
        played
    }

    fn collect_due_pin_clips(&self, now_s: f64, queued_clips: &mut Vec<QueuedAudioClip>) {
        let pin_vol = self.grab_config().sound_volume.max(0.5);
        let now_unix = now_s.max(0.0) as u64;
        for pin in &self.project.memory_pins.pins {
            let Some(due) = pin.timer_due_unix else {
                continue;
            };
            if pin.dismissed || now_unix < due {
                continue;
            }
            let already = with_audio_rt(self.session_id, |rt| rt.fired_pins.get(&pin.id).copied());
            if already == Some(due) {
                continue;
            }
            with_audio_rt_mut(self.session_id, |rt| {
                rt.fired_pins.insert(pin.id.clone(), due);
            });
            let mut pin_cfg =
                PieceAudioConfig::from_preset(lumap_core::piece_audio::PieceAudioPreset::ZenBowl);
            pin_cfg.timer_cues.memory_pin_countdown_chime = true;
            let clip = resolve_piece_event_clip(
                None,
                &pin_cfg,
                &PieceSoundEvent::TimerComplete { is_break: false },
            );
            queued_clips.push((
                pin.surface_id.clone(),
                Some([f64::from(pin.anchor[0]), f64::from(pin.anchor[1])]),
                clip,
                pin_vol,
                true,
            ));
        }
    }

    /// Drives live velocity-reactive spatial audio for the aiming controller gyro beam,
    /// returning the current directional [`Place`] when audible.
    pub fn tick_gyro_audio(
        &mut self,
        _dt_s: f32,
        spot_xy: Option<[f64; 2]>,
        angular_speed: f64,
        trigger_held: bool,
        holding_grab: bool,
        boundary_crossed: bool,
        pad_index: usize,
    ) -> Option<Place> {
        let cfg = self.grab_config().gyro_audio;
        let env = self.effective_audio_env();
        let aim = spot_xy.unwrap_or([0.5, 0.5]);
        let (place, _, _) = place_on_wall(aim[0].clamp(0.0, 1.0), 0.0, false);
        let input = GyroAudioInput {
            aim_xy: aim,
            angular_speed,
            trigger_held,
            holding_grab,
            boundary_crossed,
            pad_index,
        };
        with_audio_rt_mut(self.session_id, |rt| {
            if rt.gyro_voice.is_none() {
                if cfg.style == lumap_core::spatial_grab::GyroAudioStyle::Off {
                    return false;
                }
                let pending = Arc::new(Mutex::new(Vec::new()));
                let ended = Arc::new(AtomicBool::new(false));
                let mixed = rt
                    .mixed
                    .get_or_insert_with(|| Arc::new(MixedAudioOut::open_system()));
                if !mixed.available() {
                    return false;
                }
                let feed = Box::new(GyroStreamFeed {
                    pending: Arc::clone(&pending),
                    ended: Arc::clone(&ended),
                });
                let voice = mixed.start_placed_feed(feed, place, 1.0, None);
                rt.gyro_voice = Some(GyroVoiceHandle {
                    synth: GyroAudioSynth::new(),
                    pending,
                    ended,
                    voice,
                });
            }
            let Some(handle) = &mut rt.gyro_voice else {
                return false;
            };
            let out_block = handle.synth.render_unpanned_block(&cfg, &input, &env);
            let audible = out_block.iter().any(|&s| s.abs() > 1e-6);
            let _ = handle.voice.set_place(place);
            if audible {
                if let Ok(mut buf) = handle.pending.lock() {
                    let cap = BLOCK_FRAMES * CHANNELS * 4;
                    if buf.len() < cap {
                        buf.extend_from_slice(&out_block);
                    }
                }
            }
            audible
        })
        .then_some(place)
    }

    /// Samples live controller gyro pointer state once per frame and feeds [`Self::tick_gyro_audio`].
    pub fn tick_gyro_audio_frame(&mut self, now_s: f64) -> Option<Place> {
        let cfg = self.grab_config().gyro_audio;
        let off = cfg.style == lumap_core::spatial_grab::GyroAudioStyle::Off;
        if off || self.is_silent(RoomKind::Sound) {
            return None;
        }
        let view = self.controller_pointers().into_iter().next()?;
        let holding_grab = self
            .grab_preview_state()
            .is_some_and(|p| !p.acquiring && p.target.is_some());
        let snapped_wall = self.grab_preview_state().and_then(|p| p.snapped_surface);
        let (angular_speed, boundary_crossed) = with_audio_rt_mut(self.session_id, |rt| {
            let speed = rt.last_gyro_pos.map_or(0.0, |prev| {
                let dx = view.pos[0] - prev[0];
                let dy = view.pos[1] - prev[1];
                (dx.hypot(dy) * 60.0).min(12.0)
            });
            let crossed = rt
                .last_gyro_wall
                .as_ref()
                .is_some_and(|w| snapped_wall.as_deref().is_some_and(|cur| cur != w));
            rt.last_gyro_pos = Some(view.pos);
            rt.last_gyro_wall.clone_from(&snapped_wall);
            (speed, crossed)
        });
        let _ = now_s;
        self.tick_gyro_audio(
            1.0 / 60.0,
            Some(view.pos),
            angular_speed,
            view.trigger_down,
            holding_grab,
            boundary_crossed,
            view.player_index,
        )
    }

    /// Returns active chime visual-pulse flashes `(surface_id, rgb, strength)` for wall render.
    #[must_use]
    pub fn active_chime_flashes(&self) -> Vec<(String, [u8; 3], f32)> {
        with_audio_rt(self.session_id, |rt| {
            rt.chime_flashes
                .iter()
                .filter(|f| f.expires_at > rt.now_s)
                .map(|f| {
                    let rem = ((f.expires_at - rt.now_s) / CHIME_PULSE_SECS).clamp(0.0, 1.0) as f32;
                    (f.surface_id.clone(), CHIME_PULSE_RGB, 0.22 * rem)
                })
                .collect()
        })
    }

    /// Plays a one-shot soundboard SFX (`clip_id`) anchored at `surface_id` + `uv`, honoring
    /// [`EffectiveAudioEnv`] (Focus / Asleep / Wind-down gating).
    pub fn play_soundboard_sfx(
        &mut self,
        surface_id: Option<&str>,
        uv: Option<[f64; 2]>,
        clip_id: &str,
    ) -> bool {
        let Some(clip) = resolve_soundboard_sfx_clip(clip_id) else {
            return false;
        };
        let base_gain = self.grab_config().sound_volume.max(0.55);
        let played = self.play_surface_clip(surface_id, uv, &clip, base_gain, 0.0, true);
        if played {
            if let Some(sid) = surface_id.filter(|s| !s.is_empty()) {
                with_audio_rt_mut(self.session_id, |rt| {
                    rt.chime_flashes.push(ChimeFlash {
                        surface_id: sid.to_string(),
                        expires_at: rt.now_s + CHIME_PULSE_SECS,
                    });
                });
            }
        } else {
            self.say_sound_held();
        }
        played
    }

    /// Reconciles active looping soundboard voices against placed wall loops and live audio env.
    pub fn sync_soundboard_voices(&mut self, specs: &[SoundboardVoiceSpec]) {
        let room = self.wall_loops_gain();
        let mut active_ids: HashMap<String, (&SoundboardVoiceSpec, Place, f64, f64)> =
            HashMap::new();
        for spec in specs {
            if spec.muted {
                continue;
            }
            let (place, dist_gain, lp_hz) =
                self.surface_place(Some(&spec.surface_id), Some(spec.uv), spec.depth);
            let gain =
                f64::from((spec.volume.clamp(0.0, 1.0) * room * dist_gain as f32).clamp(0.0, 1.0));
            active_ids.insert(spec.id.clone(), (spec, place, gain, lp_hz));
        }
        with_audio_rt_mut(self.session_id, |rt| {
            rt.soundboard_voices.retain(|id, handle| {
                active_ids
                    .get(id)
                    .is_some_and(|(spec, _, _, _)| spec.clip_id == handle.clip_id)
            });
            for (id, (spec, place, gain, lp_hz)) in active_ids {
                if let Some(handle) = rt.soundboard_voices.get_mut(&id) {
                    let _ = handle.voice.set_place(place);
                    let _ = handle.voice.set_lowpass_hz(lp_hz);
                    let _ = handle.voice.set_volume(gain);
                    continue;
                }
                let mixed = rt
                    .mixed
                    .get_or_insert_with(|| Arc::new(MixedAudioOut::open_system()));
                if !mixed.available() {
                    continue;
                }
                let clip = spec.clip.clone();
                let voice = mixed.start_placed_clip(clip, true, place, gain, Some(lp_hz));
                rt.soundboard_voices.insert(
                    id,
                    SoundboardVoiceHandle {
                        clip_id: spec.clip_id.clone(),
                        voice,
                    },
                );
            }
        });
    }

    /// Number of currently live soundboard loop voices in the audio runtime.
    #[must_use]
    pub fn active_soundboard_voice_count(&self) -> usize {
        with_audio_rt(self.session_id, |rt| rt.soundboard_voices.len())
    }

    /// Stops the sound this show started in the room (its wall loops, the gyro tone, the
    /// pieces' sounds) and lets its mixer go: a show that is closed or replaced takes its sound
    /// with it. The sounds fade out and the mixer ends on a thread of its own, so the frame
    /// thread never waits for its player.
    pub fn end_room_audio(&self) {
        let gone = audio_store()
            .lock()
            .ok()
            .and_then(|mut store| store.remove(&self.session_id));
        let Some(gone) = gone else { return };
        let _ = std::thread::Builder::new()
            .name("lumap-room-audio-end".into())
            .spawn(move || drop(gone));
    }

    /// The room's one mixer, which a game's placed sounds share: opened at first need (never by
    /// itself in tests, which hand theirs in with `use_room_mixer`).
    pub(super) fn room_mixer(&self) -> Option<Arc<MixedAudioOut>> {
        with_audio_rt_mut(self.session_id, |rt| {
            if rt.mixed.is_none() && !cfg!(test) {
                rt.mixed = Some(Arc::new(MixedAudioOut::open_system()));
            }
            rt.mixed.clone()
        })
    }

    /// Plays this show's room sound through `out` (a headless mixer in tests).
    #[cfg(test)]
    pub(crate) fn use_room_mixer(&self, out: Arc<MixedAudioOut>) {
        with_audio_rt_mut(self.session_id, |rt| rt.mixed = Some(out));
    }
}

#[path = "room_loops.rs"]
mod loops;

#[cfg(test)]
#[path = "room_audio_end_tests.rs"]
mod end_tests;

#[cfg(test)]
#[path = "room_loops_tests.rs"]
mod loops_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::{demo_project, Output, Placement};
    use lumap_core::warp::{Quad, WarpKind};

    fn surf_at(id: &str, out: &str, x0: f64, x1: f64) -> lumap_core::project::Surface {
        let mut s = demo_project().surfaces[0].clone();
        s.id = id.into();
        s.output = out.into();
        s.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(x0, 0.2),
                Vec2::new(x1, 0.2),
                Vec2::new(x1, 0.8),
                Vec2::new(x0, 0.8),
            ],
        });
        s
    }

    #[test]
    fn left_and_right_surfaces_and_multi_projector_spans_place_sound_physically() {
        let mut proj = demo_project();
        let out_left = Output {
            id: "out-left".into(),
            placement: Some(Placement {
                monitor: "DISPLAY1".into(),
                x: 0,
                y: 0,
            }),
            ..proj.outputs[0].clone()
        };
        let out_right = Output {
            id: "out-right".into(),
            placement: Some(Placement {
                monitor: "DISPLAY2".into(),
                x: 1920,
                y: 0,
            }),
            ..proj.outputs[0].clone()
        };
        proj.outputs = vec![out_left, out_right];
        proj.surfaces = vec![
            surf_at("clock-left", "out-left", 0.1, 0.3),
            surf_at("pin-right", "out-right", 0.7, 0.9),
        ];

        let editor = Editor::new(proj, None);
        let (left_place, _, _) = editor.surface_place(Some("clock-left"), None, 0.0);
        let (right_place, _, _) = editor.surface_place(Some("pin-right"), None, 0.0);
        assert!(
            left_place.round < -15.0,
            "left projector surface must pan left, got {}",
            left_place.round
        );
        assert!(
            right_place.round > 15.0,
            "right projector surface must pan right, got {}",
            right_place.round
        );
    }

    #[test]
    fn effective_audio_env_gates_focus_asleep_wind_down_and_show_cleanly() {
        let mut editor = Editor::new(demo_project(), None);
        assert!((editor.effective_audio_env().room_gain_scale(true) - 1.0).abs() < 1e-6);

        editor.set_focus_enabled(true);
        assert!(editor.effective_audio_env().room_gain_scale(true).abs() < 1e-6);
        assert!((editor.effective_audio_env().room_gain_scale(false) - 1.0).abs() < 1e-6);

        editor.set_focus_enabled(false);
        editor.edit(|p| p.blackout = true);
        assert!(editor.effective_audio_env().room_gain_scale(false).abs() < 1e-6);
    }

    #[test]
    fn soundboard_sfx_synthesizes_and_honors_focus_and_sleep_gating() {
        for (id, _) in SOUNDBOARD_SFX {
            let clip = synthesize_soundboard_sfx(id);
            assert!(clip.frames() >= 64);
            assert!(clip.samples.iter().all(|s| s.is_finite()));
        }

        let mut editor = Editor::new(demo_project(), None);
        let sid = editor.project.surfaces[0].id.clone();
        editor.set_focus_enabled(true);
        assert!(
            !editor.play_soundboard_sfx(Some(&sid), Some([0.1, 0.2]), "door_knock"),
            "focus mode mutes soundboard one-shots cleanly"
        );
        editor.set_focus_enabled(false);
        editor.edit(|p| p.blackout = true);
        assert!(
            !editor.play_soundboard_sfx(Some(&sid), Some([0.9, 0.8]), "thunder"),
            "sleep blackout mutes soundboard one-shots cleanly"
        );
    }
}
