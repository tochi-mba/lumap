//! Spatial soundboard state: honest speaker capability detection (mono / stereo / surround),
//! undoable wall-anchored ambient loops (`Place` + depth), built-in & custom loop synthesis,
//! and persistence in `Project::extra` + `ambient-room.toml` without bumping `SCHEMA_VERSION`.

use super::room_audio::{SoundboardVoiceSpec, SOUNDBOARD_SFX};
use super::Editor;
use lumap_core::project::Project;
use lumap_core::room_sound::{
    active_speaker_setup, place_on_wall, Place, SpeakerSetup, SpeakerTopology,
};
use lumap_core::undo::Command;
use lumap_sources::audio::mixer::{PcmClip, CHANNELS, SAMPLE_RATE};
use lumap_sources::audio::spatial_sfx::load_custom_sfx;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// Key used to persist placed wall soundboard loops inside `Project::extra`.
pub const SOUNDBOARD_LOOPS_KEY: &str = "soundboard_loops";

/// Honest speaker banner for surround (`4.0+` / `5.1` / `7.1`) hardware.
pub const BANNER_SURROUND: &str = "Surround sound detected -- throwing sounds to front, side, or rear walls places them around your room.";
/// Honest speaker banner for stereo (`2.0` / headphones) hardware.
pub const BANNER_STEREO: &str =
    "Stereo speakers -- placing sounds on walls moves them left <-> right across the front.";
/// Honest speaker banner for single-speaker (mono) hardware.
pub const BANNER_MONO: &str = "Single speaker detected -- all sounds still play, centered. Connect stereo or surround speakers to hear wall placement.";

/// Most loops one room may have placed at once. A phone that keeps tapping cannot make every
/// later change resolve and mix more voices than this.
pub const MAX_SOUNDBOARD_LOOPS: usize = 16;

/// Built-in ambient loop soundscapes (`id`, `label`).
pub const SOUNDBOARD_LOOPS: [(&str, &str); 5] = [
    ("rain", "Rain"),
    ("fireplace", "Fireplace"),
    ("train", "Train"),
    ("wind", "Wind"),
    ("chimes", "Chimes"),
];

/// Honest speaker capability summary published to the phone remote and desktop status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpeakerCapabilityInfo {
    /// `"mono"`, `"stereo"`, or `"surround"`.
    pub speaker_layout: String,
    /// Number of active physical output channels.
    pub channel_count: usize,
    /// Ordered short labels for each active hardware channel (`"M"`, `"FL"`, `"FR"`, etc.).
    pub channel_labels: Vec<String>,
    /// Honest plain-language capability banner matching the active speaker hardware.
    pub banner: String,
}

/// Computes [`SpeakerCapabilityInfo`] from an optional calibrated [`SpeakerSetup`].
#[must_use]
pub fn speaker_capability_for_setup(setup: Option<&SpeakerSetup>) -> SpeakerCapabilityInfo {
    let default_setup = SpeakerSetup::default();
    let active_setup = setup.unwrap_or(&default_setup);
    let active_speakers: Vec<_> = active_setup
        .speakers
        .iter()
        .filter(|s| !s.omitted)
        .collect();
    let dir_count = active_speakers.iter().filter(|s| !s.is_lfe).count();

    let speaker_layout = if active_setup.topology == SpeakerTopology::Mono || dir_count <= 1 {
        "mono"
    } else if active_setup.topology == SpeakerTopology::Stereo || dir_count == 2 {
        "stereo"
    } else {
        "surround"
    };

    let banner = match speaker_layout {
        "mono" => BANNER_MONO,
        "surround" => BANNER_SURROUND,
        _ => BANNER_STEREO,
    };

    let mut channel_labels: Vec<String> = active_speakers.iter().map(|s| s.id.clone()).collect();
    if channel_labels.is_empty() {
        channel_labels = match speaker_layout {
            "mono" => vec!["M".to_string()],
            _ => vec!["FL".to_string(), "FR".to_string()],
        };
    }

    SpeakerCapabilityInfo {
        speaker_layout: speaker_layout.to_string(),
        channel_count: channel_labels.len(),
        channel_labels,
        banner: banner.to_string(),
    }
}

