//! For game developers: the Complete Game Kit (with the room's scanned features and the
//! companion's legibility map), keeping `stage.json` in step with the room, the light bar a
//! game holds while it runs, the OSC monitor, and the frame rate and size of the game's feed.

use super::Editor;
use crate::stage_kit::{GameKitReport, KitPacks};
use lumap_core::game::{build_stage_kit, stage_feature, StageKit, StageSafeMap, GAME_SOURCE_ID};
use lumap_core::params::ParamValue;
use lumap_core::words::count;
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
    /// The `stage.json` last written there.
    pub synced: Option<String>,
    /// When auto-sync may look again.
    pub next_sync: Option<Instant>,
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
        self.status = format!(
            "Exported Stage Kit ({}x{}, {surfaces}) to {}",
            kit.canvas_width,
            kit.canvas_height,
            dir.display(),
            surfaces = count(kit.surfaces.len(), "surface")
        );
        Ok(dir.to_path_buf())
    }

    /// Exports the Complete Game Kit into `dir`: `stage.json` v2, the template, the baked warps
    /// and the engine packs `packs` asks for.
    pub fn export_game_kit(
        &mut self,
        dir: &Path,
        packs: KitPacks,
    ) -> anyhow::Result<GameKitReport> {
        let kit = self.stage_kit_for_engines();
        let report = crate::stage_kit::write_game_kit(&self.project, &kit, dir, packs)?;
        self.exported_to(dir, report.json.clone());
        self.status = format!(
            "Exported the Complete Game Kit ({files}, {warps}) to {}",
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
}

#[cfg(test)]
#[path = "game_dev_tests.rs"]
mod tests;
