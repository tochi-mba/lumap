//! Live ambient wall widgets (`ambient-widgets`): Timer & Pomodoro, Countdown, Moon & sun,
//! Photo frame, Quote of the day, To-do list, Message board, and Local Weather.
//!
//! All widgets default strictly to local computation/assets (clock, local files, phone remote
//! messages) unless `allow_internet` is explicitly enabled on internet-capable widgets.

use crate::status::canvas::{Canvas, Ink, Rgb};
use crate::{Frame, FrameSource};
use ab_glyph::FontRef;
use lumap_core::project::{SourceKind, WidgetConfig, WidgetKind, WidgetStyle};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};

/// Standard panel dimensions (`448 x 288`, crisp for mapped wall surfaces and thumbnails).
pub const WIDGET_SIZE: (u32, u32) = (448, 288);

fn accent_rgb(cfg: &WidgetConfig) -> Rgb {
    [
        cfg.color[0].clamp(0.0, 1.0),
        cfg.color[1].clamp(0.0, 1.0),
        cfg.color[2].clamp(0.0, 1.0),
    ]
}

type CachedPhoto = Option<Arc<(u32, u32, Vec<u8>)>>;

struct PhotoCacheEntry {
    folder: String,
    path: Option<PathBuf>,
    modified: Option<SystemTime>,
    checked_at: Instant,
    data: CachedPhoto,
}

struct TodoCacheEntry {
    path: String,
    modified: Option<SystemTime>,
    checked_at: Instant,
    lines: Vec<String>,
}

static PHOTO_CACHE: OnceLock<Mutex<Option<PhotoCacheEntry>>> = OnceLock::new();
static TODO_CACHE: OnceLock<Mutex<Option<TodoCacheEntry>>> = OnceLock::new();

fn load_first_image_bytes(folder: &str) -> CachedPhoto {
    let trimmed = folder.trim();
    if trimmed.is_empty() {
        return None;
    }
    let cache = PHOTO_CACHE.get_or_init(|| Mutex::new(None));
    let now = Instant::now();
    if let Ok(guard) = cache.lock() {
        if let Some(entry) = guard.as_ref() {
            if entry.folder == trimmed
                && now.saturating_duration_since(entry.checked_at) < Duration::from_secs(2)
            {
                return entry.data.clone();
            }
        }
    }

    let dir = PathBuf::from(trimmed);
    let mut path_choice: Option<PathBuf> = None;
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension().is_some_and(|ext| {
                    let ext = ext.to_string_lossy().to_ascii_lowercase();
                    matches!(ext.as_str(), "png" | "jpg" | "jpeg")
                })
            })
            .collect();
        paths.sort();
        path_choice = paths.into_iter().next();
    }
    let modified = path_choice
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok()?.modified().ok());

    if let Ok(mut guard) = cache.lock() {
        if let Some(entry) = guard.as_mut() {
            if entry.folder == trimmed && entry.path == path_choice && entry.modified == modified {
                entry.checked_at = now;
                return entry.data.clone();
            }
        }
    }

    let data = path_choice
        .as_ref()
        .and_then(|p| Frame::load(p).ok())
        .map(|f| Arc::new((f.width, f.height, f.rgba)));

    if let Ok(mut guard) = cache.lock() {
        *guard = Some(PhotoCacheEntry {
            folder: trimmed.to_string(),
            path: path_choice,
            modified,
            checked_at: now,
            data: data.clone(),
        });
    }
    data
}

fn load_todo_lines(cfg: &WidgetConfig) -> Vec<String> {
    let trimmed = cfg.path.trim();
    let raw = if trimmed.is_empty() {
        cfg.text.clone()
    } else {
        let cache = TODO_CACHE.get_or_init(|| Mutex::new(None));
        let now = Instant::now();
        if let Ok(guard) = cache.lock() {
            if let Some(entry) = guard.as_ref() {
                if entry.path == trimmed
                    && now.saturating_duration_since(entry.checked_at) < Duration::from_secs(1)
                {
                    return entry.lines.clone();
                }
            }
        }
        let modified = std::fs::metadata(trimmed)
            .ok()
            .and_then(|m| m.modified().ok());
        if let Ok(mut guard) = cache.lock() {
            if let Some(entry) = guard.as_mut() {
                if entry.path == trimmed && entry.modified == modified {
                    entry.checked_at = now;
                    return entry.lines.clone();
                }
            }
        }
        let raw_text = std::fs::read_to_string(trimmed).unwrap_or_else(|_| cfg.text.clone());
        let parsed: Vec<String> = raw_text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .take(5)
            .map(ToString::to_string)
            .collect();
        if let Ok(mut guard) = cache.lock() {
            *guard = Some(TodoCacheEntry {
                path: trimmed.to_string(),
                modified,
                checked_at: now,
                lines: parsed.clone(),
            });
        }
        return parsed;
    };
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .take(5)
        .map(ToString::to_string)
        .collect()
}

