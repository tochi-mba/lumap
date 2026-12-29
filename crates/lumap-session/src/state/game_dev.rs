//! For game developers: the Complete Game Kit (with the room's scanned features and the
//! companion's legibility map), keeping `stage.json` in step with the room, the light bar a
//! game holds while it runs, the OSC monitor, and the frame rate and size of the game's feed.

use super::Editor;
use crate::stage_kit::{GameKitReport, KitPacks};
use lumap_core::arcade::ArcadeSfx;
use lumap_core::game::{
    build_stage_kit, resolve_sound_place_packet, stage_feature, StageKit, StageSafeMap,
    GAME_SOURCE_ID,
};
use lumap_core::params::ParamValue;
use lumap_core::room_sound::Place;
use lumap_core::words::count;
use lumap_sources::audio::mixer::MixedAudioOut;
use lumap_sources::game_sfx::synth_clip;
use lumap_sources::Frame;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How many lines the OSC monitor keeps.
pub const MONITOR_LINES: usize = 40;
/// How often auto-sync looks whether `stage.json` should be written again.
pub const SYNC_EVERY: Duration = Duration::from_secs(1);
/// The span the feed's frame rate is measured over.
const FEED_WINDOW: Duration = Duration::from_secs(2);
/// A feed with no new frame for this long reads 0 fps.
const FEED_STALL: Duration = Duration::from_secs(1);

/// Which way an OSC message went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OscDir {
    /// Received on lumap's OSC port.
    In,
    /// Sent to the game.
    Out,
}

/// One OSC message in the monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct OscLine {
    /// Which way it went.
    pub dir: OscDir,
    /// Its address.
    pub address: String,
    /// Its arguments, as text.
    pub args: String,
}

/// The newest OSC messages both ways, and how many went each way since lumap started.
#[derive(Debug, Default)]
pub struct OscMonitor {
    lines: VecDeque<OscLine>,
    /// Messages received.
    pub received: u64,
    /// Messages sent to the game.
    pub sent: u64,
}

impl OscMonitor {
    /// Notes one message, forgetting the oldest past [`MONITOR_LINES`].
    pub fn note(&mut self, dir: OscDir, address: &str, args: String) {
        match dir {
            OscDir::In => self.received += 1,
            OscDir::Out => self.sent += 1,
        }
        if self.lines.len() == MONITOR_LINES {
            self.lines.pop_front();
        }
        self.lines.push_back(OscLine {
            dir,
            address: address.to_string(),
            args,
        });
    }

    /// The kept lines, oldest first.
    pub fn lines(&self) -> impl DoubleEndedIterator<Item = &OscLine> {
        self.lines.iter()
    }

    /// Forgets the lines (the counts stay).
    pub fn clear(&mut self) {
        self.lines.clear();
    }
}

/// What the game's feed looks like now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedReading {
    /// Frame width in pixels.
    pub width: u32,
    /// Frame height in pixels.
    pub height: u32,
    /// New frames a second (`0` when it has stalled).
    pub fps: f32,
}

/// Counts the new frames the game's source hands over.
#[derive(Debug, Default)]
pub struct FeedMeter {
    last: Option<usize>,
    size: (u32, u32),
    arrivals: VecDeque<Instant>,
}

impl FeedMeter {
    /// Looks at the source's frame now: a frame not seen before is a new one.
    pub fn observe(&mut self, frame: Option<&Arc<Frame>>, now: Instant) {
        let Some(frame) = frame else {
            return;
        };
        let ptr = Arc::as_ptr(frame) as usize;
        if self.last == Some(ptr) {
            return;
        }
        self.last = Some(ptr);
        self.size = (frame.width, frame.height);
        self.arrivals.push_back(now);
        while self
            .arrivals
            .front()
            .is_some_and(|&t| now.saturating_duration_since(t) > FEED_WINDOW)
        {
            self.arrivals.pop_front();
        }
    }

    /// The feed's size and rate, or `None` before its first frame.
    #[must_use]
    pub fn reading(&self, now: Instant) -> Option<FeedReading> {
        let newest = *self.arrivals.back()?;
        let oldest = *self.arrivals.front()?;
        let span = newest.saturating_duration_since(oldest).as_secs_f32();
        let stalled = now.saturating_duration_since(newest) > FEED_STALL;
        let fps = if stalled || self.arrivals.len() < 2 || span <= 0.0 {
            0.0
        } else {
            (self.arrivals.len() - 1) as f32 / span
        };
        Some(FeedReading {
            width: self.size.0,
            height: self.size.1,
            fps,
        })
    }