/// Reads [`lumap_core::room_sound::active_speaker_setup`] and returns an honest capability payload.
#[must_use]
pub fn active_speaker_capability() -> SpeakerCapabilityInfo {
    speaker_capability_for_setup(active_speaker_setup().as_ref())
}

/// Palette item shown in the soundboard loop or one-shot SFX tray.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundPaletteItem {
    /// Clip id (`"rain"`, `"door_knock"`, or `"custom:<path>"`).
    pub id: String,
    /// Plain-English display label.
    pub label: String,
    /// True when sourced from a user's custom room audio file.
    pub custom: bool,
}

fn default_uv() -> [f64; 2] {
    [0.5, 0.5]
}

fn default_volume() -> f32 {
    0.75
}

/// An ambient sound loop anchored onto a mapped wall surface and room depth.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WallSoundLoop {
    /// Unique loop instance id.
    pub id: String,
    /// Built-in loop id (`"rain"`, `"fireplace"`, ...) or `"custom:<path>"`.
    pub clip_id: String,
    /// Display label (`"Rain"`, `"Fireplace"`, ...).
    pub label: String,
    /// Target mapped surface id.
    pub surface_id: String,
    /// Normalized `[u, v]` coordinate inside the surface (`0.0..=1.0`).
    #[serde(default = "default_uv")]
    pub uv: [f64; 2],
    /// Normalized room depth (`0.0` near wall .. `1.0` far hallway).
    #[serde(default)]
    pub depth: f64,
    /// Per-wall loop volume (`0.0..=1.0`).
    #[serde(default = "default_volume")]
    pub volume: f32,
    /// True when muted.
    #[serde(default)]
    pub muted: bool,
    /// Real directional room sound [`Place`] derived from `surface_id`, `uv`, and `depth`.
    #[serde(default)]
    pub place: Place,
}

impl Default for WallSoundLoop {
    fn default() -> Self {
        Self {
            id: String::new(),
            clip_id: "rain".into(),
            label: "Rain".into(),
            surface_id: String::new(),
            uv: [0.5, 0.5],
            depth: 0.0,
            volume: 0.75,
            muted: false,
            place: Place::center(),
        }
    }
}

fn clamp_uv(uv: [f64; 2]) -> [f64; 2] {
    [
        if uv[0].is_finite() {
            uv[0].clamp(0.0, 1.0)
        } else {
            0.5
        },
        if uv[1].is_finite() {
            uv[1].clamp(0.0, 1.0)
        } else {
            0.5
        },
    ]
}