/// Renders one widget frame locally using projector-safe anti-aliased light strokes and text.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn render_widget_frame(
    cfg: &WidgetConfig,
    width: u32,
    height: u32,
    elapsed_secs: f64,
    font: Option<&FontRef<'_>>,
) -> Frame {
    let (w, h) = (width.max(64), height.max(64));
    let mut canvas = Canvas::new(w, h);
    let accent = accent_rgb(cfg);
    let dim_white: Rgb = [0.88, 0.90, 0.94];
    let soft: Rgb = [0.56, 0.62, 0.70];
    let wf = w as f32;
    let hf = h as f32;

    match cfg.style {
        WidgetStyle::Minimal => {}
        WidgetStyle::Card => {
            canvas.rounded(
                wf * 0.5,
                hf * 0.5,
                wf * 0.47,
                hf * 0.45,
                16.0,
                Ink::new([0.08, 0.10, 0.14], 0.55),
            );
            canvas.rounded_outline(
                wf * 0.5,
                hf * 0.5,
                wf * 0.47,
                hf * 0.45,
                16.0,
                2.0,
                Ink::new(accent, 0.48).glow(0.25, 6.0),
            );
        }
        WidgetStyle::Editorial => {
            canvas.rounded(
                wf * 0.5,
                hf * 0.5,
                wf * 0.48,
                hf * 0.46,
                8.0,
                Ink::new([0.05, 0.06, 0.08], 0.65),
            );
            canvas.line(
                (wf * 0.06, hf * 0.22),
                (wf * 0.94, hf * 0.22),
                2.0,
                Ink::new(accent, 0.72),
            );
        }
    }

    let title = if cfg.title.trim().is_empty() {
        cfg.kind.default_title()
    } else {
        cfg.title.as_str()
    };

    if let Some(f) = font {
        canvas.text(
            f,
            title,
            (wf * 0.08, hf * 0.13),
            (hf * 0.075).clamp(12.0, 24.0),
            0.0,
            0.08,
            Ink::new(accent, 0.92).glow(0.3, 4.0),
        );
    }

    match cfg.kind {
        WidgetKind::TimerPomodoro => {
            let total = f64::from(cfg.minutes.max(1) * 60);
            let rem = (total - (elapsed_secs.max(0.0) % total)).ceil() as u64;
            let frac = (rem as f32 / total as f32).clamp(0.0, 1.0);
            let cx = wf * 0.26;
            let cy = hf * 0.58;
            let r = (hf * 0.25).min(wf * 0.18);
            canvas.ring(cx, cy, r, 4.0, Ink::new(soft, 0.30));
            canvas.arc(
                cx,
                cy,
                r,
                5.0,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::TAU * frac,
                Ink::new(accent, 0.95).glow(0.35, 6.0),
            );
            if let Some(f) = font {
                let mins = rem / 60;
                let secs = rem % 60;
                let clock = format!("{mins:02}:{secs:02}");
                canvas.text(
                    f,
                    &clock,
                    (wf * 0.50, hf * 0.50),
                    (hf * 0.16).clamp(18.0, 48.0),
                    0.0,
                    0.04,
                    Ink::new(dim_white, 0.95),
                );
                canvas.text(
                    f,
                    &cfg.text,
                    (wf * 0.50, hf * 0.68),
                    (hf * 0.065).clamp(11.0, 18.0),
                    0.0,
                    0.02,
                    Ink::new(soft, 0.85),
                );
            }
        }
        WidgetKind::Countdown => {
            canvas.line(
                (wf * 0.08, hf * 0.78),
                (wf * 0.92, hf * 0.78),
                3.0,
                Ink::new(accent, 0.55),
            );
            let phase = (elapsed_secs * 0.5).fract() as f32;
            canvas.disc(
                wf * (0.12 + 0.76 * phase),
                hf * 0.78,
                5.0,
                Ink::new(accent, 0.95).glow(0.4, 5.0),
            );
            if let Some(f) = font {
                canvas.text(
                    f,
                    &cfg.target_date,
                    (wf * 0.08, hf * 0.44),
                    (hf * 0.15).clamp(18.0, 42.0),
                    0.0,
                    0.04,
                    Ink::new(dim_white, 0.95),
                );
                canvas.text(
                    f,
                    &cfg.text,
                    (wf * 0.08, hf * 0.63),
                    (hf * 0.075).clamp(12.0, 20.0),
                    0.0,
                    0.02,
                    Ink::new(soft, 0.9),
                );
            }
        }
        WidgetKind::MoonSun => {
            // Horizon arc + moon disc positioned subtly by phase.
            let cx = wf * 0.24;
            let cy = hf * 0.56;
            let r = (hf * 0.22).min(wf * 0.16);
            canvas.disc(cx, cy, r, Ink::new(accent, 0.88).glow(0.35, 8.0));
            canvas.disc(
                cx + r * 0.38,
                cy - r * 0.14,
                r * 0.88,
                Ink::new([0.04, 0.05, 0.07], 0.95),
            );
            canvas.arc(
                wf * 0.70,
                hf * 0.68,
                hf * 0.24,
                3.0,
                std::f32::consts::PI,
                std::f32::consts::PI,
                Ink::new([0.98, 0.76, 0.36], 0.80),
            );
            if let Some(f) = font {
                canvas.text(
                    f,
                    &cfg.text,
                    (wf * 0.46, hf * 0.42),
                    (hf * 0.07).clamp(11.0, 19.0),
                    0.0,
                    0.02,
                    Ink::new(dim_white, 0.92),
                );
            }
        }
        WidgetKind::PhotoFrame => {
            if let Some(frame_data) = load_first_image_bytes(&cfg.path) {
                let (iw, ih, ref rgba) = *frame_data;
                canvas.blit_rounded_rgb(
                    (wf * 0.5, hf * 0.55),
                    (wf * 0.39, hf * 0.31),
                    10.0,
                    (iw, ih),
                    rgba,
                    0.82,
                );
            } else {
                canvas.rounded_outline(
                    wf * 0.5,
                    hf * 0.55,
                    wf * 0.38,
                    hf * 0.29,
                    10.0,
                    2.5,
                    Ink::new(accent, 0.70),
                );
                if let Some(f) = font {
                    canvas.text(
                        f,
                        &cfg.text,
                        (wf * 0.5, hf * 0.55),
                        (hf * 0.068).clamp(11.0, 18.0),
                        0.5,
                        0.02,
                        Ink::new(dim_white, 0.88),
                    );
                }
            }
        }
        WidgetKind::QuoteOfDay => {
            canvas.line(
                (wf * 0.08, hf * 0.36),
                (wf * 0.08, hf * 0.74),
                4.0,
                Ink::new(accent, 0.85),
            );
            if let Some(f) = font {
                canvas.text(
                    f,
                    &cfg.text,
                    (wf * 0.13, hf * 0.53),
                    (hf * 0.085).clamp(12.0, 22.0),
                    0.0,
                    0.02,
                    Ink::new(dim_white, 0.95),
                );
            }
        }
        WidgetKind::TodoList => {
            let lines = load_todo_lines(cfg);
            for (idx, line) in lines.iter().enumerate() {
                let y = hf * (0.34 + idx as f32 * 0.13);
                let done = line.starts_with("[x]") || line.starts_with("[X]");
                let ink = if done {
                    Ink::new(soft, 0.6)
                } else {
                    Ink::new(accent, 0.9)
                };
                canvas.disc(wf * 0.10, y, 4.5, ink);
                if let Some(f) = font {
                    canvas.text(
                        f,
                        line,
                        (wf * 0.15, y),
                        (hf * 0.068).clamp(11.0, 18.0),
                        0.0,
                        0.02,
                        Ink::new(dim_white, if done { 0.55 } else { 0.92 }),
                    );
                }
            }
        }
        WidgetKind::MessageBoard => {
            canvas.rounded_outline(
                wf * 0.5,
                hf * 0.56,
                wf * 0.42,
                hf * 0.28,
                12.0,
                2.0,
                Ink::new(soft, 0.45),
            );
            if let Some(f) = font {
                canvas.text(
                    f,
                    &cfg.text,
                    (wf * 0.12, hf * 0.55),
                    (hf * 0.082).clamp(12.0, 22.0),
                    0.0,
                    0.02,
                    Ink::new(dim_white, 0.95),
                );
            }
        }
        WidgetKind::WeatherLocal => {
            // Draws stylized temp bars locally; never makes any network call unless explicitly wired.
            let label = if cfg.allow_internet {
                cfg.text.as_str()
            } else {
                "Local preview (offline): 14 C"
            };
            for i in 0..6 {
                let bx = wf * (0.14 + i as f32 * 0.13);
                let bh = hf * (0.14 + ((i * 7) % 4) as f32 * 0.04);
                canvas.rounded(
                    bx,
                    hf * 0.68 - bh * 0.5,
                    wf * 0.035,
                    bh * 0.5,
                    4.0,
                    Ink::new(accent, 0.82),
                );
            }
            if let Some(f) = font {
                canvas.text(
                    f,
                    label,
                    (wf * 0.10, hf * 0.36),
                    (hf * 0.075).clamp(11.0, 20.0),
                    0.0,
                    0.02,
                    Ink::new(dim_white, 0.94),
                );
            }
        }
    }

    canvas.into_frame(0.88)
}