    /// Forgets everything (a new sender).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// The game-developer side of Game Mode, held on the editor's game runtime.
#[derive(Debug, Default)]
pub struct GameDev {
    /// The light bar a game set over `/game/lightbar`, while it runs: `(rgb, flash_on,
    /// flash_off)`. Never saved, never undone; the Room Lamp comes back when it is `None`.
    pub osc_lightbar: Option<([u8; 3], u8, u8)>,
    /// What went in and out over OSC.
    pub monitor: OscMonitor,
    /// The game feed's rate and size.
    pub feed: FeedMeter,
    /// Write `stage.json` again into the last export folder whenever the room changes.
    pub auto_sync: bool,
    /// Optional suffix describing extra pictures written in the last kit export.
    pub last_export_note: String,
    /// The `stage.json` last written there.
    pub synced: Option<String>,
    /// When auto-sync may look again.
    pub next_sync: Option<Instant>,
    /// The game message last refused and why, until the command bus answers with it.
    pub(crate) said_no: Option<(String, String)>,
}

/// `rgb` at the lamp's brightness, `0..=100` percent.
#[must_use]
pub fn at_brightness(rgb: [u8; 3], brightness: u8) -> [u8; 3] {
    let scale = f32::from(brightness.min(100)) / 100.0;
    rgb.map(|c| (f32::from(c) * scale).round().clamp(0.0, 255.0) as u8)
}

/// A parameter value as the monitor shows it.
#[must_use]
pub fn value_text(value: &ParamValue) -> String {
    match value {
        ParamValue::Bool(b) => b.to_string(),
        ParamValue::Number(n) => format!("{n}"),
        ParamValue::Text(t) => format!("{t:?}"),
    }
}

/// A game's OSC text argument in its parts, split at spaces and commas.
fn spec_parts(spec: &str) -> Vec<&str> {
    spec.split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .collect()
}

/// Why `address` refuses its arguments, when one of the `n` parts from `at` on is not a plain
/// number: `nan`, `inf` and words are no place in the room, no volume and no pitch.
fn not_a_number(address: &str, parts: &[&str], at: usize, n: usize) -> Option<String> {
    parts
        .iter()
        .skip(at)
        .take(n)
        .find(|p| !p.parse::<f32>().is_ok_and(f32::is_finite))
        .map(|p| {
            let p = super::game::switch::quoted(p);
            format!("{address} takes plain numbers, and \"{p}\" is not one.")
        })
}

impl Editor {
    /// The room laid out for a game engine: [`build_stage_kit`] plus the features the room
    /// scans found and the companion's legibility map, when they exist.
    #[must_use]
    pub fn stage_kit_for_engines(&self) -> StageKit {
        let mut kit = build_stage_kit(&self.project);
        for out in &self.project.outputs {
            let Some(scan) = self.scans.get(&out.id) else {
                continue;
            };
            kit.room_features.extend(scan.features.iter().map(|f| {
                stage_feature(
                    &self.project,
                    &out.id,
                    (&f.id, f.kind.name(), &f.outline),
                    f.keep_dark,
                    f.score,
                )
            }));
        }
        if let (Some(map), Some(out)) = (&self.companion.safe_map, self.companion_projector()) {
            kit.safe_map = Some(StageSafeMap::from_safe_map(
                &self.project,
                &out,
                map,
                &self.companion.safe_spots,
            ));
        }
        kit
    }

    /// Exports `stage.json` and `stage_template.png` into `dir`.
    pub fn export_stage_kit(&mut self, dir: &Path) -> anyhow::Result<PathBuf> {
        let kit = self.stage_kit_for_engines();
        let json = crate::stage_kit::write_stage_files(&kit, dir)?;
        self.exported_to(dir, json);
        self.game.dev.last_export_note.clear();
        self.status = format!(
            "Exported Stage Kit ({}x{}, {surfaces}) to {}",
            kit.canvas_width,
            kit.canvas_height,
            dir.display(),
            surfaces = count(kit.surfaces.len(), "surface")
        );
        Ok(dir.to_path_buf())
    }

    /// Primary ready scan used for optional depth/photo game-kit exports.
    #[must_use]
    pub fn primary_scan_for_kit(&self) -> Option<std::sync::Arc<crate::scan::ScanData>> {
        for out in &self.project.outputs {
            if out.enabled {
                if let Some(scan) = self.scans.get(&out.id) {
                    return Some(scan);
                }
            }
        }
        self.scans.ready().first().cloned()
    }

    /// Explains why the game kit's depth checkbox is unavailable, or `None` when depth is ready.
    #[must_use]
    pub fn game_kit_depth_note(&self) -> Option<String> {
        let Some(scan) = self.primary_scan_for_kit() else {
            return Some("Scan the room first".to_string());
        };
        if crate::stage_kit::depth_from_scan(&scan).is_some() {
            return None;
        }
        let reason = scan.room3d_now().says();
        Some(format!(
            "This scan has no depth. Scan from a second place to get it. {reason}"
        ))
    }