fn clamp_depth(depth: f64) -> f64 {
    if depth.is_finite() {
        depth.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn loop_label_for(clip_id: &str) -> String {
    let key = clip_id.trim().to_ascii_lowercase();
    if let Some((_, label)) = SOUNDBOARD_LOOPS.iter().find(|(id, _)| *id == key) {
        return (*label).to_string();
    }
    let raw = clip_id.strip_prefix("custom:").unwrap_or(clip_id).trim();
    Path::new(raw)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Custom loop")
        .to_string()
}

fn next_noise(seed: &mut u32) -> f32 {
    let mut x = *seed;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    *seed = x.max(1);
    ((x as f32) / (u32::MAX as f32)) * 2.0 - 1.0
}

/// Synthesizes a 1.0 s 48 kHz stereo loop [`PcmClip`] for a built-in loop id.
#[must_use]
pub fn synthesize_soundboard_loop(clip_id: &str) -> PcmClip {
    let key = clip_id.trim().to_ascii_lowercase();
    let frames = SAMPLE_RATE as usize;
    let sr = SAMPLE_RATE as f32;
    let mut samples = Vec::with_capacity(frames * CHANNELS);
    let (mut seed, mut lp) = (0x517c_c1b7_u32, 0.0_f32);
    for i in 0..frames {
        let t = i as f32 / sr;
        let n = next_noise(&mut seed);
        let s = match key.as_str() {
            "fireplace" => {
                lp += 0.06 * (n - lp);
                lp * 0.25 + if i % 4300 < 24 { n * 0.35 } else { 0.0 }
            }
            "train" => {
                lp += 0.08 * (n - lp);
                lp * (0.14 + 0.22 * (TAU * 2.0 * t).sin().max(0.0)) + (TAU * 68.0 * t).sin() * 0.08
            }
            "wind" => {
                lp += 0.04 * (n - lp);
                lp * (0.18 + 0.12 * (TAU * t).sin())
            }
            "chimes" => {
                let c1 = (TAU * 523.25 * t).sin() * (-2.2 * (t % 0.5)).exp();
                let c2 = (TAU * 659.25 * t).sin() * (-2.6 * ((t + 0.25) % 0.5)).exp();
                (c1 + c2) * 0.20
            }
            _ => {
                lp += 0.18 * (n - lp);
                lp * 0.22
            }
        };
        let v = s.clamp(-0.95, 0.95);
        samples.push(v);
        samples.push(v);
    }
    PcmClip {
        samples: Arc::new(samples),
    }
}

/// Resolves a loop clip id (built-in or `"custom:<path>"`) to a 48 kHz stereo [`PcmClip`].
/// Callers pass only ids from [`Editor::soundboard_palette`]: a custom path there is one the owner
/// gave an ambient piece, never text a phone sent.
#[must_use]
pub fn resolve_soundboard_loop_clip(clip_id: &str) -> PcmClip {
    let key = clip_id.trim().to_ascii_lowercase();
    if SOUNDBOARD_LOOPS.iter().any(|(id, _)| *id == key) {
        return synthesize_soundboard_loop(&key);
    }
    let trimmed = clip_id.strip_prefix("custom:").unwrap_or(clip_id).trim();
    load_custom_sfx(
        None,
        Path::new(trimmed),
        12.0,
        synthesize_soundboard_loop("rain"),
    )
}

/// [`resolve_soundboard_loop_clip`] through a small cache, so a volume step or a mute does not
/// synthesise or read every placed loop again on the frame thread. It holds at most
/// [`MAX_SOUNDBOARD_LOOPS`] clips and starts again when a new one would pass that.
fn cached_soundboard_loop_clip(clip_id: &str) -> PcmClip {
    static CACHE: OnceLock<Mutex<HashMap<String, PcmClip>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(clip) = cache.lock().ok().and_then(|c| c.get(clip_id).cloned()) {
        return clip;
    }
    let clip = resolve_soundboard_loop_clip(clip_id);
    if let Ok(mut c) = cache.lock() {
        if c.len() >= MAX_SOUNDBOARD_LOOPS {
            c.clear();
        }
        c.insert(clip_id.to_string(), clip.clone());
    }
    clip
}

/// Reads placed [`WallSoundLoop`] entries from a TOML extra table.
#[must_use]
pub fn read_soundboard_loops_from_table(table: &toml::Table) -> Vec<WallSoundLoop> {
    let Some(val) = table.get(SOUNDBOARD_LOOPS_KEY) else {
        return Vec::new();
    };
    val.clone()
        .try_into::<Vec<WallSoundLoop>>()
        .unwrap_or_default()
}

/// Writes placed [`WallSoundLoop`] entries into a TOML extra table (removing when empty).
pub fn write_soundboard_loops_to_table(table: &mut toml::Table, list: &[WallSoundLoop]) {
    if list.is_empty() {
        table.remove(SOUNDBOARD_LOOPS_KEY);
    } else if let Ok(val) = toml::Value::try_from(list) {
        table.insert(SOUNDBOARD_LOOPS_KEY.to_string(), val);
    }
}

/// Reads placed [`WallSoundLoop`] entries from `project.extra`.
#[must_use]
pub fn read_soundboard_loops(project: &Project) -> Vec<WallSoundLoop> {
    read_soundboard_loops_from_table(&project.extra)
}

/// Writes placed [`WallSoundLoop`] entries into `project.extra` without bumping `SCHEMA_VERSION`.
pub fn write_soundboard_loops(project: &mut Project, list: &[WallSoundLoop]) {
    write_soundboard_loops_to_table(&mut project.extra, list);
}

#[derive(Debug, Clone)]
struct SetSoundboardLoopsCmd {
    coalesce: Option<String>,
    before: Vec<WallSoundLoop>,
    after: Vec<WallSoundLoop>,
}

impl Command<Project> for SetSoundboardLoopsCmd {
    fn apply(&self, p: &mut Project) {
        write_soundboard_loops(p, &self.after);
    }

    fn revert(&self, p: &mut Project) {
        write_soundboard_loops(p, &self.before);
    }

    fn coalesce_key(&self) -> Option<String> {
        self.coalesce.clone()
    }

    fn merge(&mut self, later: &dyn Command<Project>) -> bool {
        match (&self.coalesce, later.as_any().downcast_ref::<Self>()) {
            (Some(k), Some(l)) if l.coalesce.as_deref() == Some(k.as_str()) => {
                self.after = l.after.clone();
                true
            }
            _ => false,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn fresh_loop_id(existing: &[WallSoundLoop], clip_id: &str) -> String {
    let base: String = clip_id
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let base = base.trim_matches('-');
    let base = if base.is_empty() { "loop" } else { base };
    let mut idx = 1usize;
    loop {
        let cand = format!("sb-{base}-{idx}");
        if !existing.iter().any(|l| l.id == cand) {
            return cand;
        }
        idx += 1;
    }
}

impl Editor {
    /// Returns active speaker capability metadata (`"mono"`, `"stereo"`, `"surround"`) and
    /// an honest plain-language banner.
    #[must_use]
    pub fn soundboard_speaker_capability(&self) -> SpeakerCapabilityInfo {
        active_speaker_capability()
    }

    /// Returns all persisted wall-anchored soundboard ambient loops.
    #[must_use]
    pub fn soundboard_loops(&self) -> Vec<WallSoundLoop> {
        read_soundboard_loops(&self.project)
    }

    /// Returns `(loop_palette, sfx_palette)` combining built-in soundscapes/SFX and custom
    /// room audio clips attached to ambient pieces.
    #[must_use]
    pub fn soundboard_palette(&self) -> (Vec<SoundPaletteItem>, Vec<SoundPaletteItem>) {
        let mut loops: Vec<SoundPaletteItem> = SOUNDBOARD_LOOPS
            .iter()
            .map(|(id, label)| SoundPaletteItem {
                id: (*id).to_string(),
                label: (*label).to_string(),
                custom: false,
            })
            .collect();
        for piece in &self.project.ambient.pieces {
            if let Some(ps) = &piece.sound {
                let raw = ps.path.to_string_lossy().into_owned();
                if !raw.trim().is_empty() {
                    let cid = format!("custom:{raw}");
                    if !loops.iter().any(|item| item.id == cid) {
                        loops.push(SoundPaletteItem {
                            id: cid,
                            label: loop_label_for(&raw),
                            custom: true,
                        });
                    }
                }
            }
        }
        let sfx: Vec<SoundPaletteItem> = SOUNDBOARD_SFX
            .iter()
            .map(|(id, label)| SoundPaletteItem {
                id: (*id).to_string(),
                label: (*label).to_string(),
                custom: false,
            })
            .collect();
        (loops, sfx)
    }

    /// Places a new soundboard ambient loop onto `surface_id` at `[u, v]` and `depth` (undoable).
    pub fn place_soundboard_loop(
        &mut self,
        clip_id: &str,
        surface_id: &str,
        uv: [f64; 2],
        depth: f64,
    ) -> Result<WallSoundLoop, String> {
        if self.project.surface(surface_id).is_none() {
            return Err(format!("Unknown surface {surface_id:?}."));
        }
        let clip_id = clip_id.trim();
        if !self.soundboard_palette().0.iter().any(|i| i.id == clip_id) {
            return Err(format!("{clip_id:?} is not a sound on this soundboard."));
        }
        let before = self.soundboard_loops();
        if before.len() >= MAX_SOUNDBOARD_LOOPS {
            return Err(format!(
                "The room already has {MAX_SOUNDBOARD_LOOPS} sounds. Remove one first."
            ));
        }
        let uv = clamp_uv(uv);
        let depth = clamp_depth(depth);
        let room_x = self.room_x_for_surface(surface_id, Some(uv));
        let (place, _, _) = place_on_wall(room_x, depth, false);

        let entry = WallSoundLoop {
            id: fresh_loop_id(&before, clip_id),
            clip_id: clip_id.to_string(),
            label: loop_label_for(clip_id),
            surface_id: surface_id.to_string(),
            uv,
            depth,
            volume: 0.75,
            muted: false,
            place,
        };
        let mut after = before.clone();
        after.push(entry.clone());
        self.commit_soundboard_loops(
            format!("Place {} sound on {}", entry.label, surface_id),
            None,
            before,
            after,
            true,
        );
        Ok(entry)
    }

    /// Moves an existing wall soundboard loop onto `surface_id`, `[u, v]`, and `depth` (undoable).
    pub fn move_soundboard_loop(
        &mut self,
        id: &str,
        surface_id: &str,
        uv: [f64; 2],
        depth: f64,
    ) -> Result<(), String> {
        if self.project.surface(surface_id).is_none() {
            return Err(format!("Unknown surface {surface_id:?}."));
        }
        let uv = clamp_uv(uv);
        let depth = clamp_depth(depth);
        let room_x = self.room_x_for_surface(surface_id, Some(uv));
        let (place, _, _) = place_on_wall(room_x, depth, false);
        let before = self.soundboard_loops();
        let mut after = before.clone();
        let Some(found) = after.iter_mut().find(|l| l.id == id) else {
            return Err(format!("Soundboard loop {id:?} was not found."));
        };
        found.surface_id = surface_id.to_string();
        found.uv = uv;
        found.depth = depth;
        found.place = place;
        self.commit_soundboard_loops(
            format!("Move {} sound to {}", found.label, surface_id),
            None,
            before,
            after,
            true,
        );
        Ok(())
    }

    /// Updates a placed loop's linear volume (`0.0..=1.0`), optionally coalescing slider drags.
    pub fn set_soundboard_loop_volume(
        &mut self,
        id: &str,
        volume: f32,
        commit: bool,
    ) -> Result<(), String> {
        let vol = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.75
        };
        let before = self.soundboard_loops();
        let mut after = before.clone();
        let Some(found) = after.iter_mut().find(|l| l.id == id) else {
            return Err(format!("Soundboard loop {id:?} was not found."));
        };
        found.volume = vol;
        self.commit_soundboard_loops(
            format!("Adjust {} volume", found.label),
            Some(format!("sb-vol:{id}")),
            before,
            after,
            commit,
        );
        Ok(())
    }

    /// Mutes or unmutes a placed wall soundboard loop (undoable).
    pub fn set_soundboard_loop_muted(&mut self, id: &str, muted: bool) -> Result<(), String> {
        let before = self.soundboard_loops();
        let mut after = before.clone();
        let Some(found) = after.iter_mut().find(|l| l.id == id) else {
            return Err(format!("Soundboard loop {id:?} was not found."));
        };
        found.muted = muted;
        let verb = if muted { "Mute" } else { "Unmute" };
        self.commit_soundboard_loops(
            format!("{verb} {} sound", found.label),
            None,
            before,
            after,
            true,
        );
        Ok(())
    }

    /// Removes a placed wall soundboard loop by `id` (undoable).
    pub fn remove_soundboard_loop(&mut self, id: &str) -> bool {
        let before = self.soundboard_loops();
        let mut after = before.clone();
        let prev = after.len();
        after.retain(|l| l.id != id);
        if after.len() == prev {
            return false;
        }
        self.commit_soundboard_loops("Remove soundboard loop".into(), None, before, after, true);
        true
    }

    /// Reconciles active mixer voices with [`Self::soundboard_loops`]. A saved loop whose clip
    /// is not on [`Self::soundboard_palette`] (a project written before phones were held to the
    /// palette, or a custom sound the owner has since removed) stays silent and is never opened.
    pub fn sync_soundboard_audio(&mut self) {
        let palette = self.soundboard_palette().0;
        let specs: Vec<SoundboardVoiceSpec> = self
            .soundboard_loops()
            .into_iter()
            .filter(|l| palette.iter().any(|i| i.id == l.clip_id))
            .take(MAX_SOUNDBOARD_LOOPS)
            .map(|l| SoundboardVoiceSpec {
                clip: cached_soundboard_loop_clip(&l.clip_id),
                id: l.id,
                clip_id: l.clip_id,
                surface_id: l.surface_id,
                uv: l.uv,
                depth: l.depth,
                volume: l.volume,
                muted: l.muted,
            })
            .collect();
        self.sync_soundboard_voices(&specs);
        self.note_wall_loops_synced();
    }

    fn commit_soundboard_loops(
        &mut self,
        label: String,
        coalesce: Option<String>,
        before: Vec<WallSoundLoop>,
        after: Vec<WallSoundLoop>,
        commit: bool,
    ) {
        write_soundboard_loops(&mut self.project, &after);
        self.history.push_applied(
            Some(label),
            Box::new(SetSoundboardLoopsCmd {
                coalesce,
                before,
                after,
            }),
        );
        if commit {
            self.history.commit();
        }
        self.dirty = true;
        self.remote_dirty = true;
        self.sync_soundboard_audio();
        if commit {
            self.keep_room_ambient();
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;
    use lumap_core::project::{demo_project, Output, Placement};
    use lumap_core::warp::{Quad, WarpKind};

    #[test]
    fn speaker_capability_honestly_describes_mono_stereo_and_surround() {
        let mono =
            speaker_capability_for_setup(Some(&SpeakerSetup::from_topology(SpeakerTopology::Mono)));
        assert_eq!(mono.speaker_layout, "mono");
        assert_eq!(mono.channel_count, 1);
        assert_eq!(mono.banner, BANNER_MONO);

        let stereo = speaker_capability_for_setup(Some(&SpeakerSetup::from_topology(
            SpeakerTopology::Stereo,
        )));
        assert_eq!(stereo.speaker_layout, "stereo");
        assert_eq!(stereo.channel_count, 2);
        assert_eq!(stereo.banner, BANNER_STEREO);

        let surround = speaker_capability_for_setup(Some(&SpeakerSetup::from_topology(
            SpeakerTopology::Surround51,
        )));
        assert_eq!(surround.speaker_layout, "surround");
        assert_eq!(surround.channel_count, 6);
        assert_eq!(surround.banner, BANNER_SURROUND);
    }

    #[test]
    fn soundboard_loop_crud_place_calculation_undo_and_persistence_work() {
        let mut proj = demo_project();
        let ver = proj.schema_version;
        proj.outputs = vec![
            Output {
                id: "left".into(),
                placement: Some(Placement {
                    monitor: "D1".into(),
                    x: 0,
                    y: 0,
                }),
                ..proj.outputs[0].clone()
            },
            Output {
                id: "right".into(),
                placement: Some(Placement {
                    monitor: "D2".into(),
                    x: 1920,
                    y: 0,
                }),
                ..proj.outputs[0].clone()
            },
        ];
        let mut s_left = proj.surfaces[0].clone();
        s_left.id = "wall-left".into();
        s_left.output = "left".into();
        s_left.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.05, 0.2),
                Vec2::new(0.25, 0.2),
                Vec2::new(0.25, 0.8),
                Vec2::new(0.05, 0.8),
            ],
        });
        let mut s_right = s_left.clone();
        s_right.id = "wall-right".into();
        s_right.output = "right".into();
        s_right.warp = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.75, 0.2),
                Vec2::new(0.95, 0.2),
                Vec2::new(0.95, 0.8),
                Vec2::new(0.75, 0.8),
            ],
        });
        proj.surfaces = vec![s_left, s_right];

        let mut editor = Editor::new(proj, None);
        let placed = editor
            .place_soundboard_loop("rain", "wall-left", [0.2, 0.5], 0.3)
            .unwrap();
        assert!(placed.place.round < -15.0);
        assert_eq!(placed.place.far, 0.3);
        assert_eq!(editor.soundboard_loops().len(), 1);

        editor
            .move_soundboard_loop(&placed.id, "wall-right", [0.8, 0.4], 0.1)
            .unwrap();
        assert!(editor.soundboard_loops()[0].place.round > 15.0);

        editor
            .set_soundboard_loop_volume(&placed.id, 0.4, true)
            .unwrap();
        assert!((editor.soundboard_loops()[0].volume - 0.4).abs() < 1e-6);

        editor.set_soundboard_loop_muted(&placed.id, true).unwrap();
        assert!(editor.soundboard_loops()[0].muted);

        let toml = editor.project.to_toml().unwrap();
        let reloaded = Project::from_toml(&toml).unwrap();
        assert_eq!(reloaded.schema_version, ver);
        assert_eq!(read_soundboard_loops(&reloaded).len(), 1);

        assert!(editor.remove_soundboard_loop(&placed.id));
        assert!(editor.soundboard_loops().is_empty());
        assert!(editor.undo());
        assert_eq!(editor.soundboard_loops().len(), 1);
    }

    #[test]
    fn a_phone_cannot_name_a_file_as_a_soundboard_clip_and_loops_are_capped() {
        use lumap_control::web::soundboard::SoundboardCommand;
        use lumap_control::web::RemoteCommand;
        let dir = std::env::temp_dir().join(format!("lumap-sb-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wav = dir.join("secret.wav");
        std::fs::write(&wav, b"RIFF....WAVE").unwrap();
        let named = format!("custom:{}", wav.display());

        let mut editor = Editor::new(demo_project(), None);
        let wall = editor.project.surfaces[0].id.clone();
        let place = |clip: &str| {
            RemoteCommand::Soundboard(SoundboardCommand::PlaceLoop {
                clip_id: clip.to_string(),
                surface_id: wall.clone(),
                uv: [0.5, 0.5],
                depth: 0.2,
            })
        };
        assert!(
            editor.run_remote_command(place(&named), 1.0).is_err(),
            "a file path a phone sent is never placed"
        );
        assert!(editor.soundboard_loops().is_empty());
        let sfx = RemoteCommand::Soundboard(SoundboardCommand::PlaySfx {
            surface_id: wall.clone(),
            uv: [0.5, 0.5],
            clip_id: named.clone(),
        });
        assert_eq!(editor.run_remote_command(sfx, 1.0), Ok(false));

        for i in 0..MAX_SOUNDBOARD_LOOPS {
            assert!(
                editor.run_remote_command(place("rain"), 2.0).is_ok(),
                "loop {i}"
            );
        }
        assert!(editor.run_remote_command(place("rain"), 3.0).is_err());
        assert_eq!(editor.soundboard_loops().len(), MAX_SOUNDBOARD_LOOPS);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