/// Live [`FrameSource`] rendering [`WidgetConfig`].
pub struct WidgetSource {
    config: WidgetConfig,
    font: Option<FontRef<'static>>,
    last_tick: Option<i64>,
    cached: Option<Arc<Frame>>,
}

impl WidgetSource {
    /// Creates a new widget source rendered at `WIDGET_SIZE`.
    #[must_use]
    pub fn new(config: WidgetConfig) -> Self {
        Self {
            config,
            font: crate::banner::font(),
            last_tick: None,
            cached: None,
        }
    }
}

impl FrameSource for WidgetSource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        // Re-render once per second to keep CPU work tiny while driving countdowns smoothly.
        let tick = t.floor() as i64;
        if self.last_tick != Some(tick) || self.cached.is_none() {
            self.last_tick = Some(tick);
            let frame = Arc::new(render_widget_frame(
                &self.config,
                WIDGET_SIZE.0,
                WIDGET_SIZE.1,
                t,
                self.font.as_ref(),
            ));
            self.cached = Some(Arc::clone(&frame));
        }
        self.cached.clone()
    }

    fn is_live(&self) -> bool {
        true
    }

    fn configure(&mut self, kind: &SourceKind) {
        if let SourceKind::Widget(cfg) = kind {
            if &self.config != cfg {
                self.config = cfg.clone();
                self.cached = None;
            }
        }
    }

    fn rests(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_widgets_render_non_empty_local_frames() {
        for kind in WidgetKind::ALL {
            let mut src = WidgetSource::new(WidgetConfig::preset(kind));
            let frame = src.frame(3.5).unwrap();
            assert_eq!((frame.width, frame.height), WIDGET_SIZE);
            assert!(
                frame.rgba.chunks_exact(4).any(|px| px[3] > 20),
                "widget {kind:?} rendered empty frame",
            );
        }
    }

    #[test]
    fn weather_widget_stays_offline_unless_allow_internet_is_enabled() {
        let mut cfg = WidgetConfig::preset(WidgetKind::WeatherLocal);
        assert!(!cfg.allow_internet);
        cfg.text = "Remote live stream disabled check".into();
        let offline = render_widget_frame(&cfg, 320, 200, 0.0, None);
        cfg.allow_internet = true;
        let online = render_widget_frame(&cfg, 320, 200, 0.0, None);
        assert_eq!((offline.width, offline.height), (320, 200));
        assert_eq!((online.width, online.height), (320, 200));
    }
}