    /// Exports the Complete Game Kit into `dir`: `stage.json` v2, the template, the baked warps,
    /// the engine packs `packs` asks for, and optional `depth.png` / `room.jpg`.
    pub fn export_game_kit(
        &mut self,
        dir: &Path,
        packs: KitPacks,
    ) -> anyhow::Result<GameKitReport> {
        let kit = self.stage_kit_for_engines();
        let scan = self.primary_scan_for_kit();
        let report = crate::stage_kit::write_game_kit_with_scan(
            &self.project,
            &kit,
            dir,
            packs,
            scan.as_deref(),
        )?;
        let note = crate::stage_kit::export_note(report.wrote_depth, report.wrote_room_photo);
        self.exported_to(dir, report.json.clone());
        self.game.dev.last_export_note.clone_from(&note);
        self.status = format!(
            "Exported the Complete Game Kit ({files}, {warps}) to {}{note}",
            dir.display(),
            files = count(report.files.len(), "file"),
            warps = count(report.baked_outputs, "projector warp")
        );
        Ok(report)
    }

    fn exported_to(&mut self, dir: &Path, json: String) {
        self.game.last_export = Some(dir.to_path_buf());
        self.game.dev.synced = Some(json);
    }

    /// Switches auto-sync of `stage.json` on or off. It writes into the last export folder,
    /// so it stays off until there is one.
    pub fn set_stage_auto_sync(&mut self, on: bool) -> bool {
        let on = on && self.game.last_export.is_some();
        self.game.dev.auto_sync = on;
        self.game.dev.next_sync = None;
        on
    }

    /// Writes `stage.json` again into the last export folder when auto-sync is on and the room
    /// changed since it was last written; looks at most once every [`SYNC_EVERY`]. True when
    /// it wrote.
    pub fn auto_sync_stage(&mut self, now: Instant) -> bool {
        if !self.game.dev.auto_sync {
            return false;
        }
        let Some(dir) = self.game.last_export.clone() else {
            return false;
        };
        if self.game.dev.next_sync.is_some_and(|t| now < t) {
            return false;
        }
        self.game.dev.next_sync = Some(now + SYNC_EVERY);
        let kit = self.stage_kit_for_engines();
        let Ok(json) = kit.to_json_pretty() else {
            return false;
        };
        if self.game.dev.synced.as_deref() == Some(json.as_str()) {
            return false;
        }
        match crate::stage_kit::write_stage_json(&kit, &dir) {
            Ok(written) => {
                self.game.dev.synced = Some(written);
                true
            }
            Err(e) => {
                log::warn!("auto-sync stage.json: {e}");
                self.status = format!("Could not update stage.json: {e}");
                self.game.dev.auto_sync = false;
                false
            }
        }
    }

    /// The light bar a game holds while it runs (`None` hands it back to the Room Lamp). Never
    /// touches the show's lamp settings or the undo history.
    pub fn set_game_osc_lightbar(&mut self, lamp: Option<([u8; 3], u8, u8)>) {
        self.game.dev.osc_lightbar = lamp;
        if let Some((rgb, on, off)) = lamp {
            self.game.lamp_owner = "Game";
            let lit = at_brightness(rgb, self.project.game.lightbar.brightness);
            self.set_lightbar(lit, on, off);
        }
    }

    /// Notes an OSC message for the monitor.
    pub fn note_osc(&mut self, dir: OscDir, address: &str, args: String) {
        self.heard_game(dir, address, Instant::now());
        self.game.dev.monitor.note(dir, address, args);
    }

    /// Why the game's OSC may not arrive: lumap's own OSC port could not open, or the Vision
    /// OSC port is the one lumap itself listens on (lumap would hear its own camera events).
    #[must_use]
    pub fn game_osc_clash(&self) -> Option<String> {
        if let Some(err) = &self.osc_error {
            return Some(err.clone());
        }
        let listen = self.osc.as_ref().map(|s| s.local_addr().port())?;
        let game = &self.project.game;
        let local = matches!(
            game.osc_host.as_str(),
            "127.0.0.1" | "localhost" | "0.0.0.0"
        );
        (local && game.osc_port == listen).then(|| {
            format!(
                "Vision OSC port {listen} is lumap's own OSC port: pick another for the game \
                 (9001 by default)"
            )
        })
    }

    /// The game feed's size and rate now, or `None` before its first frame.
    #[must_use]
    pub fn game_feed(&self, now: Instant) -> Option<FeedReading> {
        self.game.dev.feed.reading(now)
    }

    /// A frame's game-developer upkeep: counts the game feed's new frames and keeps
    /// `stage.json` in step when auto-sync is on.
    pub fn game_dev_tick(&mut self, now: Instant) {
        if self.project.game.enabled || self.builtin_game_active() {
            let frame = self.sources.frame(GAME_SOURCE_ID);
            self.game.dev.feed.observe(frame, now);
        }
        self.auto_sync_stage(now);
        self.tell_game(now);
    }

    /// Handles `/lumap/stage/audio/sfx_at "<cue> <surface> <u> <v> [vol] [pitch]"`.
    pub fn stage_audio_sfx_at_control(&mut self, value: &ParamValue) -> bool {
        const ADDRESS: &str = "/lumap/stage/audio/sfx_at";
        self.game.dev.said_no = None;
        let ParamValue::Text(spec) = value else {
            return false;
        };
        let parts = spec_parts(spec);
        if parts.len() < 4 {
            return false;
        }
        if let Some(why) = not_a_number(ADDRESS, &parts, 2, 4) {
            return self.game_osc_refused(ADDRESS, &why);
        }
        let num = |i: usize, or: f32| parts.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
        let kit = self.stage_kit_for_engines();
        let (mix, osc) = lumap_core::game::stage_audio_sfx_at_osc(
            &kit,
            parts[0],
            parts[1],
            [num(2, 0.5), num(3, 0.5)],
            [num(4, 1.0), num(5, 1.0)],
        );
        self.game.pending_game_osc.push(osc);
        let sfx = lumap_core::game::cue_to_arcade_sfx(parts[0]);
        self.play_placed_sfx(sfx, mix.place, (mix.gain, f64::from(mix.lowpass_hz)));
        true
    }

    /// Handles `/lumap/stage/audio/emitter_pos "<id> <x> <y> <z> [radius]"`.
    pub fn stage_audio_emitter_pos_control(&mut self, value: &ParamValue) -> bool {
        const ADDRESS: &str = "/lumap/stage/audio/emitter_pos";
        self.game.dev.said_no = None;
        let ParamValue::Text(spec) = value else {
            return false;
        };
        let parts = spec_parts(spec);
        if parts.len() < 4 {
            return false;
        }
        if let Some(why) = not_a_number(ADDRESS, &parts, 1, 4) {
            return self.game_osc_refused(ADDRESS, &why);
        }
        let num = |i: usize, or: f32| parts.get(i).and_then(|s| s.parse().ok()).unwrap_or(or);
        let layout = lumap_core::room_sound::active_room_layout();
        let at = [num(1, 0.0), num(2, 0.0), num(3, 0.0)];
        let (_mix, osc) =
            lumap_core::game::stage_audio_emitter_pos_osc(&layout, parts[0], at, num(4, 1.0));
        self.game.pending_game_osc.push(osc);
        true
    }

    /// Handles `/game/sound/place <cue> <x> <y> <gain>` via `room_sound::Place` spatial dispatch.
    pub fn game_sound_place_control(&mut self, value: &ParamValue) -> bool {
        const ADDRESS: &str = "/game/sound/place";
        self.game.dev.said_no = None;
        let ParamValue::Text(spec) = value else {
            return false;
        };
        if let Some(why) = not_a_number(ADDRESS, &spec_parts(spec), 1, 3) {
            return self.game_osc_refused(ADDRESS, &why);
        }
        let Some((sfx, place, eff, lp, _snd, osc)) = resolve_sound_place_packet(spec) else {
            return false;
        };
        self.game.pending_game_osc.push(osc);
        self.play_placed_sfx(sfx, place, (eff, lp));
        true
    }

    /// Plays a placed game sound on the room's one mixer (see `room_audio`), the same one for
    /// `/game/sound/place` and `/lumap/stage/audio/sfx_at`. Never waits: a sound asked for before
    /// lumap has heard whether `ffplay` is there is not played.
    fn play_placed_sfx(&self, sfx: ArcadeSfx, place: Place, gain_lp: (f32, f64)) {
        if let Some(mixer) = self.room_mixer() {
            let _ = self.dispatch_placed_sfx_to(&mixer, sfx, place, gain_lp);
        }
    }

    /// Dispatches a synthesized game SFX clip spatially into `mixer` using `room_sound::Place`;
    /// nothing when the mixer cannot play yet ([`MixedAudioOut::available_now`]: never waits).
    pub fn dispatch_placed_sfx_to(
        &self,
        mixer: &MixedAudioOut,
        sfx: ArcadeSfx,
        place: Place,
        gain_lp: (f32, f64),
    ) -> bool {
        let vol = (gain_lp.0 * self.game.sfx_volume.clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let ok = !self.project.blackout && !self.game.sfx_muted && gain_lp.0 > 1e-4 && vol > 1e-4;
        ok && mixer.available_now()
            && mixer.play_placed_clip_filtered(&synth_clip(sfx, 0), place, vol, gain_lp.1) > 0
    }
}

#[cfg(test)]
#[path = "game_dev_tests.rs"]
mod tests;
